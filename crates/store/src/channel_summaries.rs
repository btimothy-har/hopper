//! The summaries of channels for the person. Those that foremen read are in `summaries.rs`.

use crate::conversations::{find, posts_before};
use crate::worksites::INACTIVE;
use crate::{Result, Store, changes, stored};
use hopper_domain::channel_summaries::{Channel, Failed, due_from, may_read, summary, to_read};
use hopper_domain::{Caller, Refusal, WorksiteKey};
use hopper_protocol::{ChangeBody, ChannelSummary, ChannelSummaryResponse, ConversationKind, Post};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;

/// What one run is to write a summary from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueSummary {
    pub conversation: i64,
    pub worksite: WorksiteKey,
    pub channel: String,
    /// The newest posts, oldest first, and never empty.
    pub posts: Vec<Post>,
    /// The channel's newest post.
    pub newest: i64,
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
            "SELECT text, through, as_of,
                 (SELECT COUNT(*) FROM posts s WHERE s.conversation_id = m.conversation_id AND s.id > m.through)
             FROM channel_summaries m WHERE conversation_id = ?1",
        )?
        .query_row([conversation], |r| {
            Ok(ChannelSummary {
                text: r.get(0)?,
                through: r.get(1)?,
                as_of: r.get(2)?,
                posts_since: r.get(3)?,
            })
        })
        .optional()?;
    Ok(found)
}

/// Every open channel with posts.
fn channels(db: &Connection, failed: &HashMap<i64, Failed>) -> Result<Vec<(i64, Channel)>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT c.id, n.posts, n.newest, s.at, m.through
         FROM conversations c
         JOIN (SELECT conversation_id, COUNT(*) AS posts, MAX(id) AS newest FROM posts GROUP BY conversation_id) n
             ON n.conversation_id = c.id
         JOIN posts s ON s.id = n.newest
         LEFT JOIN channel_summaries m ON m.conversation_id = c.id
         WHERE c.channel IS NOT NULL AND c.archived_at IS NULL AND c.worksite NOT IN {INACTIVE}"
    ))?;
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
    let lengths: Vec<usize> = db
        .prepare_cached(
            "SELECT length(text) FROM posts WHERE conversation_id = ?1 AND id <= ?2 ORDER BY id DESC",
        )?
        .query_map([conversation, newest], |r| Ok(r.get::<_, u32>(0)? as usize))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(DueSummary {
        conversation,
        worksite: stored::worksite_key(&worksite)?,
        channel,
        posts: posts_before(db, conversation, newest + 1, to_read(&lengths))?,
        newest,
        as_of: now,
    })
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

    /// Checks what a run wrote and puts it in the place of an older summary. What does not pass is refused, and the
    /// last one stays.
    pub fn keep_summary(&self, due: &DueSummary, says: &str, now: i64) -> Result<()> {
        let text = summary(says).map_err(Refusal::invalid)?;
        let id = due.conversation;
        self.write(|tx| {
            let kept = tx
                .prepare_cached(
                    "INSERT INTO channel_summaries (conversation_id, text, through, as_of) VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (conversation_id) DO UPDATE
                         SET text = excluded.text, through = excluded.through, as_of = excluded.as_of
                         WHERE through < excluded.through",
                )?
                .execute(params![id, text, due.newest, due.as_of])?;
            if kept == 0 {
                return Ok(());
            }
            let body = ChangeBody::SummaryChanged {
                conversation_id: id,
            };
            changes::record(tx, now, &due.worksite, &body)
        })
    }
}
