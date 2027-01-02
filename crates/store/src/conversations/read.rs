//! Conversations and posts as they are read back.

use crate::people::{Named, People};
use crate::{Result, attachments, outbox, stored, unreadable, walkthroughs};
use hopper_domain::conversations::{Topic, may_take_part};
use hopper_domain::tickets::{TicketNumber, UpdateKind};
use hopper_domain::{AgentId, Caller, Refusal};
use hopper_protocol::{Conversation, ConversationKind, Person, Post, Progress, Receipt};
use rusqlite::{Connection, Params, Row, params};
use std::collections::HashMap;

/// `unread` counts what others wrote after the person's read point, and not a change of state, which the Board's
/// column already shows. So a ticket's dot lights for what agents said in it. A channel has no change of state, so its
/// count is every post that others wrote.
const CONVERSATION: &str = "
SELECT c.id, c.worksite, c.channel, c.archived_at, c.read_through, t.number, t.title, t.state,
    (SELECT COUNT(*) FROM posts s
        WHERE s.conversation_id = c.id AND s.id > c.read_through
        AND s.author_kind <> 'human' AND s.change IS NULL) AS unread,
    (SELECT MAX(s.id) FROM posts s WHERE s.conversation_id = c.id) AS newest,
    CASE WHEN c.agent_id IS NOT NULL THEN 'agent' END, c.agent_id,
    (SELECT COUNT(*) FROM posts s WHERE s.conversation_id = c.id AND s.author_kind = 'human' AND s.change IS NULL
        AND NOT EXISTS (SELECT 1 FROM deliveries d WHERE d.post_id = s.id AND d.answer IS NOT NULL)
        AND c.agent_id IS NULL),
    (SELECT p.number FROM tickets p WHERE p.id = t.parent) AS parent, c.description
FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id";

fn conversation(db: &Connection, r: &Row<'_>) -> Result<Conversation> {
    let worksite = stored::worksite_key(&r.get::<_, String>(1)?)?;
    let about = match (
        r.get::<_, Option<String>>(2)?,
        r.get::<_, Option<u32>>(5)?,
        r.get::<_, Option<String>>(7)?,
        Named::from_row(r, 10)?,
    ) {
        (Some(name), None, None, None) => ConversationKind::Channel {
            name,
            description: r.get(14)?,
            archived_at: r.get(3)?,
        },
        (None, None, None, Some(agent)) => ConversationKind::Direct {
            agent: People::load(db, [Some(&agent)])?.get(&agent)?,
        },
        (None, Some(number), Some(state), None) => ConversationKind::Ticket {
            number: TicketNumber(number),
            title: r.get(6)?,
            state: stored::ticket_state(&state)?,
            parent: r.get::<_, Option<u32>>(13)?.map(TicketNumber),
        },
        _ => return Err(unreadable("a conversation")),
    };
    Ok(Conversation {
        id: r.get(0)?,
        worksite,
        about,
        read_through: r.get(4)?,
        unread: r.get(8)?,
        unanswered: r.get(12)?,
    })
}

pub(super) fn select(
    db: &Connection,
    which: &str,
    params: impl Params,
) -> Result<Vec<Conversation>> {
    let mut query = db.prepare_cached(&format!("{CONVERSATION} {which}"))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(conversation(db, row)?);
    }
    Ok(found)
}

pub(crate) fn by_id(db: &Connection, id: i64) -> Result<Conversation> {
    select(db, "WHERE c.id = ?1", [id])?
        .pop()
        .ok_or_else(|| Refusal::not_found("there is no such conversation").into())
}

/// The conversation, if the caller takes part in it.
pub(crate) fn find(db: &Connection, caller: &Caller, id: i64) -> Result<Conversation> {
    let found = by_id(db, id)?;
    may_take_part(caller, &found.worksite, topic(&found))?;
    Ok(found)
}

pub(super) fn topic(conversation: &Conversation) -> Topic<'_> {
    match &conversation.about {
        ConversationKind::Channel { .. } => Topic::Channel,
        ConversationKind::Ticket { .. } => Topic::Ticket,
        ConversationKind::Direct { agent } => match agent {
            Person::Foreman { agent_id, .. } | Person::Operator { agent_id, .. } => {
                Topic::Direct(agent_id)
            }
            // Only an agent has a direct line, so this one is nobody's.
            Person::Human | Person::Program => Topic::Channel,
        },
    }
}

pub(crate) fn update_kind(raw: &str) -> Result<UpdateKind> {
    UpdateKind::parse(raw).ok_or_else(|| unreadable("a ticket change"))
}

/// Up to `limit` posts before `before`, oldest first.
pub(crate) fn posts(
    db: &Connection,
    conversation: i64,
    before: i64,
    limit: usize,
) -> Result<Vec<Post>> {
    let mut query = db.prepare_cached(
        "SELECT s.id, s.at, s.text, s.change, s.author_kind, s.author_agent, s.number
         FROM posts s
         WHERE s.conversation_id = ?1 AND s.id < ?2 ORDER BY s.id DESC LIMIT ?3",
    )?;
    let rows = query.query_map(params![conversation, before, limit as i64], |r| {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get::<_, Option<String>>(3)?,
            Named::from_row(r, 4)?,
            r.get(6)?,
        ))
    })?;
    let mut rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    rows.reverse();
    let people = People::load(db, rows.iter().map(|row| row.4.as_ref()))?;
    let ids: Vec<i64> = rows.iter().map(|row| row.0).collect();
    let mut receipts = receipts(db, &ids)?;
    let mut files = attachments::of_posts(db, &ids)?;
    let mut comments = walkthroughs::numbers_of_posts(db, &ids)?;
    let mut text_comments = outbox::numbers_of_posts(db, &ids)?;
    rows.into_iter()
        .map(|(id, at, text, change, author, number)| {
            Ok(Post {
                id,
                number,
                author: people
                    .maybe(author.as_ref())?
                    .ok_or_else(|| unreadable("a post"))?,
                at,
                text,
                change: change.as_deref().map(update_kind).transpose()?,
                receipts: receipts.remove(&id).unwrap_or_default(),
                attachments: files.remove(&id).unwrap_or_default(),
                comments: comments.remove(&id),
                text_comments: text_comments.remove(&id),
            })
        })
        .collect()
}

fn receipts(db: &Connection, posts: &[i64]) -> Result<HashMap<i64, Vec<Receipt>>> {
    let posts = serde_json::to_string(posts).map_err(|_| unreadable("a post"))?;
    let mut query = db.prepare_cached(
        "SELECT d.post_id, d.taken_at, a.number, 'agent', d.agent_id
         FROM deliveries d LEFT JOIN posts a ON a.id = d.answer
         WHERE d.post_id IN (SELECT value FROM json_each(?1)) ORDER BY d.post_id, d.agent_id",
    )?;
    let rows = query
        .query_map([posts], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, Named::from_row(r, 3)?))
        })?
        .collect::<rusqlite::Result<Vec<(i64, Option<i64>, Option<i64>, Option<Named>)>>>()?;
    let people = People::load(db, rows.iter().map(|row| row.3.as_ref()))?;
    let mut found: HashMap<i64, Vec<Receipt>> = HashMap::new();
    for (post, taken, answer, agent) in rows {
        let progress = match (taken, answer) {
            (None, _) => Progress::Posted,
            (Some(at), None) => Progress::Taken { at },
            (Some(at), Some(by)) => Progress::Answered { at, by },
        };
        let agent = people
            .maybe(agent.as_ref())?
            .ok_or_else(|| unreadable("a receipt"))?;
        found
            .entry(post)
            .or_default()
            .push(Receipt { agent, progress });
    }
    Ok(found)
}

/// The agent that holds the ticket this conversation belongs to. A finished ticket nobody holds, but who finished it
/// still hears of what is said there, as long as its job is open.
pub(crate) fn holder(db: &Connection, conversation: i64) -> Result<Option<AgentId>> {
    let agent: Option<String> = db
        .prepare_cached(
            "SELECT CASE WHEN t.state = 'done' THEN (
                 SELECT CASE WHEN b.closed_at IS NULL THEN a.id END
                 FROM posts s LEFT JOIN agents a ON a.id = s.author_agent LEFT JOIN jobs b ON b.id = a.job_id
                 WHERE s.conversation_id = c.id AND s.change = 'done' ORDER BY s.id DESC LIMIT 1)
             ELSE t.holder_agent END
             FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id WHERE c.id = ?1",
        )?
        .query_row([conversation], |r| r.get(0))?;
    agent.map(|raw| stored::agent_id(&raw)).transpose()
}

pub(super) fn post(db: &Connection, conversation: i64, id: i64) -> Result<Post> {
    posts(db, conversation, id + 1, 1)?
        .pop()
        .filter(|post| post.id == id)
        .ok_or_else(|| unreadable("a post"))
}
