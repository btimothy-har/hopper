//! The summaries of channels for the person. Those that foremen read are in `summaries.rs`.

use crate::conversations::{find, posts_before};
use crate::{Result, Store, changes, stored, unreadable};
use hopper_domain::channel_summaries::{
    Channel, Failed, Parts, Point, checked, due_from, may_read, to_read,
};
use hopper_domain::{Caller, Refusal, WorksiteKey};
use hopper_protocol::{ChangeBody, ChannelSummary, ChannelSummaryResponse, ConversationKind, Post};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::HashMap;

/// What one run is to write a summary from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueSummary {
    pub conversation: i64,
    pub worksite: WorksiteKey,
    pub channel: String,
    /// What the last one says.
    pub last: Option<Parts>,
    /// The posts after it, oldest first, and never empty.
    pub posts: Vec<Post>,
    /// The channel's newest post. It is not in `posts` when there are too many for one run.
    pub newest: i64,
    /// The newest post in the last one.
    after: Option<i64>,
    as_of: i64,
}

/// What there is to do for the summaries of all channels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Summing {
    Now(Box<DueSummary>),
    /// Nothing before this time, unless somebody posts.
    From(i64),
    /// Nothing until somebody posts.
    Nothing,
}

fn of(db: &Connection, conversation: i64) -> Result<Option<ChannelSummary>> {
    let found = db
        .prepare_cached(
            "SELECT through, as_of, context,
                 (SELECT COUNT(*) FROM posts s WHERE s.conversation_id = m.conversation_id AND s.id > m.through)
             FROM channel_summaries m WHERE conversation_id = ?1",
        )?
        .query_row([conversation], |r| {
            Ok(ChannelSummary {
                through: r.get(0)?,
                as_of: r.get(1)?,
                posts_since: r.get(3)?,
                says: Parts {
                    context: r.get(2)?,
                    waiting: vec![],
                    recap: vec![],
                    decided: vec![],
                },
            })
        })
        .optional()?;
    let Some(mut summary) = found else {
        return Ok(None);
    };
    let mut query = db.prepare_cached(
        "SELECT part, text, post_id FROM channel_summary_points WHERE conversation_id = ?1 ORDER BY part, position",
    )?;
    let mut rows = query.query([conversation])?;
    while let Some(row) = rows.next()? {
        let says = &mut summary.says;
        let part = match row.get::<_, String>(0)?.as_str() {
            "waiting" => &mut says.waiting,
            "recap" => &mut says.recap,
            "decided" => &mut says.decided,
            _ => return Err(unreadable("a summary")),
        };
        part.push(Point {
            text: row.get(1)?,
            post: row.get(2)?,
        });
    }
    Ok(Some(summary))
}

/// Every open channel with posts.
fn channels(db: &Connection, failed: &HashMap<i64, Failed>) -> Result<Vec<(i64, Channel)>> {
    let mut query = db.prepare_cached(
        "SELECT c.id, n.posts, n.newest, s.at, m.through
         FROM conversations c
         JOIN (SELECT conversation_id, COUNT(*) AS posts, MAX(id) AS newest FROM posts GROUP BY conversation_id) n
             ON n.conversation_id = c.id
         JOIN posts s ON s.id = n.newest
         LEFT JOIN channel_summaries m ON m.conversation_id = c.id
         WHERE c.channel IS NOT NULL AND c.archived_at IS NULL",
    )?;
    let rows = query.query_map([], |r| {
        let id = r.get(0)?;
        let channel = Channel {
            posts: r.get::<_, u32>(1)? as usize,
            newest: r.get(2)?,
            newest_at: r.get(3)?,
            through: r.get(4)?,
            failed: failed.get(&id).copied(),
        };
        Ok((id, channel))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn due(db: &Connection, conversation: i64, newest: i64, now: i64) -> Result<DueSummary> {
    let (worksite, channel): (String, String) = db
        .prepare_cached("SELECT worksite, channel FROM conversations WHERE id = ?1")?
        .query_row([conversation], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let last = of(db, conversation)?;
    let after = last.as_ref().map(|last| last.through);
    let left: Vec<(i64, u32)> = db
        .prepare_cached(
            "SELECT id, length(text) FROM posts WHERE conversation_id = ?1 AND id > ?2 ORDER BY id",
        )?
        .query_map(params![conversation, after.unwrap_or(0)], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let lengths: Vec<usize> = left.iter().map(|(_, chars)| *chars as usize).collect();
    let read = to_read(&lengths);
    let until = left[..read].last().map_or(0, |(id, _)| *id);
    let posts = posts_before(db, conversation, until + 1, read)?;
    let as_of = match posts.last() {
        Some(last) if last.id < newest => last.at,
        _ => now,
    };
    Ok(DueSummary {
        conversation,
        worksite: stored::worksite_key(&worksite)?,
        channel,
        last: last.map(|last| last.says),
        posts,
        newest,
        after,
        as_of,
    })
}

fn is_in(tx: &Transaction<'_>, conversation: i64, through: i64) -> Result<Vec<i64>> {
    Ok(tx
        .prepare_cached("SELECT id FROM posts WHERE conversation_id = ?1 AND id <= ?2 ORDER BY id")?
        .query_map([conversation, through], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

impl Store {
    /// The summary of a channel for the person, open or archived.
    pub fn channel_summary(&self, caller: &Caller, id: i64) -> Result<ChannelSummaryResponse> {
        may_read(caller)?;
        self.read(|db| {
            let ConversationKind::Channel { .. } = find(db, caller, id)?.about else {
                return Err(Refusal::not_found("there is no such channel").into());
            };
            let summary = of(db, id)?;
            Ok(ChannelSummaryResponse { summary })
        })
    }

    /// The channel that has waited longest for its summary, or when the next one is due. `failed` has the channels
    /// whose last run failed.
    pub fn due_summary(&self, failed: &HashMap<i64, Failed>, now: i64) -> Result<Summing> {
        self.read(|db| {
            let next = channels(db, failed)?
                .into_iter()
                .filter_map(|(id, channel)| Some((due_from(&channel)?, id, channel.newest)))
                .min();
            Ok(match next {
                Some((from, id, newest)) if from <= now => {
                    Summing::Now(Box::new(due(db, id, newest, now)?))
                }
                Some((from, ..)) => Summing::From(from),
                None => Summing::Nothing,
            })
        })
    }

    /// Checks what a run wrote and puts it in the place of the summary that it was made from. What does not pass is
    /// refused, and the last one stays.
    pub fn keep_summary(&self, due: &DueSummary, says: Parts, now: i64) -> Result<()> {
        let id = due.conversation;
        self.write(|tx| {
            let through = due.posts.last().map_or(0, |post| post.id);
            let known = is_in(tx, id, through)?;
            let says = checked(says, |post| known.binary_search(&post).is_ok())
                .map_err(Refusal::invalid)?;
            let kept = tx
                .prepare_cached(
                    "INSERT INTO channel_summaries (conversation_id, through, as_of, context) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (conversation_id) DO UPDATE
                         SET through = excluded.through, as_of = excluded.as_of, context = excluded.context
                         WHERE through = ?5",
                )?
                .execute(params![id, through, due.as_of, says.context, due.after])?;
            if kept == 0 {
                return Ok(());
            }
            tx.prepare_cached("DELETE FROM channel_summary_points WHERE conversation_id = ?1")?
                .execute([id])?;
            let mut add = tx.prepare_cached(
                "INSERT INTO channel_summary_points (conversation_id, part, position, text, post_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for (part, points) in [
                ("waiting", &says.waiting),
                ("recap", &says.recap),
                ("decided", &says.decided),
            ] {
                for (position, point) in points.iter().enumerate() {
                    add.execute(params![id, part, position as i64, point.text, point.post])?;
                }
            }
            let body = ChangeBody::SummaryChanged {
                conversation_id: id,
            };
            changes::record(tx, now, &due.worksite, &body)
        })
    }
}
