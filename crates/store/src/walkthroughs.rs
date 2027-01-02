//! Walkthroughs with their files, their diff and their comments. All of one is in these tables, pictures too, and it is
//! written once (decision 136).

mod comments;
mod holds;
mod read;

pub use comments::Brought;
pub(crate) use comments::{numbers_of_posts, of_post};
pub(crate) use holds::is_as_made;
pub use read::WalkthroughFilter;
use read::{changes_of, shows_of, stops_of};

use crate::conversations::key_taken;
use crate::{Result, Store, changes, fleet, people, stored, tickets, unreadable, worksites};
use hopper_domain::conversations::key;
use hopper_domain::tickets::{TicketNumber, check_worksite};
use hopper_domain::walkthroughs::{
    Compared, Draft, File, FileChange, FileType, WalkthroughNumber, check, fit, may_make, told,
};
use hopper_domain::{Actor, Caller, Refusal, WorksiteKey};
use hopper_protocol::{ChangeBody, Walkthrough};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;

/// A walkthrough as an agent wants to make it.
#[derive(Debug, Clone)]
pub struct NewWalkthrough<'a> {
    pub ticket: TicketNumber,
    pub draft: &'a Draft,
    /// Those that the draft names. Others are passed over.
    pub files: &'a [File],
    /// The diff, and the files of the repository that the draft shows and that did not change.
    pub changes: Vec<FileChange>,
    /// What `changes` was taken from.
    pub shows: Option<Compared>,
    /// Chosen by the sender. Making one again with the same key answers with the first.
    pub key: Option<&'a str>,
}

/// A walkthrough that was found, with what the store needs to write about it.
struct Found {
    id: i64,
    worksite: WorksiteKey,
    number: WalkthroughNumber,
    ticket: TicketNumber,
    /// Of its ticket.
    conversation: i64,
}

fn no_walkthrough(number: WalkthroughNumber) -> Refusal {
    Refusal::not_found(format!("there is no walkthrough {number} in this worksite"))
}

fn find(
    db: &Connection,
    caller: &Caller,
    worksite: &WorksiteKey,
    number: WalkthroughNumber,
) -> Result<Found> {
    check_worksite(caller, worksite)?;
    let (id, ticket, conversation) = db
        .prepare_cached(
            "SELECT w.id, t.number, c.id FROM walkthroughs w JOIN tickets t ON t.id = w.ticket_id
             JOIN conversations c ON c.ticket_id = t.id WHERE w.worksite = ?1 AND w.number = ?2",
        )?
        .query_row(params![worksite.as_str(), number.0], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?
        .ok_or_else(|| no_walkthrough(number))?;
    Ok(Found {
        id,
        worksite: worksite.clone(),
        number,
        ticket: TicketNumber(ticket),
        conversation,
    })
}

impl Found {
    fn announce(&self, tx: &Transaction<'_>, now: i64) -> Result<()> {
        let body = ChangeBody::WalkthroughChanged {
            number: self.number,
            ticket: self.ticket,
        };
        changes::record(tx, now, &self.worksite, &body)
    }
}

fn json(what: &impl Serialize) -> Result<String> {
    serde_json::to_string(what).map_err(|_| unreadable("a walkthrough"))
}

/// The walkthrough that a key was used for, by the same agent and for the same ticket.
fn made_before(
    db: &Connection,
    key: &str,
    (author, worksite, ticket): (&Actor, &WorksiteKey, TicketNumber),
) -> Result<Option<WalkthroughNumber>> {
    let used: Option<(u32, String, String, u32)> = db
        .prepare_cached(
            "SELECT w.number, w.author_agent, w.worksite, t.number
             FROM walkthroughs w JOIN tickets t ON t.id = w.ticket_id WHERE w.key = ?1",
        )?
        .query_row([key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    let Some((number, by, at, of)) = used else {
        return Ok(None);
    };
    let by = Actor::Agent(stored::agent_id(&by)?);
    if (&by, at.as_str(), of) != (author, worksite.as_str(), ticket.0) {
        return Err(key_taken().into());
    }
    Ok(Some(WalkthroughNumber(number)))
}

impl Store {
    /// Makes a walkthrough in the caller's own worksite, whole or not at all. Answers with it, and with what its maker
    /// should know although it was taken.
    pub fn make_walkthrough(
        &self,
        caller: &Caller,
        new: NewWalkthrough<'_>,
        now: i64,
    ) -> Result<(Walkthrough, Vec<String>)> {
        may_make(caller)?;
        let key = new.key.map(key).transpose()?;
        let shown = new.draft.code();
        let diff = fit(new.changes, |path| shown.contains(path));
        let checked = check(new.draft, new.files, &diff)?;
        let said = told(&checked, new.files, &diff);
        let stops = json(&checked.stops)?;
        let shows = new.shows.as_ref().map(json).transpose()?;
        let author = caller.as_actor();
        let made = self.write(|tx| {
            let worksite = match caller {
                Caller::Operator { worksite, .. } => worksite.clone(),
                Caller::Foreman { floor, .. } => fleet::worksite_of(tx, floor)?,
                Caller::Human => return Err(unreadable("who made it")),
            };
            if let Some(key) = &key
                && let Some(number) = made_before(tx, key, (&author, &worksite, new.ticket))?
            {
                return read::one(tx, caller, &worksite, number);
            }
            let ticket = tickets::id_of(tx, &worksite, new.ticket)?;
            let (_, agent) = people::columns(&author);
            let number: u32 = tx.query_row(
                "UPDATE worksites SET last_walkthrough = last_walkthrough + 1 WHERE key = ?1 RETURNING last_walkthrough",
                [worksite.as_str()],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT INTO walkthroughs (worksite, number, ticket_id, author_agent, at, title, key, stops, shows)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![worksite.as_str(), number, ticket, agent, now, checked.title, key, stops, shows],
            )?;
            let id = tx.last_insert_rowid();
            for file in new.files.iter().filter(|file| checked.files.contains(&file.name)) {
                let kind = FileType::of(&file.content).ok_or_else(|| unreadable("a file"))?;
                tx.prepare_cached(
                    "INSERT INTO walkthrough_files (walkthrough_id, name, kind, content) VALUES (?1, ?2, ?3, ?4)",
                )?
                .execute(params![id, file.name, kind.as_str(), file.content])?;
            }
            for file in &diff {
                tx.prepare_cached(
                    "INSERT INTO walkthrough_changes (walkthrough_id, path, was, kind, added, removed, cut, parts)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )?
                .execute(params![
                    id,
                    file.path,
                    file.was,
                    file.kind.as_str(),
                    file.added,
                    file.removed,
                    file.cut.map(|cut| cut.as_str()),
                    json(&file.parts)?
                ])?;
            }
            if !matches!(is_as_made(tx, id), Ok(true)) {
                return Err(Refusal::invalid(
                    "this walkthrough would not come back as it is: give its files and things plain names",
                )
                .into());
            }
            let number = WalkthroughNumber(number);
            find(tx, caller, &worksite, number)?.announce(tx, now)?;
            read::one(tx, caller, &worksite, number)
        })?;
        Ok((made, said))
    }

    /// Notes up to which comment the person has read. It never goes backwards, nor past the newest one.
    pub fn mark_comments_read(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: WalkthroughNumber,
        through: u32,
        now: i64,
    ) -> Result<()> {
        hopper_domain::conversations::may_mark_read(caller)?;
        self.write(|tx| {
            let found = find(tx, caller, worksite, number)?;
            let moved = tx.execute(
                "UPDATE walkthroughs SET read_through = MIN(?2, last_comment)
                 WHERE id = ?1 AND read_through < MIN(?2, last_comment)",
                params![found.id, through],
            )?;
            if moved > 0 {
                found.announce(tx, now)?;
            }
            Ok(())
        })
    }
}

/// Refuses a worksite that is not there, and one that is not the caller's to read.
fn check_may_read(db: &Connection, caller: &Caller, worksite: &WorksiteKey) -> Result<()> {
    check_worksite(caller, worksite)?;
    worksites::check_exists(db, worksite)
}
