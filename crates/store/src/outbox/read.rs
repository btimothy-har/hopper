//! Texts as they are read back.

use super::{Found, comments, find, standing};
use crate::people::{Named, People};
use crate::worksites::INACTIVE;
use crate::{Result, Store, fleet, stored, tickets, unreadable, worksites};
use hopper_domain::outbox::{Content, OutboxNumber, STOP_FOR, Stage, Standing, purpose};
use hopper_domain::tickets::{TicketNumber, check_worksite};
use hopper_domain::walkthroughs::list_limit;
use hopper_domain::{Caller, Refusal, WorksiteKey};
use hopper_protocol::{OutboxDetail, OutboxResponse, OutboxText, TextVersion};
use rusqlite::{Connection, OptionalExtension, Params, params};

const NEWEST_FIRST: &str = "ORDER BY x.at DESC, x.number DESC, x.worksite";

const OF_A_TICKET: &str =
    "WHERE x.ticket_id = (SELECT id FROM tickets WHERE worksite = ?1 AND number = ?2)";

/// Which texts to list. The default is those of every worksite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OutboxFilter {
    /// Without it an agent gets those of its own.
    pub worksite: Option<WorksiteKey>,
    /// Means nothing without its worksite.
    pub ticket: Option<TicketNumber>,
    pub limit: Option<usize>,
}

fn read_content(raw: &str) -> Result<Content> {
    serde_json::from_str(raw).map_err(|_| unreadable("a version of a text"))
}

/// The version that somebody names.
pub(super) fn find_content(db: &Connection, text: i64, version: u32) -> Result<Content> {
    let raw: Option<String> = db
        .prepare_cached("SELECT content FROM outbox_versions WHERE text_id = ?1 AND number = ?2")?
        .query_row(params![text, version], |r| r.get(0))
        .optional()?;
    read_content(&raw.ok_or_else(|| Refusal::not_found("there is no such version of this text"))?)
}

/// A version that the store itself names.
pub(super) fn content(db: &Connection, text: i64, version: u32) -> Result<Content> {
    find_content(db, text, version).map_err(|_| unreadable("a version of a text"))
}

/// The rows that `which` picks, with how each stands.
pub(super) fn standings(
    db: &Connection,
    which: &str,
    params: impl Params,
) -> Result<Vec<(i64, Standing)>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT x.id, x.standing FROM outbox_texts x {which}"
    ))?;
    let rows = query
        .query_map(params, |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<Vec<(i64, String)>>>()?;
    rows.into_iter()
        .map(|(id, raw)| Ok((id, standing(&raw)?)))
        .collect()
}

fn stop_within(stage: &Stage, now: i64) -> Option<u32> {
    match stage {
        Stage::Approved { at } => {
            u32::try_from((at.saturating_add(STOP_FOR) - now).clamp(0, STOP_FOR)).ok()
        }
        _ => None,
    }
}

/// As a list shows it.
fn by_id(db: &Connection, caller: &Caller, id: i64, now: i64) -> Result<OutboxText> {
    type Raw = (
        (String, u32, i64, i64, String),
        (i64, String, String, String),
        Option<Named>,
    );
    let (of_text, of_version, author): Raw = db
        .prepare_cached(
            "SELECT x.worksite, x.number, x.ticket_id, x.at, x.standing, v.at, v.content ->> 'title',
                 v.content ->> 'to', v.content ->> 'context', 'agent', x.author_agent
             FROM outbox_texts x JOIN outbox_versions v ON v.text_id = x.id AND v.number = x.standing ->> 'version'
             WHERE x.id = ?1",
        )?
        .query_row([id], |r| {
            Ok((
                (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?),
                (r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?),
                Named::from_row(r, 9)?,
            ))
        })?;
    let (worksite, number, ticket, at, stands) = of_text;
    let (version_at, title, to, context) = of_version;
    let standing = standing(&stands)?;
    Ok(OutboxText {
        worksite: stored::worksite_key(&worksite)?,
        number: OutboxNumber(number),
        ticket: tickets::refs(db, "WHERE t.id = ?1", [ticket])?
            .pop()
            .ok_or_else(|| unreadable("a ticket"))?,
        title,
        to,
        purpose: purpose(&context),
        author: People::load(db, [author.as_ref()])?
            .maybe(author.as_ref())?
            .ok_or_else(|| unreadable("who filed a text"))?,
        at,
        version_at,
        stop_within: stop_within(&standing.stage, now),
        standing,
        // Nobody else hears that the person is writing something.
        unsent: match caller {
            Caller::Human => {
                u32::try_from(comments::unsent(db, id)?.len()).map_err(|_| unreadable("a count"))?
            }
            _ => 0,
        },
    })
}

pub(super) fn one(
    db: &Connection,
    caller: &Caller,
    worksite: &WorksiteKey,
    number: OutboxNumber,
    now: i64,
) -> Result<OutboxText> {
    by_id(db, caller, find(db, caller, worksite, number)?.id, now)
}

pub(super) fn versions(db: &Connection, text: i64) -> Result<Vec<TextVersion>> {
    type Raw = (u32, Option<Named>, i64, String);
    let rows = db
        .prepare_cached(
            "SELECT number, author_kind, author_agent, at, content FROM outbox_versions
             WHERE text_id = ?1 ORDER BY number",
        )?
        .query_map([text], |r| {
            Ok((r.get(0)?, Named::from_row(r, 1)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<rusqlite::Result<Vec<Raw>>>()?;
    let people = People::load(db, rows.iter().map(|row| row.1.as_ref()))?;
    rows.iter()
        .map(|(number, author, at, content)| {
            Ok(TextVersion {
                number: *number,
                author: people
                    .maybe(author.as_ref())?
                    .ok_or_else(|| unreadable("who wrote a version"))?,
                at: *at,
                content: read_content(content)?,
            })
        })
        .collect()
}

pub(super) fn detail(
    db: &Connection,
    caller: &Caller,
    found: &Found,
    now: i64,
) -> Result<OutboxDetail> {
    Ok(OutboxDetail {
        text: by_id(db, caller, found.id, now)?,
        versions: versions(db, found.id)?,
        comments: comments::of(db, caller, found.id)?,
    })
}

impl Store {
    /// Those that are not over first, and the newest first among them. `now` says how long one can still be stopped.
    pub fn outbox(
        &self,
        caller: &Caller,
        filter: &OutboxFilter,
        now: i64,
    ) -> Result<OutboxResponse> {
        let limit = list_limit(filter.limit)?;
        self.read(|db| {
            let own = match (&filter.worksite, caller.floor()) {
                (None, Some(floor)) => Some(fleet::worksite_of(db, floor)?),
                _ => None,
            };
            let worksite = filter.worksite.as_ref().or(own.as_ref());
            match worksite {
                Some(worksite) => {
                    check_worksite(caller, worksite)?;
                    worksites::check_exists(db, worksite)?;
                }
                None if filter.ticket.is_some() => {
                    return Err(Refusal::invalid("a ticket's number needs its worksite").into());
                }
                None => {}
            }
            let mut all = match (worksite, filter.ticket) {
                (None, _) => {
                    let which = format!("WHERE x.worksite NOT IN {INACTIVE} {NEWEST_FIRST}");
                    standings(db, &which, [])?
                }
                (Some(worksite), None) => {
                    let which = format!("WHERE x.worksite = ?1 {NEWEST_FIRST}");
                    standings(db, &which, [worksite.as_str()])?
                }
                (Some(worksite), Some(ticket)) => {
                    let which = format!("{OF_A_TICKET} {NEWEST_FIRST}");
                    standings(db, &which, params![worksite.as_str(), ticket.0])?
                }
            };
            let waiting = all.iter().filter(|(_, it)| it.stage.needs_person()).count();
            // Stable, so that the newest stay first.
            all.sort_by_key(|(_, it)| it.stage.is_over());
            let more = all.len() > limit;
            let texts = all.iter().take(limit);
            Ok(OutboxResponse {
                texts: texts
                    .map(|(id, _)| by_id(db, caller, *id, now))
                    .collect::<Result<_>>()?,
                more,
                waiting: u32::try_from(waiting).map_err(|_| unreadable("a count"))?,
            })
        })
    }

    /// One whole, with all its versions. An agent sees no comment that was not sent.
    pub fn outbox_text(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: OutboxNumber,
        now: i64,
    ) -> Result<OutboxDetail> {
        self.read(|db| detail(db, caller, &find(db, caller, worksite, number)?, now))
    }
}

#[cfg(test)]
mod tests {
    use super::OF_A_TICKET;
    use crate::migrate::migrate;
    use rusqlite::Connection;

    #[test]
    fn a_tickets_texts_are_found_without_reading_all() {
        let mut db = Connection::open_in_memory().expect("open");
        migrate(&mut db).expect("a store");
        let plan: Vec<String> = db
            .prepare(&format!(
                "EXPLAIN QUERY PLAN SELECT x.id FROM outbox_texts x {OF_A_TICKET}"
            ))
            .and_then(|mut q| q.query_map(["/work/repo", "1"], |r| r.get(3))?.collect())
            .expect("a plan");
        let by_index = plan
            .iter()
            .any(|step| step.contains("outbox_texts_by_ticket"));
        assert!(by_index, "{plan:?}");
        assert!(
            plan.iter().all(|step| !step.starts_with("SCAN")),
            "{plan:?}"
        );
    }
}
