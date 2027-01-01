//! The running summaries of channels.

use crate::conversations::{find, posts_before};
use crate::worksites::INACTIVE;
use crate::{Result, Store, stored, unreadable};
use hopper_domain::summaries::{to_fold, to_show};
use hopper_domain::{AgentId, Caller, WorksiteKey};
use hopper_protocol::Post;
use rusqlite::{Connection, OptionalExtension, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// The newest post that is in it.
    pub through: i64,
    /// The number of that post, which is what a foreman knows it by.
    pub through_number: i64,
    pub text: String,
}

/// A channel as a foreman reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub summary: Option<Summary>,
    /// The newest ones, oldest first.
    pub posts: Vec<Post>,
    /// How many posts there are that are neither here nor in the summary.
    pub missing: usize,
}

/// Posts of a channel that are to be folded into its summary now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueFold {
    pub conversation: i64,
    pub worksite: WorksiteKey,
    pub channel: String,
    pub summary: Option<Summary>,
    /// Oldest first, and never empty.
    pub posts: Vec<Post>,
}

impl DueFold {
    fn through(&self) -> i64 {
        self.posts.last().map_or(0, |post| post.id)
    }
}

fn of(db: &Connection, conversation: i64) -> Result<Option<Summary>> {
    let found = db
        .prepare_cached(
            "SELECT m.through, s.number, m.text FROM summaries m JOIN posts s ON s.id = m.through
             WHERE m.conversation_id = ?1",
        )?
        .query_row([conversation], |r| {
            Ok(Summary {
                through: r.get(0)?,
                through_number: r.get(1)?,
                text: r.get(2)?,
            })
        })
        .optional()?;
    Ok(found)
}

/// Each post that the summary does not have yet, oldest first: its id and how many characters it has.
fn not_in(
    db: &Connection,
    conversation: i64,
    summary: Option<&Summary>,
) -> Result<Vec<(i64, usize)>> {
    let through = summary.map_or(0, |summary| summary.through);
    let mut query = db.prepare_cached(
        "SELECT id, length(text) FROM posts WHERE conversation_id = ?1 AND id > ?2 ORDER BY id",
    )?;
    let rows = query.query_map(params![conversation, through], |r| {
        Ok((r.get(0)?, r.get::<_, i64>(1)?))
    })?;
    rows.map(|row| {
        let (id, chars) = row?;
        let chars = usize::try_from(chars).map_err(|_| unreadable("a post"))?;
        Ok((id, chars))
    })
    .collect()
}

impl Store {
    /// The summary of a channel and the posts after it.
    pub fn read_channel(&self, caller: &Caller, id: i64) -> Result<Reading> {
        self.read(|db| {
            find(db, caller, id)?;
            let summary = of(db, id)?;
            let left = not_in(db, id, summary.as_ref())?;
            let lengths: Vec<usize> = left.iter().map(|(_, chars)| *chars).collect();
            let shown = to_show(&lengths);
            Ok(Reading {
                summary,
                posts: posts_before(db, id, i64::MAX, shown)?,
                missing: left.len() - shown,
            })
        })
    }

    /// How many posts in a conversation wait for an agent to read them.
    pub fn unread_in(&self, agent: &AgentId, conversation: i64) -> Result<usize> {
        self.read(|db| {
            let unread: i64 = db
                .prepare_cached(
                    "SELECT COUNT(*) FROM deliveries d JOIN posts s ON s.id = d.post_id
                     WHERE d.agent_id = ?1 AND d.taken_at IS NULL AND s.conversation_id = ?2",
                )?
                .query_row(params![agent.as_str(), conversation], |r| r.get(0))?;
            usize::try_from(unread).map_err(|_| unreadable("a delivery"))
        })
    }

    /// The first open channel with posts to fold, without those in `skipped`.
    pub fn due_fold(&self, skipped: &[i64]) -> Result<Option<DueFold>> {
        self.read(|db| {
            let channels: Vec<(i64, String, String)> = db
                .prepare_cached(&format!(
                    "SELECT id, worksite, channel FROM conversations
                     WHERE channel IS NOT NULL AND archived_at IS NULL AND worksite NOT IN {INACTIVE}
                     ORDER BY id"
                ))?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (conversation, worksite, channel) in channels {
                if skipped.contains(&conversation) {
                    continue;
                }
                let summary = of(db, conversation)?;
                let left = not_in(db, conversation, summary.as_ref())?;
                let lengths: Vec<usize> = left.iter().map(|(_, chars)| *chars).collect();
                let fold = to_fold(&lengths);
                if let Some((newest, _)) = left[..fold].last() {
                    return Ok(Some(DueFold {
                        conversation,
                        worksite: stored::worksite_key(&worksite)?,
                        channel,
                        summary,
                        posts: posts_before(db, conversation, newest + 1, fold)?,
                    }));
                }
            }
            Ok(None)
        })
    }

    /// The summaries of a worksite's open channels, by the name of the channel, with the newest post first.
    pub fn summaries(&self, worksite: &WorksiteKey) -> Result<Vec<(String, Summary)>> {
        self.read(|db| {
            let found = db
                .prepare_cached(
                    "SELECT c.channel, m.through, t.number, m.text
                     FROM summaries m JOIN conversations c ON c.id = m.conversation_id JOIN posts t ON t.id = m.through
                     WHERE c.worksite = ?1 AND c.archived_at IS NULL
                     ORDER BY (SELECT MAX(s.id) FROM posts s WHERE s.conversation_id = c.id) DESC",
                )?
                .query_map([worksite.as_str()], |r| {
                    let summary = Summary {
                        through: r.get(1)?,
                        through_number: r.get(2)?,
                        text: r.get(3)?,
                    };
                    Ok((r.get(0)?, summary))
                })?
                .collect::<rusqlite::Result<_>>()?;
            Ok(found)
        })
    }

    /// Puts a new summary in the place of the one that it was made from. It is for foremen alone, who read it when
    /// they read the channel, so the feed says nothing of it.
    pub fn fold(&self, due: &DueFold, text: &str, now: i64) -> Result<()> {
        self.write(|tx| {
            tx.prepare_cached(
                "INSERT INTO summaries (conversation_id, through, text, written_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (conversation_id) DO UPDATE
                     SET through = excluded.through, text = excluded.text, written_at = excluded.written_at
                     WHERE through = ?5",
            )?
            .execute(params![
                due.conversation,
                due.through(),
                text,
                now,
                due.summary.as_ref().map(|summary| summary.through),
            ])?;
            Ok(())
        })
    }
}
