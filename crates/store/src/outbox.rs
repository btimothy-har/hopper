//! The outbox: texts that wait for the person, each with its versions. A version is written once and never changed. How a
//! text stands is what `hopper_domain::outbox::decide` made of it, in the same transaction (decision 140).

mod comments;
mod holds;
mod read;
mod sending;

pub use comments::BroughtText;
pub(crate) use comments::{numbers_of_posts, of_post};
pub(crate) use holds::is_as_kept;
pub use read::OutboxFilter;
pub(crate) use sending::interrupt_all;
pub use sending::{DueText, ToSend};

use crate::conversations::{self, key_taken};
use crate::{Result, Store, changes, fleet, people, stored, tickets, unreadable, worksites};
use hopper_domain::conversations::key;
use hopper_domain::deliveries::{News, Origin};
use hopper_domain::outbox::{
    Action, By, Content, OutboxNumber, Standing, by, decide, edited, is_sound, may_file,
    sent_words, told_maker,
};
use hopper_domain::tickets::{TicketNumber, check_worksite};
use hopper_domain::{Actor, AgentId, Caller, Refusal, WorksiteKey};
use hopper_protocol::{ActOnText, ChangeBody, OutboxDetail, OutboxText};
use rusqlite::{Connection, OptionalExtension, Params, Transaction, params};
use serde::Serialize;

/// A text as an agent files it.
#[derive(Debug, Clone)]
pub struct NewText<'a> {
    pub ticket: TicketNumber,
    /// As `hopper_domain::outbox::check` made it.
    pub content: &'a Content,
    /// Chosen by the sender. Filing one again with the same key answers with the first.
    pub key: Option<&'a str>,
}

/// The next version of a text, whole.
#[derive(Debug, Clone)]
pub struct NewVersion<'a> {
    /// The version that it was made from.
    pub on: u32,
    pub content: &'a Content,
    /// As in `NewText`.
    pub key: Option<&'a str>,
}

/// A text that was found, with what the store needs to write about it.
struct Found {
    id: i64,
    worksite: WorksiteKey,
    number: OutboxNumber,
    ticket: TicketNumber,
    /// Of its ticket.
    conversation: i64,
    /// The agent that filed it.
    author: AgentId,
    standing: Standing,
}

const FOUND: &str = "SELECT x.id, x.worksite, x.number, t.number, c.id, x.author_agent, x.standing
    FROM outbox_texts x JOIN tickets t ON t.id = x.ticket_id JOIN conversations c ON c.ticket_id = t.id";

fn no_text(number: OutboxNumber) -> Refusal {
    Refusal::not_found(format!("there is no text {number} in this worksite"))
}

fn standing(raw: &str) -> Result<Standing> {
    serde_json::from_str(raw).map_err(|_| unreadable("how a text stands"))
}

fn json(what: &impl Serialize) -> Result<String> {
    serde_json::to_string(what).map_err(|_| unreadable("a text"))
}

fn find_by(db: &Connection, which: &str, params: impl Params) -> Result<Option<Found>> {
    type Raw = (i64, String, u32, u32, i64, String, String);
    let found: Option<Raw> = db
        .prepare_cached(&format!("{FOUND} {which}"))?
        .query_row(params, |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })
        .optional()?;
    found
        .map(
            |(id, worksite, number, ticket, conversation, author, stands)| {
                Ok(Found {
                    id,
                    worksite: stored::worksite_key(&worksite)?,
                    number: OutboxNumber(number),
                    ticket: TicketNumber(ticket),
                    conversation,
                    author: stored::agent_id(&author)?,
                    standing: standing(&stands)?,
                })
            },
        )
        .transpose()
}

fn find(
    db: &Connection,
    caller: &Caller,
    worksite: &WorksiteKey,
    number: OutboxNumber,
) -> Result<Found> {
    check_worksite(caller, worksite)?;
    let which = "WHERE x.worksite = ?1 AND x.number = ?2";
    find_by(db, which, params![worksite.as_str(), number.0])?.ok_or_else(|| no_text(number).into())
}

/// The worksite that an agent works in.
fn own_worksite(db: &Connection, caller: &Caller) -> Result<Option<WorksiteKey>> {
    Ok(match caller {
        Caller::Human => None,
        Caller::Operator { worksite, .. } => Some(worksite.clone()),
        Caller::Foreman { floor, .. } => Some(fleet::worksite_of(db, floor)?),
    })
}

impl Found {
    /// Who the caller is to this text.
    fn by(&self, db: &Connection, caller: &Caller) -> Result<By> {
        let own = own_worksite(db, caller)?;
        Ok(by(caller, own.as_ref(), (&self.worksite, &self.author))?)
    }

    fn announce(&self, tx: &Transaction<'_>, now: i64) -> Result<()> {
        let body = ChangeBody::OutboxChanged {
            number: self.number,
            ticket: self.ticket,
        };
        changes::record(tx, now, &self.worksite, &body)
    }

    /// Does what the rules make of an action, or nothing when they refuse it.
    fn act(&mut self, tx: &Transaction<'_>, by: By, action: Action, now: i64) -> Result<()> {
        let unsent = comments::unsent(tx, self.id)?.len();
        self.standing = decide(&self.standing, unsent, by, action, now)?;
        tx.prepare_cached("UPDATE outbox_texts SET standing = ?2 WHERE id = ?1")?
            .execute(params![self.id, json(&self.standing)?])?;
        self.announce(tx, now)
    }

    /// Says in the ticket how the text stands now, for the agent that filed it. The comments that wait go along in the
    /// same post when the person says it.
    fn tell(&self, tx: &Transaction<'_>, author: &Actor, now: i64) -> Result<()> {
        let (origin, waiting) = match author {
            Actor::Human => (Origin::Written, comments::unsent(tx, self.id)?),
            Actor::Program | Actor::Agent(_) => (Origin::Told(News::Message), vec![]),
        };
        let brings = (!waiting.is_empty()).then(|| sent_words(self.number, &waiting));
        let words: Vec<String> = self
            .standing
            .stage
            .told(self.number)
            .into_iter()
            .chain(brings)
            .collect();
        if words.is_empty() {
            return Ok(());
        }
        let words = words.join("\n\n");
        let said = (author, origin, words.as_str());
        let post = conversations::say_to_maker(tx, self.conversation, &self.author, said, now)?;
        if !waiting.is_empty() {
            comments::sent_with(tx, self.id, post)?;
        }
        Ok(())
    }

    /// Says in the ticket what the Foreman did with the text of an Operator, as that one would go on with the old one.
    fn tell_maker(&self, tx: &Transaction<'_>, caller: &Caller, now: i64) -> Result<()> {
        let author = caller.as_actor();
        if matches!(&author, Actor::Agent(agent) if *agent == self.author) {
            return Ok(());
        }
        let Some(words) = told_maker(self.number, &self.standing) else {
            return Ok(());
        };
        let said = (&author, Origin::Told(News::Message), words.as_str());
        conversations::say_to_maker(tx, self.conversation, &self.author, said, now)?;
        Ok(())
    }

    /// Writes down the version that [`Self::standing`] names as the newest.
    fn keep(
        &self,
        tx: &Transaction<'_>,
        author: &Actor,
        (content, key): (&Content, Option<&str>),
        now: i64,
    ) -> Result<()> {
        // Nobody can put right what is kept, and an import takes nothing else.
        if !is_sound(content) {
            return Err(Refusal::invalid(
                "this text would not come back as it is: write it without characters that nobody can see",
            )
            .into());
        }
        let (kind, agent) = people::columns(author);
        tx.prepare_cached(
            "INSERT INTO outbox_versions (text_id, number, author_kind, author_agent, at, content, key)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?
        .execute(params![
            self.id,
            self.standing.version,
            kind,
            agent,
            now,
            json(content)?,
            key
        ])?;
        Ok(())
    }
}

/// What a key was used for the first time.
struct Used {
    text: i64,
    number: OutboxNumber,
    version: u32,
    author: Option<String>,
    worksite: String,
    ticket: u32,
}

fn used(db: &Connection, key: &str) -> Result<Option<Used>> {
    Ok(db
        .prepare_cached(
            "SELECT x.id, x.number, v.number, v.author_agent, x.worksite, t.number FROM outbox_versions v
             JOIN outbox_texts x ON x.id = v.text_id JOIN tickets t ON t.id = x.ticket_id WHERE v.key = ?1",
        )?
        .query_row([key], |r| {
            Ok(Used {
                text: r.get(0)?,
                number: OutboxNumber(r.get(1)?),
                version: r.get(2)?,
                author: r.get(3)?,
                worksite: r.get(4)?,
                ticket: r.get(5)?,
            })
        })
        .optional()?)
}

impl Store {
    /// Puts a text into the outbox of the caller's own worksite, where it waits for the person.
    pub fn file_text(&self, caller: &Caller, new: &NewText<'_>, now: i64) -> Result<OutboxText> {
        may_file(caller)?;
        let key = new.key.map(key).transpose()?;
        let author = caller.as_actor();
        let (_, agent) = people::columns(&author);
        self.write(|tx| {
            let worksite = own_worksite(tx, caller)?.ok_or_else(|| unreadable("who filed it"))?;
            if let Some(key) = &key
                && let Some(used) = used(tx, key)?
            {
                let first = (used.author.as_deref(), used.worksite.as_str(), used.ticket);
                if used.version != 1 || first != (agent, worksite.as_str(), new.ticket.0) {
                    return Err(key_taken().into());
                }
                return read::one(tx, caller, &worksite, used.number, now);
            }
            let ticket = tickets::id_of(tx, &worksite, new.ticket)?;
            let number: u32 = tx.query_row(
                "UPDATE worksites SET last_text = last_text + 1 WHERE key = ?1 RETURNING last_text",
                [worksite.as_str()],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT INTO outbox_texts (worksite, number, ticket_id, author_agent, at, standing)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    worksite.as_str(),
                    number,
                    ticket,
                    agent,
                    now,
                    json(&Standing::first())?
                ],
            )?;
            let number = OutboxNumber(number);
            let found = find(tx, caller, &worksite, number)?;
            found.keep(tx, &author, (new.content, key.as_deref()), now)?;
            found.announce(tx, now)?;
            read::one(tx, caller, &worksite, number, now)
        })
    }

    /// Files the next version of a text, which takes the place of the one before.
    pub fn file_next_version(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: OutboxNumber,
        new: &NewVersion<'_>,
        now: i64,
    ) -> Result<OutboxText> {
        may_file(caller)?;
        let key = new.key.map(key).transpose()?;
        let author = caller.as_actor();
        self.write(|tx| {
            let mut found = find(tx, caller, worksite, number)?;
            let by = found.by(tx, caller)?;
            if let Some(key) = &key
                && let Some(used) = used(tx, key)?
            {
                let (_, agent) = people::columns(&author);
                let is_same = used.text == found.id && used.version.checked_sub(1) == Some(new.on);
                if !is_same || used.author.as_deref() != agent {
                    return Err(key_taken().into());
                }
                return read::one(tx, caller, worksite, number, now);
            }
            found.act(tx, by, Action::Change { on: new.on }, now)?;
            found.keep(tx, &author, (new.content, key.as_deref()), now)?;
            found.tell_maker(tx, caller, now)?;
            read::one(tx, caller, worksite, number, now)
        })
    }

    /// Takes a text back that the person need not see any more.
    pub fn take_back_text(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: OutboxNumber,
        now: i64,
    ) -> Result<OutboxText> {
        self.write(|tx| {
            let mut found = find(tx, caller, worksite, number)?;
            let by = found.by(tx, caller)?;
            found.act(tx, by, Action::TakeBack, now)?;
            found.tell_maker(tx, caller, now)?;
            read::one(tx, caller, worksite, number, now)
        })
    }

    /// Does what the person wants done with a text.
    pub fn act_on_text(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: OutboxNumber,
        wanted: &ActOnText,
        now: i64,
    ) -> Result<OutboxDetail> {
        self.write(|tx| {
            let mut found = find(tx, caller, worksite, number)?;
            let by = found.by(tx, caller)?;
            // These lead to a sending, or wake an agent.
            if !matches!(wanted, ActOnText::Stop | ActOnText::Edit { .. }) {
                worksites::check_active(tx, worksite.as_str())?;
            }
            match wanted.clone() {
                ActOnText::Approve { version, approvals } => {
                    found.act(tx, by, Action::Approve { version, approvals }, now)?;
                }
                ActOnText::Stop => found.act(tx, by, Action::Stop, now)?,
                ActOnText::SendBack => {
                    found.act(tx, by, Action::SendBack, now)?;
                    found.tell(tx, &caller.as_actor(), now)?;
                }
                ActOnText::Refuse { why } => {
                    found.act(tx, by, Action::Refuse { why }, now)?;
                    found.tell(tx, &caller.as_actor(), now)?;
                }
                ActOnText::Settle {
                    approvals,
                    was_sent,
                } => {
                    let settle = Action::Settle {
                        approvals,
                        was_sent,
                    };
                    found.act(tx, by, settle, now)?;
                    found.tell(tx, &caller.as_actor(), now)?;
                }
                ActOnText::Edit { on, text, remarks } => {
                    edit(tx, caller, &mut found, (on, &text, remarks), now)?;
                }
            }
            read::detail(tx, caller, &found, now)
        })
    }
}

/// Makes the person's own version, unless it says what the one before does.
fn edit(
    tx: &Transaction<'_>,
    caller: &Caller,
    found: &mut Found,
    (on, text, remarks): (u32, &str, Vec<hopper_protocol::RemarkWords>),
    now: i64,
) -> Result<()> {
    // An agent files its versions whole, and its words are not the person's.
    if *caller != Caller::Human {
        return Err(Refusal::forbidden(
            "only the person edits a text: file its next version instead",
        )
        .into());
    }
    // Refused before anything is said about the words, which may be those of an older version.
    let stands = &found.standing;
    decide(stands, 0, By::Person, Action::Change { on }, now)?;
    let remarks: Vec<_> = remarks.into_iter().map(|r| (r.number, r.text)).collect();
    let Some(next) = edited(&read::find_content(tx, found.id, on)?, text, &remarks)? else {
        return Ok(());
    };
    found.act(tx, By::Person, Action::Change { on }, now)?;
    found.keep(tx, &caller.as_actor(), (&next, None), now)
}
