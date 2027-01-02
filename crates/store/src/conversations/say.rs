//! How a post is written: whom it reaches, and which updates it answers.

use super::read::{holder, update_kind};
use crate::{Result, changes, deliveries, fleet, news, people, stored, unreadable};
use hopper_domain::deliveries::{Origin, Said, recipients, way};
use hopper_domain::tickets::{TicketNumber, UpdateKind};
use hopper_domain::{Actor, AgentId, Refusal, WorksiteKey};
use hopper_protocol::ChangeBody;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

pub(crate) struct NewPost<'a> {
    pub text: &'a str,
    pub change: Option<UpdateKind>,
    pub key: Option<&'a str>,
    pub origin: Origin,
    pub audience: Audience<'a>,
}

/// Agents that a post may be for. `hopper-domain` decides which of them it is.
#[derive(Clone, Copy, Default)]
pub(crate) struct Audience<'a> {
    pub holder: Option<&'a AgentId>,
    pub addressed: Option<&'a AgentId>,
    pub mentioned: &'a [AgentId],
}

/// What a key was used for the first time.
pub(crate) struct UsedKey {
    pub post: i64,
    pub conversation: i64,
    pub worksite: WorksiteKey,
    pub ticket: Option<TicketNumber>,
    pub author: Actor,
    pub change: Option<UpdateKind>,
}

/// Writes a post, puts it before the agents it is for, and announces it.
pub(crate) fn say(
    tx: &Transaction<'_>,
    conversation: i64,
    author: &Actor,
    post: &NewPost<'_>,
    now: i64,
) -> Result<i64> {
    let post_id = insert_post(tx, conversation, author, post, now)?;
    let (worksite, ticket, in_channel): (String, Option<u32>, bool) = tx
        .prepare_cached(
            "SELECT c.worksite, t.number, c.channel IS NOT NULL FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id
             WHERE c.id = ?1",
        )?
        .query_row([conversation], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
    let over = if in_channel || ticket.is_some() {
        fleet::foreman_of(tx, &worksite)?
    } else {
        None
    };
    let said = Said {
        author,
        origin: post.origin,
        change: post.change,
        over: over.as_ref(),
        in_channel,
        holder: post.audience.holder,
        addressed: post.audience.addressed,
        mentioned: post.audience.mentioned,
    };
    for agent in recipients(said) {
        let way = way(said, &agent, fleet::is_foreman(tx, &agent)?);
        news::deliver(tx, post_id, &agent, way)?;
    }
    // What only tells of something that the agent did answers nobody.
    if let Actor::Agent(agent) = author
        && post.origin == Origin::Written
        && !post.text.is_empty()
    {
        answer_what_was_read(tx, conversation, agent, post_id, now)?;
    }
    let worksite = stored::worksite_key(&worksite)?;
    let body = ChangeBody::Posted {
        conversation_id: conversation,
        post_id,
        ticket: ticket.map(TicketNumber),
    };
    changes::record(tx, now, &worksite, &body)?;
    Ok(post_id)
}

/// Writes a post in a ticket about something that an agent made. That agent hears of it as long as it is open, whoever
/// holds the ticket now. After that the foreman alone does, and not another agent that took the ticket.
pub(crate) fn say_to_maker(
    tx: &Transaction<'_>,
    conversation: i64,
    maker: &AgentId,
    (author, origin, text): (&Actor, Origin, &str),
    now: i64,
) -> Result<i64> {
    let is_open: bool = tx
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM agents a JOIN floors d ON d.id = a.floor_id LEFT JOIN jobs b ON b.id = a.job_id
             WHERE a.id = ?1 AND d.ended_at IS NULL AND b.closed_at IS NULL)",
        )?
        .query_row([maker.as_str()], |r| r.get(0))?;
    let holder = if is_open {
        holder(tx, conversation)?
    } else {
        None
    };
    let new = NewPost {
        text,
        change: None,
        key: None,
        origin,
        audience: Audience {
            holder: holder.as_ref(),
            addressed: None,
            mentioned: if is_open {
                std::slice::from_ref(maker)
            } else {
                &[]
            },
        },
    };
    say(tx, conversation, author, &new, now)
}

/// What an agent writes in a conversation answers every post that it has read there, in whichever turn that was.
fn answer_what_was_read(
    tx: &Transaction<'_>,
    conversation: i64,
    agent: &AgentId,
    answer: i64,
    now: i64,
) -> Result<()> {
    let answered: Vec<i64> = tx
        .prepare_cached(
            "UPDATE deliveries SET answer = ?3
             WHERE agent_id = ?2 AND taken_at IS NOT NULL AND answer IS NULL
               AND post_id IN (SELECT id FROM posts WHERE conversation_id = ?1)
             RETURNING post_id",
        )?
        .query_map(params![conversation, agent.as_str(), answer], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    answered
        .into_iter()
        .try_for_each(|post| deliveries::announce(tx, post, now))
}

/// How the key of a post begins that only tells of something that an agent did. Nobody waits for an answer to it. No
/// caller's key has a colon.
pub(crate) const TOLD: &str = "told:";

fn insert_post(
    tx: &Transaction<'_>,
    conversation: i64,
    author: &Actor,
    post: &NewPost<'_>,
    now: i64,
) -> Result<i64> {
    let (kind, agent) = people::columns(author);
    let only_tells = matches!((author, post.origin), (Actor::Agent(_), Origin::Told(_)));
    let number: i64 = tx
        .prepare_cached(
            "UPDATE worksites SET last_post = last_post + 1
             WHERE key = (SELECT worksite FROM conversations WHERE id = ?1) RETURNING last_post",
        )?
        .query_row([conversation], |r| r.get(0))?;
    let told = only_tells.then(|| format!("{TOLD}{conversation}:{number}"));
    tx.prepare_cached(
        "INSERT INTO posts (conversation_id, author_kind, author_agent, at, text, change, key, number)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?
    .execute(params![
        conversation,
        kind,
        agent,
        now,
        post.text,
        post.change.map(UpdateKind::as_str),
        post.key.or(told.as_deref()),
        number
    ])?;
    Ok(tx.last_insert_rowid())
}

pub(crate) fn find_key(db: &Connection, key: &str) -> Result<Option<UsedKey>> {
    let found = db
        .prepare_cached(
            "SELECT s.id, c.id, c.worksite, t.number, s.change, s.author_kind, s.author_agent
             FROM posts s JOIN conversations c ON c.id = s.conversation_id LEFT JOIN tickets t ON t.id = c.ticket_id
             WHERE s.key = ?1",
        )?
        .query_row([key], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<u32>>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })
        .optional()?;
    found
        .map(
            |(post, conversation, worksite, ticket, change, kind, agent)| {
                Ok(UsedKey {
                    post,
                    conversation,
                    worksite: stored::worksite_key(&worksite)?,
                    ticket: ticket.map(TicketNumber),
                    author: match (kind.as_str(), agent) {
                        ("human", None) => Actor::Human,
                        ("program", None) => Actor::Program,
                        ("agent", Some(id)) => Actor::Agent(stored::agent_id(&id)?),
                        _ => return Err(unreadable("a person")),
                    },
                    change: change.as_deref().map(update_kind).transpose()?,
                })
            },
        )
        .transpose()
}

pub(crate) fn key_taken() -> Refusal {
    Refusal::conflict("that key was used for something else: make up a new one")
}
