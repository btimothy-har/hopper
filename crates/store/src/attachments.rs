//! What is known of the files that come with posts. Their bytes are beside the store, in the server's care.

use crate::{Result, Store, deliveries, stored, unreadable};
use hopper_domain::attachments::{self as rules, AttachmentType, WAITS_MS};
use hopper_domain::leftovers::is_left_over;
use hopper_domain::{AttachmentId, Caller};
use hopper_protocol::Attachment;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use std::collections::HashMap;

const ATTACHMENT: &str =
    "SELECT id, name, kind, size, removed_at, post_id, used_at FROM attachments";

fn attachment(r: &Row<'_>) -> Result<Attachment> {
    let kind: String = r.get(2)?;
    Ok(Attachment {
        id: stored::attachment_id(&r.get::<_, String>(0)?)?,
        name: r.get(1)?,
        kind: AttachmentType::parse(&kind).ok_or_else(|| unreadable("a type of file"))?,
        size: u64::try_from(r.get::<_, i64>(3)?).map_err(|_| unreadable("a size"))?,
        removed_at: r.get(4)?,
    })
}

pub(crate) fn select(db: &Connection, which: &str) -> Result<Vec<Attachment>> {
    let mut query = db.prepare(&format!("{ATTACHMENT} {which}"))?;
    let mut rows = query.query([])?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(attachment(row)?);
    }
    Ok(found)
}

/// The files of these posts, each in the order they were given.
pub(crate) fn of_posts(db: &Connection, posts: &[i64]) -> Result<HashMap<i64, Vec<Attachment>>> {
    let posts = serde_json::to_string(posts).map_err(|_| unreadable("a post"))?;
    let mut query = db.prepare_cached(&format!(
        "{ATTACHMENT} WHERE post_id IN (SELECT value FROM json_each(?1)) ORDER BY post_id, position"
    ))?;
    let mut rows = query.query([posts])?;
    let mut found: HashMap<i64, Vec<Attachment>> = HashMap::new();
    while let Some(row) = rows.next()? {
        found.entry(row.get(5)?).or_default().push(attachment(row)?);
    }
    Ok(found)
}

/// Gives files that wait to the post that names them. They then belong to it for good.
pub(crate) fn give(
    tx: &Transaction<'_>,
    post: i64,
    files: &[AttachmentId],
    now: i64,
) -> Result<()> {
    let mut give = tx.prepare_cached(
        "UPDATE attachments SET post_id = ?2, position = ?3, used_at = ?4 WHERE id = ?1 AND post_id IS NULL",
    )?;
    for (position, file) in files.iter().enumerate() {
        if give.execute(params![file.as_str(), post, position as i64, now])? == 0 {
            return Err(rules::not_waiting().into());
        }
    }
    Ok(())
}

/// Notes that an agent was told of the files of a post.
pub(crate) fn used(tx: &Transaction<'_>, post: i64, now: i64) -> Result<()> {
    tx.prepare_cached("UPDATE attachments SET used_at = MAX(used_at, ?2) WHERE post_id = ?1")?
        .execute([post, now])?;
    Ok(())
}

impl Store {
    /// Writes down a file whose bytes are there. It waits for its post.
    pub fn add_attachment(&self, caller: &Caller, file: &Attachment, now: i64) -> Result<()> {
        rules::may_send(caller)?;
        let size = i64::try_from(file.size).map_err(|_| unreadable("a size"))?;
        self.write(|tx| {
            tx.execute(
                "INSERT INTO attachments (id, name, kind, size, sent_at, used_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![file.id.as_str(), file.name, file.kind.as_str(), size, now],
            )?;
            Ok(())
        })
    }

    /// One file, whether its bytes are still there or not.
    pub fn attachment(&self, id: &AttachmentId) -> Result<Option<Attachment>> {
        self.read(|db| {
            let mut query = db.prepare_cached(&format!("{ATTACHMENT} WHERE id = ?1"))?;
            let mut rows = query.query([id.as_str()])?;
            rows.next()?.map(attachment).transpose()
        })
    }

    /// Notes that the person opened a file.
    pub fn attachment_opened(&self, id: &AttachmentId, now: i64) -> Result<()> {
        self.write(|tx| {
            tx.prepare_cached("UPDATE attachments SET used_at = MAX(used_at, ?2) WHERE id = ?1")?
                .execute(params![id.as_str(), now])?;
            Ok(())
        })
    }

    /// Lets go of the files that nobody used for `days`, and of those that waited too long for a post. Answers with
    /// them, so that their bytes can go. With 0 days those of posts stay.
    ///
    /// A file stays as long as a ticket that is not closed has it or names it: a foreman passes a file on by writing
    /// where it is.
    pub fn let_go_of_attachments(&self, days: u32, now: i64) -> Result<Vec<Attachment>> {
        self.write(|tx| {
            let mut gone = Vec::new();
            let mut waited = tx.prepare_cached(
                "DELETE FROM attachments WHERE post_id IS NULL AND sent_at <= ?1
                 RETURNING id, name, kind, size, removed_at",
            )?;
            let mut rows = waited.query([now - WAITS_MS])?;
            while let Some(row) = rows.next()? {
                gone.push(attachment(row)?);
            }

            let mut query = tx.prepare_cached(&format!(
                "{ATTACHMENT} WHERE post_id IS NOT NULL AND removed_at IS NULL ORDER BY post_id, position"
            ))?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                let (file, post, used_at) = (attachment(row)?, row.get(5)?, row.get(6)?);
                if !is_left_over(used_at, days, now) || is_needed(tx, &file.id, post)? {
                    continue;
                }
                tx.prepare_cached("UPDATE attachments SET removed_at = ?2 WHERE id = ?1")?
                    .execute(params![file.id.as_str(), now])?;
                deliveries::announce(tx, post, now)?;
                gone.push(file);
            }
            Ok(gone)
        })
    }
}

/// Whether a ticket that is not closed has the file in its conversation, or names it there or in its own words.
fn is_needed(db: &Connection, file: &AttachmentId, post: i64) -> Result<bool> {
    let found: Option<i64> = db
        .prepare_cached(
            "SELECT t.id FROM tickets t JOIN conversations c ON c.ticket_id = t.id
             WHERE t.state <> 'closed' AND (instr(t.body, ?1) > 0 OR EXISTS (
                 SELECT 1 FROM posts s WHERE s.conversation_id = c.id AND (s.id = ?2 OR instr(s.text, ?1) > 0)))
             LIMIT 1",
        )?
        .query_row(params![file.as_str(), post], |r| r.get(0))
        .optional()?;
    Ok(found.is_some())
}
