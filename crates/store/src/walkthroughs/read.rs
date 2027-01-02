//! Walkthroughs as they are read back.

use super::{Found, check_may_read, comments, find, no_walkthrough};
use crate::people::{Named, People};
use crate::scratchpad::{score, words_of};
use crate::worksites::INACTIVE;
use crate::{Result, Store, fleet, stored, tickets, unreadable};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::walkthroughs::{
    ChangeKind, Compared, Cut, FileChange, FileType, Stop, WalkthroughNumber, list_limit, stop_of,
};
use hopper_domain::{Caller, Refusal, WorksiteKey};
use hopper_protocol::{
    ChangedFile, DiffResponse, Walkthrough, WalkthroughDetail, WalkthroughFile,
    WalkthroughsResponse,
};
use rusqlite::{Connection, OptionalExtension, Params, Row, params};
use std::cmp::Reverse;

/// Which walkthroughs to list. The default is the newest ones, in every worksite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WalkthroughFilter {
    /// Without it an agent gets those of its own.
    pub worksite: Option<WorksiteKey>,
    /// Means nothing without its worksite.
    pub ticket: Option<TicketNumber>,
    /// Words to look for, spelled roughly. Blank finds everything.
    pub search: Option<String>,
    pub limit: Option<usize>,
}

const WALKTHROUGH: &str = "
SELECT w.worksite, w.number, w.ticket_id, w.title, 'agent', w.author_agent, w.at,
    (SELECT MAX(n.number) FROM walkthroughs n WHERE n.ticket_id = w.ticket_id AND n.number > w.number),
    json_array_length(w.stops),
    (SELECT COUNT(*) FROM walkthrough_comments c WHERE c.walkthrough_id = w.id AND c.post_id IS NOT NULL),
    (SELECT COUNT(*) FROM walkthrough_comments c WHERE c.walkthrough_id = w.id AND c.post_id IS NULL),
    (SELECT COUNT(*) FROM walkthrough_comments c
        WHERE c.walkthrough_id = w.id AND c.author_kind <> 'human' AND c.number > w.read_through),
    w.read_through
FROM walkthroughs w";

/// Picks those of the worksite `?1`, or of all that are not inactive, and of its ticket `?2`.
fn fits() -> String {
    format!(
        "(?1 IS NULL AND w.worksite NOT IN {INACTIVE} OR w.worksite = ?1)
         AND (?2 IS NULL OR w.ticket_id = (SELECT id FROM tickets WHERE worksite = ?1 AND number = ?2))"
    )
}

fn unread_in(db: &Connection, worksite: Option<&str>, ticket: Option<u32>) -> Result<u32> {
    let fits = fits();
    Ok(db
        .prepare_cached(&format!(
            "SELECT COUNT(*) FROM walkthrough_comments c JOIN walkthroughs w ON w.id = c.walkthrough_id
             WHERE c.author_kind <> 'human' AND c.number > w.read_through AND {fits}"
        ))?
        .query_row(params![worksite, ticket], |r| r.get(0))?)
}

fn walkthrough(db: &Connection, caller: &Caller, r: &Row<'_>) -> Result<Walkthrough> {
    let author = Named::from_row(r, 4)?;
    let ticket: i64 = r.get(2)?;
    let unsent = r.get(10)?;
    Ok(Walkthrough {
        worksite: stored::worksite_key(&r.get::<_, String>(0)?)?,
        number: WalkthroughNumber(r.get(1)?),
        ticket: tickets::refs(db, "WHERE t.id = ?1", [ticket])?
            .pop()
            .ok_or_else(|| unreadable("a ticket"))?,
        title: r.get(3)?,
        author: People::load(db, [author.as_ref()])?
            .maybe(author.as_ref())?
            .ok_or_else(|| unreadable("who made a walkthrough"))?,
        at: r.get(6)?,
        newer: r.get::<_, Option<u32>>(7)?.map(WalkthroughNumber),
        stop_count: r.get(8)?,
        sent: r.get(9)?,
        // Nobody else hears that the person is writing something.
        unsent: if *caller == Caller::Human { unsent } else { 0 },
        unread: r.get(11)?,
        read_through: r.get(12)?,
    })
}

fn select(
    db: &Connection,
    caller: &Caller,
    which: &str,
    params: impl Params,
) -> Result<Vec<Walkthrough>> {
    let mut query = db.prepare_cached(&format!("{WALKTHROUGH} {which}"))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(walkthrough(db, caller, row)?);
    }
    Ok(found)
}

pub(super) fn one(
    db: &Connection,
    caller: &Caller,
    worksite: &WorksiteKey,
    number: WalkthroughNumber,
) -> Result<Walkthrough> {
    select(
        db,
        caller,
        "WHERE w.worksite = ?1 AND w.number = ?2",
        params![worksite.as_str(), number.0],
    )?
    .pop()
    .ok_or_else(|| no_walkthrough(number).into())
}

pub(crate) fn stops_of(db: &Connection, id: i64) -> Result<Vec<Stop>> {
    let stops: String = db
        .prepare_cached("SELECT stops FROM walkthroughs WHERE id = ?1")?
        .query_row([id], |r| r.get(0))?;
    serde_json::from_str(&stops).map_err(|_| unreadable("a walkthrough"))
}

/// Which change it shows.
pub(crate) fn shows_of(db: &Connection, id: i64) -> Result<Option<Compared>> {
    let shows: Option<String> = db
        .prepare_cached("SELECT shows FROM walkthroughs WHERE id = ?1")?
        .query_row([id], |r| r.get(0))?;
    let shows = shows.map(|shows| serde_json::from_str(&shows));
    shows.transpose().map_err(|_| unreadable("a walkthrough"))
}

/// The files of the diff with their lines, by path, or the one at `path`.
pub(crate) fn changes_of(db: &Connection, id: i64, path: Option<&str>) -> Result<Vec<FileChange>> {
    let mut query = db.prepare_cached(
        "SELECT path, was, kind, added, removed, cut, parts FROM walkthrough_changes
         WHERE walkthrough_id = ?1 AND (?2 IS NULL OR path = ?2) ORDER BY path",
    )?;
    let mut rows = query.query(params![id, path])?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let parts: String = r.get(6)?;
        let file = changed(r)?;
        found.push(FileChange {
            path: file.path,
            was: file.was,
            kind: file.kind,
            added: file.added,
            removed: file.removed,
            cut: file.cut,
            parts: serde_json::from_str(&parts).map_err(|_| unreadable("a diff"))?,
        });
    }
    Ok(found)
}

/// A file of the diff without its lines, from the first six columns.
fn changed(r: &Row<'_>) -> Result<ChangedFile> {
    let kind: String = r.get(2)?;
    let cut: Option<String> = r.get(5)?;
    let cut = cut.map(|cut| Cut::parse(&cut).ok_or_else(|| unreadable("a diff")));
    Ok(ChangedFile {
        path: r.get(0)?,
        was: r.get(1)?,
        kind: ChangeKind::parse(&kind).ok_or_else(|| unreadable("a diff"))?,
        added: r.get(3)?,
        removed: r.get(4)?,
        cut: cut.transpose()?,
        stop: None,
    })
}

fn files(db: &Connection, id: i64) -> Result<Vec<WalkthroughFile>> {
    let mut query = db.prepare_cached(
        "SELECT name, kind, length(content) FROM walkthrough_files WHERE walkthrough_id = ?1 ORDER BY name",
    )?;
    let mut rows = query.query([id])?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let size: i64 = r.get(2)?;
        found.push(WalkthroughFile {
            name: r.get(0)?,
            kind: file_type(&r.get::<_, String>(1)?)?,
            size: u64::try_from(size).map_err(|_| unreadable("a size"))?,
        });
    }
    Ok(found)
}

fn file_type(raw: &str) -> Result<FileType> {
    FileType::parse(raw).ok_or_else(|| unreadable("a type of file"))
}

/// What a search looks through.
fn text_of(db: &Connection, one: &Walkthrough) -> Result<String> {
    let id: i64 = db
        .prepare_cached("SELECT id FROM walkthroughs WHERE worksite = ?1 AND number = ?2")?
        .query_row(params![one.worksite.as_str(), one.number.0], |r| r.get(0))?;
    let mut text = format!(
        "{} {} {} {}",
        one.number, one.title, one.ticket.number, one.ticket.title
    );
    if let Some(Compared::Commits { pulls, .. }) = shows_of(db, id)? {
        for pull in pulls {
            text.push(' ');
            text.push_str(&pull);
        }
    }
    for stop in stops_of(db, id)? {
        let names = stop.show.iter().map(|thing| thing.name.as_str());
        for words in [stop.title.as_str(), stop.words.as_str()]
            .into_iter()
            .chain(names)
        {
            text.push(' ');
            text.push_str(words);
        }
    }
    Ok(text)
}

impl Store {
    /// The newest first. A search puts the best matches first.
    pub fn walkthroughs(
        &self,
        caller: &Caller,
        filter: &WalkthroughFilter,
    ) -> Result<WalkthroughsResponse> {
        let limit = list_limit(filter.limit)?;
        let query = words_of(filter.search.as_deref().unwrap_or_default());
        // A search goes through all of them.
        let most = if query.is_empty() {
            limit as i64 + 1
        } else {
            -1
        };
        self.read(|db| {
            let own = match (&filter.worksite, caller.floor()) {
                (None, Some(floor)) => Some(fleet::worksite_of(db, floor)?),
                _ => None,
            };
            let worksite = filter.worksite.as_ref().or(own.as_ref());
            match worksite {
                Some(worksite) => check_may_read(db, caller, worksite)?,
                None if filter.ticket.is_some() => {
                    return Err(Refusal::invalid("a ticket's number needs its worksite").into());
                }
                None => {}
            }
            let worksite = worksite.map(WorksiteKey::as_str);
            let ticket = filter.ticket.map(|ticket| ticket.0);
            let mut walkthroughs = select(
                db,
                caller,
                &format!(
                    "WHERE {} ORDER BY w.at DESC, w.number DESC, w.worksite LIMIT ?3",
                    fits()
                ),
                params![worksite, ticket, most],
            )?;
            if !query.is_empty() {
                let mut scored = Vec::new();
                for one in walkthroughs {
                    let score = score(&query, &text_of(db, &one)?);
                    if score > 0 {
                        scored.push((score, one));
                    }
                }
                // Stable, so equal scores stay newest first.
                scored.sort_by_key(|(score, _)| Reverse(*score));
                walkthroughs = scored.into_iter().map(|(_, one)| one).collect();
            }
            let unread = if query.is_empty() {
                unread_in(db, worksite, ticket)?
            } else {
                walkthroughs.iter().map(|one| one.unread).sum()
            };
            let more = walkthroughs.len() > limit;
            walkthroughs.truncate(limit);
            Ok(WalkthroughsResponse {
                walkthroughs,
                more,
                unread,
            })
        })
    }

    /// One whole, but for the content of its files and the lines of its diff. An agent sees no comment that was not
    /// sent.
    pub fn walkthrough(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: WalkthroughNumber,
    ) -> Result<WalkthroughDetail> {
        self.read(|db| {
            let Found { id, .. } = find(db, caller, worksite, number)?;
            let stops = stops_of(db, id)?;
            let mut query = db.prepare_cached(
                "SELECT path, was, kind, added, removed, cut FROM walkthrough_changes
                 WHERE walkthrough_id = ?1 ORDER BY path",
            )?;
            let mut rows = query.query([id])?;
            let mut changes = Vec::new();
            while let Some(row) = rows.next()? {
                let file = changed(row)?;
                let stop = stop_of(&stops, &file.path);
                changes.push(ChangedFile { stop, ..file });
            }
            Ok(WalkthroughDetail {
                walkthrough: one(db, caller, worksite, number)?,
                shows: shows_of(db, id)?,
                files: files(db, id)?,
                changes,
                comments: comments::of(db, caller, id, &stops)?,
                stops,
            })
        })
    }

    pub fn walkthrough_file(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: WalkthroughNumber,
        name: &str,
    ) -> Result<(FileType, Vec<u8>)> {
        self.read(|db| {
            let Found { id, .. } = find(db, caller, worksite, number)?;
            let (kind, content): (String, Vec<u8>) = db
                .prepare_cached(
                    "SELECT kind, content FROM walkthrough_files WHERE walkthrough_id = ?1 AND name = ?2",
                )?
                .query_row(params![id, name], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?
                .ok_or_else(|| {
                    Refusal::not_found(format!("{number} has no such file: its `files` has all of them"))
                })?;
            Ok((file_type(&kind)?, content))
        })
    }

    /// Every file of the diff with its lines, or the one at `path`.
    pub fn walkthrough_diff(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: WalkthroughNumber,
        path: Option<&str>,
    ) -> Result<DiffResponse> {
        self.read(|db| {
            let Found { id, .. } = find(db, caller, worksite, number)?;
            let files = changes_of(db, id, path)?;
            if path.is_some() && files.is_empty() {
                let none =
                    format!("the diff of {number} has no such file: its `changes` has all of them");
                return Err(Refusal::not_found(none).into());
            }
            Ok(DiffResponse { files })
        })
    }
}
