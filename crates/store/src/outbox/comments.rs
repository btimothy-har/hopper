//! The person's comments on a version of a text. They wait here until they are sent, and no agent sees them before that.
//! A post in the ticket brings them, and names them by their numbers, so that each text is in one place.

use super::read::{content, find_content};
use super::{Found, find, json, standing};
use crate::conversations::key_taken;
use crate::{Result, Store, unreadable};
use hopper_domain::conversations::key;
use hopper_domain::outbox::{Content, OutboxNumber, Stage, check_place, label};
use hopper_domain::walkthroughs::{check_not_sent, check_unsent, comment, may_keep};
use hopper_domain::{Caller, Refusal, WorksiteKey};
use hopper_protocol::{KeepTextComment, SentTextComments, TextComment};
use rusqlite::{Connection, OptionalExtension, Params, Transaction, params};
use std::collections::HashMap;

/// The comments on a text that a post brought, as an agent is handed them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BroughtText {
    pub text: OutboxNumber,
    pub title: String,
    pub comments: Vec<TextComment>,
    /// Whether the text still waits for the next version, which is the answer to them.
    pub is_returned: bool,
}

fn no_comment() -> Refusal {
    Refusal::not_found("there is no such comment on this text")
}

fn select(
    db: &Connection,
    text: i64,
    which: &str,
    params: impl Params,
) -> Result<Vec<TextComment>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT c.number, c.version, c.about, c.text, c.at, s.at
         FROM outbox_comments c LEFT JOIN posts s ON s.id = c.post_id {which} ORDER BY c.number"
    ))?;
    let mut rows = query.query(params)?;
    let mut versions: HashMap<u32, Content> = HashMap::new();
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let version = r.get(1)?;
        let about: String = r.get(2)?;
        let place = serde_json::from_str(&about).map_err(|_| unreadable("a place"))?;
        if let std::collections::hash_map::Entry::Vacant(free) = versions.entry(version) {
            free.insert(content(db, text, version)?);
        }
        found.push(TextComment {
            number: r.get(0)?,
            version,
            place,
            label: label(place, version, &versions[&version]),
            text: r.get(3)?,
            at: r.get(4)?,
            sent_at: r.get(5)?,
        });
    }
    Ok(found)
}

/// Those that the caller may see.
pub(super) fn of(db: &Connection, caller: &Caller, text: i64) -> Result<Vec<TextComment>> {
    select(
        db,
        text,
        "WHERE c.text_id = ?1 AND (?2 OR c.post_id IS NOT NULL)",
        params![text, *caller == Caller::Human],
    )
}

fn one(db: &Connection, text: i64, number: u32) -> Result<TextComment> {
    let which = "WHERE c.text_id = ?1 AND c.number = ?2";
    let found = select(db, text, which, params![text, number])?.pop();
    found.ok_or_else(|| no_comment().into())
}

/// The numbers of those that wait to be sent.
pub(super) fn unsent(db: &Connection, text: i64) -> Result<Vec<u32>> {
    Ok(db
        .prepare_cached(
            "SELECT number FROM outbox_comments WHERE text_id = ?1 AND post_id IS NULL ORDER BY number",
        )?
        .query_map([text], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Notes that this post brought all that waited.
pub(super) fn sent_with(tx: &Transaction<'_>, text: i64, post: i64) -> Result<()> {
    tx.prepare_cached(
        "UPDATE outbox_comments SET post_id = ?2 WHERE text_id = ?1 AND post_id IS NULL",
    )?
    .execute([text, post])?;
    Ok(())
}

/// The numbers of the comments that each of these posts brought.
pub(crate) fn numbers_of_posts(
    db: &Connection,
    posts: &[i64],
) -> Result<HashMap<i64, SentTextComments>> {
    let mut query = db.prepare_cached(
        "SELECT c.post_id, x.number, c.number FROM outbox_comments c JOIN outbox_texts x ON x.id = c.text_id
         WHERE c.post_id IN (SELECT value FROM json_each(?1)) ORDER BY c.post_id, c.number",
    )?;
    let mut rows = query.query([json(&posts)?])?;
    let mut found: HashMap<i64, SentTextComments> = HashMap::new();
    while let Some(r) = rows.next()? {
        let text = OutboxNumber(r.get(1)?);
        let sent = found.entry(r.get(0)?).or_insert_with(|| SentTextComments {
            text,
            comments: vec![],
        });
        sent.comments.push(r.get(2)?);
    }
    Ok(found)
}

/// The comments themselves, for a post that brought some.
pub(crate) fn of_post(db: &Connection, post: i64) -> Result<Option<BroughtText>> {
    let found: Option<(i64, u32, String, String)> = db
        .prepare_cached(
            "SELECT x.id, x.number, v.content ->> 'title', x.standing FROM outbox_comments c JOIN outbox_texts x ON x.id = c.text_id
             JOIN outbox_versions v ON v.text_id = x.id AND v.number = c.version
             WHERE c.post_id = ?1 ORDER BY c.version DESC LIMIT 1",
        )?
        .query_row([post], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .optional()?;
    let Some((id, number, title, stands)) = found else {
        return Ok(None);
    };
    Ok(Some(BroughtText {
        text: OutboxNumber(number),
        title,
        comments: select(db, id, "WHERE c.post_id = ?1", [post])?,
        is_returned: matches!(standing(&stands)?.stage, Stage::Returned { .. }),
    }))
}

/// The number of the comment that a key was used for on this text. Only the person writes them.
fn written_before(db: &Connection, found: &Found, key: &str) -> Result<Option<u32>> {
    let used: Option<(i64, u32)> = db
        .prepare_cached("SELECT text_id, number FROM outbox_comments WHERE key = ?1")?
        .query_row([key], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    match used {
        Some((text, _)) if text != found.id => Err(key_taken().into()),
        used => Ok(used.map(|(_, number)| number)),
    }
}

/// The row of a comment that was not sent yet.
fn waiting(db: &Connection, text: i64, number: u32) -> Result<i64> {
    let (id, is_sent) = db
        .prepare_cached(
            "SELECT id, post_id IS NOT NULL FROM outbox_comments WHERE text_id = ?1 AND number = ?2",
        )?
        .query_row(params![text, number], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(no_comment)?;
    check_not_sent(is_sent)?;
    Ok(id)
}

impl Store {
    /// Writes a comment of the person down. It waits until they send the text back, or say no to it.
    pub fn write_text_comment(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: OutboxNumber,
        wanted: &KeepTextComment,
        now: i64,
    ) -> Result<TextComment> {
        may_keep(caller)?;
        let text = comment(&wanted.text)?;
        let key = wanted.key.as_deref().map(key).transpose()?;
        self.write(|tx| {
            let found = find(tx, caller, worksite, number)?;
            if let Some(key) = &key
                && let Some(number) = written_before(tx, &found, key)?
            {
                return one(tx, found.id, number);
            }
            found.standing.stage.check_open()?;
            check_unsent(unsent(tx, found.id)?.len())?;
            let version = wanted.version;
            check_place(wanted.place, &find_content(tx, found.id, version)?)?;
            let number: u32 = tx.query_row(
                "UPDATE outbox_texts SET last_comment = last_comment + 1 WHERE id = ?1 RETURNING last_comment",
                [found.id],
                |r| r.get(0),
            )?;
            tx.prepare_cached(
                "INSERT INTO outbox_comments (text_id, number, version, about, text, at, key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?
            .execute(params![
                found.id,
                number,
                version,
                json(&wanted.place)?,
                text,
                now,
                key
            ])?;
            found.announce(tx, now)?;
            one(tx, found.id, number)
        })
    }

    /// Changes the words of a comment that was not sent yet.
    pub fn edit_text_comment(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        (number, comment_number): (OutboxNumber, u32),
        text: &str,
        now: i64,
    ) -> Result<TextComment> {
        may_keep(caller)?;
        let text = comment(text)?;
        self.write(|tx| {
            let found = find(tx, caller, worksite, number)?;
            let id = waiting(tx, found.id, comment_number)?;
            let changed = tx.execute(
                "UPDATE outbox_comments SET text = ?2 WHERE id = ?1 AND text <> ?2",
                params![id, text],
            )?;
            if changed > 0 {
                found.announce(tx, now)?;
            }
            one(tx, found.id, comment_number)
        })
    }

    /// Takes a comment back that was not sent yet.
    pub fn take_back_text_comment(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        (number, comment_number): (OutboxNumber, u32),
        now: i64,
    ) -> Result<()> {
        may_keep(caller)?;
        self.write(|tx| {
            let found = find(tx, caller, worksite, number)?;
            let id = waiting(tx, found.id, comment_number)?;
            tx.execute("DELETE FROM outbox_comments WHERE id = ?1", [id])?;
            found.announce(tx, now)
        })
    }

    /// The comments on a text that a post brought, each with its place in words.
    pub fn text_comments_of_post(&self, post: i64) -> Result<Option<BroughtText>> {
        self.read(|db| of_post(db, post))
    }
}
