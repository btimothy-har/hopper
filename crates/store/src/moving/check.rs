//! Holds what came out of a file against everything that the rest of Hopper takes for granted. A refusal says what kind
//! of thing is wrong, and its number where it has one.

use super::rows::{self, Ids};
use super::{damaged, not_ours};
use crate::walkthroughs as kept;
use crate::{Result, Store, attachments, conversations, stored, unreadable, worksites};
use hopper_domain::attachments::{self as files, AttachmentType};
use hopper_domain::deliveries::News;
use hopper_domain::scratchpad::NewEntry;
use hopper_domain::tickets::{self, TicketNumber};
use hopper_domain::walkthroughs;
use hopper_domain::{AttachmentId, Caller, Refusal, WorksiteKey, fleet, printable_line, routines};
use hopper_protocol::Attachment;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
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
        return Err(damaged());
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

/// A row that names another one that is not there.
pub(super) fn references(db: &Connection) -> Result<()> {
    let found: Option<(String, Option<i64>)> = db
        .query_row("PRAGMA foreign_key_check", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    let Some((name, row)) = found else {
        return Ok(());
    };
    let table = rows::known(&name).ok_or_else(damaged)?;
    let lead = table.leads().zip(row).and_then(|(leads, row)| {
        let sql = format!("SELECT {leads} FROM {name} WHERE rowid = ?1");
        db.query_row(&sql, [row], |r| r.get(0)).ok()
    });
    Err(not_ours(&table.name(db, lead, Ids::OfTheStore)))
}

/// Something that must not be there: its table, words for it in which `{}` is the row's name, and a query for what leads
/// to the row's number.
type Never = (&'static str, &'static str, &'static str);

/// The store's own checks and references hold already.
const NEVER: &[Never] = &[
    // One worksite, with the channel that each one has.
    (
        "worksites",
        "the number of worksites",
        "SELECT NULL WHERE (SELECT COUNT(*) FROM worksites) <> 1",
    ),
    (
        "conversations",
        "the channel that every worksite has",
        "SELECT NULL WHERE NOT EXISTS (SELECT 1 FROM conversations WHERE channel = 'general' AND archived_at IS NULL)",
    ),
    // Somebody or something that would not be found.
    (
        "floors",
        "{}",
        "SELECT NULL FROM floors d WHERE NOT EXISTS (SELECT 1 FROM agents WHERE floor_id = d.id AND kind = 'foreman')",
    ),
    (
        "jobs",
        "{}",
        "SELECT NULL FROM jobs b WHERE NOT EXISTS (SELECT 1 FROM agents WHERE job_id = b.id AND floor_id = b.floor_id)",
    ),
    (
        "agents",
        "{}",
        "SELECT NULL FROM agents a WHERE NOT EXISTS (SELECT 1 FROM conversations WHERE agent_id = a.id)",
    ),
    (
        "tickets",
        "{}",
        "SELECT number FROM tickets t WHERE NOT EXISTS (SELECT 1 FROM conversations WHERE ticket_id = t.id)",
    ),
    (
        "ticket_labels",
        "{}",
        "SELECT ticket_id FROM ticket_labels l WHERE NOT EXISTS (SELECT 1 FROM labels WHERE name = l.name)",
    ),
    (
        "deliveries",
        "{}",
        "SELECT d.post_id FROM sessions r JOIN deliveries d ON d.taken_by = r.id WHERE d.agent_id <> r.agent_id",
    ),
    (
        "attachments",
        "{}",
        "SELECT NULL FROM attachments WHERE post_id IS NULL",
    ),
    // A point in one conversation that is in another.
    (
        "summaries",
        "{}",
        "SELECT NULL FROM summaries m JOIN posts s ON s.id = m.through WHERE s.conversation_id <> m.conversation_id",
    ),
    (
        "channel_summaries",
        "{}",
        "SELECT NULL FROM channel_summaries m JOIN posts s ON s.id = m.through
      WHERE s.conversation_id <> m.conversation_id",
    ),
    // A comment that others would read before it was sent, or under something else than it is about.
    (
        "walkthrough_comments",
        "{}",
        "SELECT c.walkthrough_id FROM walkthrough_comments c JOIN walkthrough_comments o ON o.id = c.answers
         WHERE o.walkthrough_id <> c.walkthrough_id OR o.answers IS NOT NULL OR o.post_id IS NULL",
    ),
    (
        "walkthrough_comments",
        "{}",
        "SELECT c.walkthrough_id FROM walkthrough_comments c JOIN walkthroughs w ON w.id = c.walkthrough_id
         JOIN posts s ON s.id = c.post_id JOIN conversations v ON v.id = s.conversation_id
         WHERE v.ticket_id IS NOT w.ticket_id OR s.author_kind <> c.author_kind OR s.author_agent IS NOT c.author_agent",
    ),
    (
        "walkthrough_comments",
        "{}",
        "SELECT c.walkthrough_id FROM walkthrough_comments c JOIN walkthroughs w ON w.id = c.walkthrough_id
         WHERE c.number > w.last_comment",
    ),
    (
        "worksites",
        "the count of walkthroughs",
        "SELECT NULL FROM worksites WHERE last_walkthrough < (SELECT COALESCE(MAX(number), 0) FROM walkthroughs)",
    ),
    // A number that would be given out again, or an order that is not the one of the numbers.
    (
        "worksites",
        "the count of tickets",
        "SELECT NULL FROM worksites WHERE last_ticket < (SELECT COALESCE(MAX(number), 0) FROM tickets)",
    ),
    (
        "worksites",
        "the count of posts",
        "SELECT NULL FROM worksites WHERE last_post < (SELECT COALESCE(MAX(number), 0) FROM posts)",
    ),
    (
        "posts",
        "the number of {}",
        "SELECT number FROM (SELECT number, lag(number) OVER (ORDER BY id) AS before FROM posts) WHERE number <= before",
    ),
];

/// What must not be there once everything is closed.
const STILL_OPEN: &[Never] = &[
    (
        "floors",
        "{}",
        "SELECT NULL FROM floors WHERE ended_at IS NULL",
    ),
    (
        "jobs",
        "{}",
        "SELECT NULL FROM jobs WHERE closed_at IS NULL",
    ),
    (
        "sessions",
        "{}",
        "SELECT NULL FROM sessions WHERE ended_at IS NULL",
    ),
    (
        "blueprints",
        "{}",
        "SELECT NULL FROM blueprints WHERE stage NOT IN ('finished', 'stopped')",
    ),
    (
        "tickets",
        "{}",
        "SELECT number FROM tickets WHERE holder_agent IS NOT NULL OR (assigned_job IS NOT NULL AND state <> 'closed')",
    ),
];

/// Says that a row is not as it should be, by its table, the words for it and what leads to its number.
fn wrong_row(db: &Connection, table: &str, words: &str, lead: Option<i64>) -> crate::StoreError {
    let Some(table) = rows::known(table) else {
        return damaged();
    };
    not_ours(&words.replace("{}", &table.name(db, lead, Ids::OfTheStore)))
}

fn hold(db: &Connection, never: &[Never]) -> Result<()> {
    for (table, words, sql) in never {
        let found: Option<Option<i64>> = db.query_row(sql, [], |r| r.get(0)).optional()?;
        if let Some(lead) = found {
            return Err(wrong_row(db, table, words, lead));
        }
    }
    Ok(())
}

pub(super) fn is_closed(store: &Store) -> Result<()> {
    store.read(|db| hold(db, STILL_OPEN))
}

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

fn is_news(raw: &str) -> std::result::Result<String, Refusal> {
    let news = News::parse(raw).map(|_| raw.to_owned());
    news.ok_or_else(|| Refusal::invalid("that is no news"))
}

fn is_level(raw: &str) -> std::result::Result<String, Refusal> {
    let level = stored::job_level(raw).map(|_| raw.to_owned());
    level.map_err(|_| Refusal::invalid("that is no level"))
}

/// A table, the words for what a column of it has, that column, and its rule.
const NAMES: &[(&str, &str, &str, Rule)] = &[
    (
        "worksites",
        "the name of the worksite",
        "label",
        worksite_name,
    ),
    (
        "worksites",
        "the identity of the worksite",
        "identity",
        identity,
    ),
    ("conversations", "the name of a channel", "channel", |raw| {
        hopper_domain::conversations::channel_name(raw)
    }),
    (
        "conversations",
        "the description of a channel",
        "description",
        |raw| hopper_domain::conversations::channel_description(raw),
    ),
    ("tickets", "the title of {}", "title", |raw| {
        tickets::title(raw)
    }),
    ("tickets", "the text of {}", "body", |raw| {
        tickets::body(raw)
    }),
    ("labels", "the name of {}", "name", |raw| {
        tickets::label(raw)
    }),
    ("ticket_links", "{}", "value", |raw| {
        tickets::link(Some(raw)).map(Option::unwrap_or_default)
    }),
    ("jobs", "the name of {}", "name", |raw| fleet::job_name(raw)),
    ("jobs", "the level of {}", "level", is_level),
    ("routines", "the name of {}", "name", |raw| {
        routines::name(raw)
    }),
    ("routines", "the words of {}", "words", |raw| {
        routines::words(raw)
    }),
    ("routines", "the time zone of {}", "zone", |raw| {
        Ok(printable_line(raw))
    }),
    ("attachments", "the name of {}", "name", |raw| {
        files::name(raw)
    }),
    ("walkthrough_comments", "{}", "text", |raw| {
        walkthroughs::comment(raw)
    }),
    ("deliveries", "{}", "news", is_news),
    ("floors", "the id of {}", "id", |raw| {
        hopper_domain::FloorId::parse(raw).map(|id| id.to_string())
    }),
    ("sessions", "the id of {}", "id", |raw| {
        hopper_domain::SessionId::parse(raw).map(|id| id.to_string())
    }),
];

/// Reads everything as the server would, and holds names against the rules for new ones.
pub(super) fn all(store: &Store, worksite: &WorksiteKey) -> Result<()> {
    let human = &Caller::Human;
    store.read(|db| {
        hold(db, NEVER)?;
        for (table, words, column, rule) in NAMES {
            let leads = rows::known(table).and_then(rows::Table::leads);
            let sql = format!(
                "SELECT {column}, {} FROM {table} WHERE {column} IS NOT NULL",
                leads.unwrap_or("NULL")
            );
            let mut query = db.prepare(&sql)?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                let raw: String = row.get(0)?;
                if rule(&raw).ok().as_ref() != Some(&raw) {
                    return Err(wrong_row(db, table, words, row.get(1)?));
                }
            }
        }
        notes(db)?;
        let all = "SELECT id, number FROM walkthroughs";
        let mut query = db.prepare(all)?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let (id, number): (i64, i64) = (row.get(0)?, row.get(1)?);
            if !matches!(walkthrough(db, id), Ok(true)) {
                return Err(not_ours(&format!("walkthrough {number}")));
            }
        }
        for id in numbers(db, "SELECT id FROM conversations")? {
            posts(db, id)?;
        }
        files(db)
            .map(drop)
            .map_err(|_| wrong_row(db, "attachments", "{}", None))
    })?;
    for number in store.read(|db| numbers(db, "SELECT number FROM tickets"))? {
        let not_read = || not_ours(&format!("ticket {number}"));
        let number = u32::try_from(number).map_err(|_| not_read())?;
        store
            .ticket(human, worksite, TicketNumber(number))
            .map_err(|_| not_read())?;
    }
    let read = [
        ("a label", store.labels(human, worksite).map(drop)),
        ("a Foreman or Job", store.agents(None, true).map(drop)),
        ("a routine", store.routines(human, worksite).map(drop)),
        ("a blueprint", store.blueprints(None, None, true).map(drop)),
    ];
    for (what, read) in read {
        read.map_err(|_| not_ours(what))?;
    }
    // It can be written out again as well.
    store.read(|db| rows::each(db, worksite, |_, _| Ok(())))
}

fn posts(db: &Connection, conversation: i64) -> Result<()> {
    if conversations::by_id(db, conversation).is_err() {
        let sql = "SELECT ticket_id FROM conversations WHERE id = ?1";
        let ticket = db.query_row(sql, [conversation], |r| r.get(0))?;
        return Err(wrong_row(db, "conversations", "{}", ticket));
    }
    let mut before = i64::MAX;
    while let Ok(page) = conversations::posts_before(db, conversation, before, PAGE) {
        match page.first() {
            Some(first) => before = first.id,
            None => return Ok(()),
        }
    }
    // One of that page, so they are read one by one.
    loop {
        let Ok(one) = conversations::posts_before(db, conversation, before, 1) else {
            let sql = "SELECT number FROM posts WHERE conversation_id = ?1 AND id < ?2 ORDER BY id DESC LIMIT 1";
            let number = db
                .query_row(sql, [conversation, before], |r| r.get(0))
                .optional()?;
            return Err(wrong_row(db, "posts", "{}", number));
        };
        match one.first() {
            Some(first) => before = first.id,
            None => return Err(wrong_row(db, "posts", "{}", None)),
        }
    }
}

fn notes(db: &Connection) -> Result<()> {
    let mut query =
        db.prepare("SELECT text, evidence, standing_rule, number FROM scratchpad_entries")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let (text, evidence): (String, Option<String>) = (row.get(0)?, row.get(1)?);
        let new = NewEntry::new(&text, evidence.as_deref(), row.get(2)?);
        if !new.is_ok_and(|new| (new.text, new.evidence) == (text, evidence)) {
            return Err(wrong_row(db, "scratchpad_entries", "{}", row.get(3)?));
        }
    }
    Ok(())
}

/// Whether a walkthrough is what the rules would make of it again, and its comments are about places in it.
fn walkthrough(db: &Connection, id: i64) -> Result<bool> {
    let (title, stops): (String, String) = db.query_row(
        "SELECT title, stops FROM walkthroughs WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let quoted = serde_json::to_string(&title).map_err(|_| unreadable("a title"))?;
    let draft = hopper_protocol::read_draft(&format!(r#"{{"title":{quoted},"stops":{stops}}}"#))?;
    let kept = kept::stops_of(db, id)?;
    let changes = kept::changes_of(db, id, None)?;
    // First, since everything else counts with its numbers.
    if !changes.iter().all(walkthroughs::FileChange::is_sound) {
        return Ok(false);
    }
    let mut query = db.prepare(
        "SELECT name, content, kind FROM walkthrough_files WHERE walkthrough_id = ?1 ORDER BY name",
    )?;
    let mut rows = query.query([id])?;
    let mut files = Vec::new();
    while let Some(row) = rows.next()? {
        let (name, content, kind): (String, Vec<u8>, String) =
            (row.get(0)?, row.get(1)?, row.get(2)?);
        if walkthroughs::FileType::of(&content).map(|kind| kind.as_str()) != Some(&kind) {
            return Ok(false);
        }
        files.push(walkthroughs::File { name, content });
    }
    let checked = walkthroughs::check(&draft, &files, &changes)?;
    let is_same = checked.title == title
        && checked.stops == kept
        && files.iter().map(|file| &file.name).eq(&checked.files);
    let places =
        "SELECT about FROM walkthrough_comments WHERE walkthrough_id = ?1 AND about IS NOT NULL";
    let mut query = db.prepare(places)?;
    let mut rows = query.query([id])?;
    while let Some(row) = rows.next()? {
        let place: String = row.get(0)?;
        let place: walkthroughs::Place =
            serde_json::from_str(&place).map_err(|_| unreadable("a place"))?;
        if walkthroughs::check_place(place.clone(), &kept, &changes)? != place {
            return Ok(false);
        }
    }
    Ok(is_same)
}

fn numbers(db: &Connection, sql: &str) -> Result<Vec<i64>> {
    let mut query = db.prepare(sql)?;
    let found = query.query_map([], |r| r.get(0))?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}
