//! Holds what came out of a file against everything that the rest of Hopper takes for granted. The caller says that
//! something is wrong, and not what.

use super::{rows, wrong};
use crate::{Result, Store, attachments, conversations, stored, unreadable, worksites};
use hopper_domain::attachments::{self as files, AttachmentType};
use hopper_domain::deliveries::News;
use hopper_domain::scratchpad::NewEntry;
use hopper_domain::tickets::{self, TicketNumber};
use hopper_domain::{AttachmentId, Caller, Refusal, WorksiteKey, fleet, printable_line, routines};
use hopper_protocol::Attachment;
use rusqlite::{Connection, Transaction, params};
use std::collections::HashSet;

/// How many posts are read at a time.
const PAGE: usize = 1000;

pub(super) fn file_id(raw: &str) -> Option<AttachmentId> {
    AttachmentId::parse(raw).ok()
}

pub(super) fn files_of(db: &Connection, which: &str) -> Result<Vec<Attachment>> {
    attachments::select(db, &format!("WHERE {which} ORDER BY post_id, position"))
}

pub(super) fn files(db: &Connection) -> Result<Vec<Attachment>> {
    files_of(db, "post_id IS NOT NULL")
}

/// Holds the bytes of a file against its row. What it is, the bytes say.
pub(super) fn arrived(tx: &Transaction<'_>, id: &AttachmentId, content: &[u8]) -> Result<()> {
    let size = i64::try_from(content.len()).map_err(|_| unreadable("a size"))?;
    let known = tx.execute(
        "UPDATE attachments SET kind = ?3 WHERE id = ?1 AND size = ?2 AND removed_at IS NULL",
        params![id.as_str(), size, AttachmentType::of(content).as_str()],
    )?;
    if known == 0 {
        return Err(wrong());
    }
    Ok(())
}

/// A file without bytes was cleared away where it came from.
pub(super) fn the_rest_was_cleared_away(
    tx: &Transaction<'_>,
    arrived: &HashSet<AttachmentId>,
    now: i64,
) -> Result<()> {
    let ids = rusqlite::types::Value::Text(
        serde_json::to_string(arrived).map_err(|_| unreadable("a file"))?,
    );
    tx.execute(
        "UPDATE attachments SET removed_at = ?2
         WHERE removed_at IS NULL AND id NOT IN (SELECT value FROM json_each(?1))",
        params![ids, now],
    )?;
    Ok(())
}

/// What must not be there once everything is closed. The store's own checks and references hold already.
const NEVER: &[&str] = &[
    // One worksite, with the channel that each one has.
    "SELECT 1 FROM worksites WHERE (SELECT COUNT(*) FROM worksites) <> 1",
    "SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM worksites)",
    "SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM conversations WHERE channel = 'general' AND archived_at IS NULL)",
    // Something that is still under way.
    "SELECT 1 FROM floors WHERE ended_at IS NULL",
    "SELECT 1 FROM jobs WHERE closed_at IS NULL",
    "SELECT 1 FROM sessions WHERE ended_at IS NULL",
    "SELECT 1 FROM blueprints WHERE stage NOT IN ('finished', 'stopped')",
    "SELECT 1 FROM tickets WHERE holder_agent IS NOT NULL OR (assigned_job IS NOT NULL AND state <> 'closed')",
    // Somebody or something that would not be found.
    "SELECT 1 FROM floors d WHERE NOT EXISTS (SELECT 1 FROM agents WHERE floor_id = d.id AND kind = 'foreman')",
    "SELECT 1 FROM jobs b WHERE NOT EXISTS (SELECT 1 FROM agents WHERE job_id = b.id AND floor_id = b.floor_id)",
    "SELECT 1 FROM agents a WHERE NOT EXISTS (SELECT 1 FROM conversations WHERE agent_id = a.id)",
    "SELECT 1 FROM tickets t WHERE NOT EXISTS (SELECT 1 FROM conversations WHERE ticket_id = t.id)",
    "SELECT 1 FROM ticket_labels l WHERE NOT EXISTS (SELECT 1 FROM labels WHERE name = l.name)",
    "SELECT 1 FROM sessions r JOIN deliveries d ON d.taken_by = r.id WHERE d.agent_id <> r.agent_id",
    "SELECT 1 FROM attachments WHERE post_id IS NULL",
    // A point in one conversation that is in another.
    "SELECT 1 FROM summaries m JOIN posts s ON s.id = m.through WHERE s.conversation_id <> m.conversation_id",
    "SELECT 1 FROM channel_summaries m JOIN posts s ON s.id = m.through WHERE s.conversation_id <> m.conversation_id",
    // A number that would be given out again, or an order that is not the one of the numbers.
    "SELECT 1 FROM worksites WHERE last_ticket < (SELECT COALESCE(MAX(number), 0) FROM tickets)",
    "SELECT 1 FROM worksites WHERE last_post < (SELECT COALESCE(MAX(number), 0) FROM posts)",
    "SELECT 1 FROM (SELECT number, lag(number) OVER (ORDER BY id) AS before FROM posts) WHERE number <= before",
];

/// A text that has to be as the rule for it would have written it.
type Rule = fn(&str) -> std::result::Result<String, Refusal>;

fn worksite_name(raw: &str) -> std::result::Result<String, Refusal> {
    match raw.chars().count() {
        1..=worksites::MAX_LABEL => Ok(printable_line(raw)),
        _ => Err(Refusal::invalid("a worksite's name is short")),
    }
}

fn identity(raw: &str) -> std::result::Result<String, Refusal> {
    let is_plain = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if raw.len() == 32 && raw.bytes().all(is_plain) {
        return Ok(raw.to_owned());
    }
    Err(Refusal::invalid("that is no worksite's identity"))
}

const NAMES: &[(&str, Rule)] = &[
    ("SELECT label FROM worksites", worksite_name),
    ("SELECT identity FROM worksites", identity),
    (
        "SELECT channel FROM conversations WHERE channel IS NOT NULL",
        |raw| hopper_domain::conversations::channel_name(raw),
    ),
    ("SELECT title FROM tickets", |raw| tickets::title(raw)),
    ("SELECT body FROM tickets", |raw| tickets::body(raw)),
    ("SELECT name FROM labels", |raw| tickets::label(raw)),
    ("SELECT value FROM ticket_links", |raw| {
        tickets::link(Some(raw)).map(Option::unwrap_or_default)
    }),
    ("SELECT name FROM jobs", |raw| fleet::job_name(raw)),
    ("SELECT name FROM routines", |raw| routines::name(raw)),
    ("SELECT words FROM routines", |raw| routines::words(raw)),
    ("SELECT zone FROM routines", |raw| Ok(printable_line(raw))),
    ("SELECT name FROM attachments", |raw| files::name(raw)),
    ("SELECT id FROM floors", |raw| {
        hopper_domain::FloorId::parse(raw).map(|id| id.to_string())
    }),
    ("SELECT id FROM sessions", |raw| {
        hopper_domain::SessionId::parse(raw).map(|id| id.to_string())
    }),
];

/// Reads everything as the server would, and holds names against the rules for new ones.
pub(super) fn all(store: &Store, worksite: &WorksiteKey) -> Result<()> {
    let human = &Caller::Human;
    store.read(|db| {
        for never in NEVER {
            if db.prepare(never)?.exists([])? {
                return Err(wrong());
            }
        }
        for (names, rule) in NAMES {
            let mut query = db.prepare(names)?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                let raw: String = row.get(0)?;
                if rule(&raw)? != raw {
                    return Err(wrong());
                }
            }
        }
        notes(db)?;
        let about = "SELECT DISTINCT news FROM deliveries WHERE news IS NOT NULL";
        for news in super::named(db, about)? {
            News::parse(&news).ok_or_else(|| unreadable("a delivery"))?;
        }
        for id in numbers(db, "SELECT id FROM conversations")? {
            conversations::by_id(db, id)?;
            let mut before = i64::MAX;
            loop {
                let page = conversations::posts_before(db, id, before, PAGE)?;
                match page.first() {
                    Some(first) => before = first.id,
                    None => break,
                }
            }
        }
        for level in super::named(db, "SELECT DISTINCT level FROM jobs")? {
            stored::job_level(&level)?;
        }
        files(db).map(drop)
    })?;
    for number in store.read(|db| numbers(db, "SELECT number FROM tickets"))? {
        let number = u32::try_from(number).map_err(|_| unreadable("a ticket"))?;
        store.ticket(human, worksite, TicketNumber(number))?;
    }
    store.labels(human, worksite)?;
    store.agents(None, true)?;
    store.routines(human, worksite)?;
    store.blueprints(None, None, true)?;
    // It can be written out again as well.
    store.read(|db| rows::each(db, worksite, |_, _| Ok(())))
}

fn notes(db: &Connection) -> Result<()> {
    let mut query = db.prepare("SELECT text, evidence, standing_rule FROM scratchpad_entries")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let (text, evidence): (String, Option<String>) = (row.get(0)?, row.get(1)?);
        let new = NewEntry::new(&text, evidence.as_deref(), row.get(2)?)?;
        if (new.text, new.evidence) != (text, evidence) {
            return Err(wrong());
        }
    }
    Ok(())
}

fn numbers(db: &Connection, sql: &str) -> Result<Vec<i64>> {
    let mut query = db.prepare(sql)?;
    let found = query.query_map([], |r| r.get(0))?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}
