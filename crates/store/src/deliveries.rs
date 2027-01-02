//! Posts on their way to an agent: handed out, taken and answered. A session's adapter sends each report until it is
//! answered, so every write here can come twice and happens once.

use crate::conversations;
use crate::outbox::{self, BroughtText};
use crate::people::{Named, People};
use crate::sessions::agent_of;
use crate::walkthroughs::{self, Brought};
use crate::{Result, Store, asked, attachments, changes, news, stored, unreadable, worksites};
use hopper_domain::asked::Door;
use hopper_domain::deliveries::{
    Ending, News, READ_AT_ONCE, SILENCES_AMONG_OPERATORS, left_unanswered,
};
use hopper_domain::tickets::{TicketNumber, UpdateKind};
use hopper_domain::{AgentId, SessionId, WorksiteKey};
use hopper_protocol::{Attachment, ChangeBody, ConversationKind, Person};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::BTreeMap;

/// A post on its way to an agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handed {
    /// Names this delivery. The same post keeps it until it is taken.
    pub mark: String,
    pub author: Person,
    pub about: ConversationKind,
    pub worksite: WorksiteKey,
    /// What the post did to its ticket, if anything. Then its text may be empty.
    pub change: Option<UpdateKind>,
    pub text: String,
    pub attachments: Vec<Attachment>,
    /// The comments on a walkthrough that it brought. The text only says their numbers.
    pub comments: Option<Brought>,
    /// The same for the person's comments on a text in the outbox.
    pub text_comments: Option<BroughtText>,
    /// Whether a running operator got it as well that is to answer it: the one that holds the ticket, or with comments
    /// the one that made what they are about.
    pub operator_answers: bool,
}

/// What a session gets next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    Post(Box<Handed>),
    /// What the posts are about that wait to be read. The line that says so goes out under `mark`.
    Waiting {
        mark: String,
        about: Vec<News>,
    },
    /// Nothing before this time, unless something comes.
    At(i64),
    Nothing,
}

/// The end of a turn, as the session reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended<'a> {
    /// The marks of the posts that the agent read in it.
    pub posts: &'a [&'a str],
    pub how: Ending,
}

impl Store {
    /// The oldest whole post for this session's agent that was neither taken nor is held, or else how many posts wait
    /// to be read, when that is due. `mark` is used when what goes out has none yet.
    pub fn next_post(
        &self,
        session: &SessionId,
        holding: &[String],
        mark: &str,
        now: i64,
    ) -> Result<Next> {
        let holding = serde_json::to_string(holding).map_err(|_| unreadable("a mark"))?;
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            // It would start a turn that is about to be cut off. The post waits for the next session.
            if asked::check(tx, &agent, Door::Post).is_err()
                || worksites::is_inactive(tx, &worksites::of_agent(tx, &agent)?)?
            {
                return Ok(Next::Nothing);
            }
            let found: Option<(i64, Option<String>)> = tx
                .prepare_cached(
                    "SELECT post_id, mark FROM deliveries
                     WHERE agent_id = ?1 AND taken_at IS NULL AND news IS NULL
                       AND (mark IS NULL OR mark NOT IN (SELECT value FROM json_each(?2)))
                     ORDER BY post_id LIMIT 1",
                )?
                .query_row(params![agent.as_str(), holding], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?;
            let Some((post, known)) = found else {
                return Ok(
                    match news::due(tx, (session, &agent), &holding, mark, now)? {
                        news::Due::Line { mark, waiting } => Next::Waiting {
                            mark,
                            about: waiting,
                        },
                        news::Due::At(at) => Next::At(at),
                        news::Due::Nothing => Next::Nothing,
                    },
                );
            };
            if known.is_none() {
                tx.prepare_cached(
                    "UPDATE deliveries SET mark = ?3 WHERE post_id = ?1 AND agent_id = ?2",
                )?
                .execute(params![post, agent.as_str(), mark])?;
            }
            handed(tx, post, known.unwrap_or_else(|| mark.to_owned()))
                .map(|post| Next::Post(Box::new(post)))
        })
    }

    /// Takes the oldest posts for this session's agent that were not handed out, the person's first, and says how many
    /// are left. For an agent that reads its posts with a tool. The same `call` again answers with the same posts.
    pub fn take_new(
        &self,
        session: &SessionId,
        call: &str,
        now: i64,
    ) -> Result<(Vec<Handed>, usize)> {
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            let find = |tx: &Transaction<'_>| -> Result<Vec<i64>> {
                Ok(tx
                    .prepare_cached(
                        "SELECT post_id FROM deliveries
                         WHERE agent_id = ?1 AND taken_by = ?2 AND taken_call = ?3
                         ORDER BY news IS 'person' DESC, post_id",
                    )?
                    .query_map(params![agent.as_str(), session.as_str(), call], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?)
            };
            let mut found = find(tx)?;
            if found.is_empty() {
                tx.prepare_cached(
                    "UPDATE deliveries SET taken_at = ?4, taken_by = ?2, taken_call = ?3,
                         taken_after = (SELECT MAX(id) FROM posts)
                     WHERE agent_id = ?1 AND post_id IN (
                         SELECT post_id FROM deliveries
                         WHERE agent_id = ?1 AND taken_at IS NULL AND mark IS NULL
                         ORDER BY news IS 'person' DESC, post_id LIMIT ?5)",
                )?
                .execute(params![
                    agent.as_str(),
                    session.as_str(),
                    call,
                    now,
                    READ_AT_ONCE
                ])?;
                found = find(tx)?;
                for post in &found {
                    has_taken(tx, *post, now)?;
                }
            }
            let left = tx
                .prepare_cached(
                    "SELECT COUNT(*) FROM deliveries WHERE agent_id = ?1 AND taken_at IS NULL AND mark IS NULL",
                )?
                .query_row([agent.as_str()], |r| r.get(0))?;
            let posts = found
                .into_iter()
                .map(|post| handed(tx, post, String::new()))
                .collect::<Result<_>>()?;
            Ok((posts, left))
        })
    }

    /// Notes that an agent read these posts where they stand, so that they wait for it no longer. Answers with those
    /// that did.
    pub fn read_in_place(&self, session: &SessionId, posts: &[i64], now: i64) -> Result<Vec<i64>> {
        let posts = serde_json::to_string(posts).map_err(|_| unreadable("a post"))?;
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            let found: Vec<i64> = tx
                .prepare_cached(
                    "UPDATE deliveries SET taken_at = ?4, taken_by = ?2,
                         taken_after = (SELECT MAX(id) FROM posts)
                     WHERE agent_id = ?1 AND post_id IN (SELECT value FROM json_each(?3))
                         AND taken_at IS NULL AND mark IS NULL
                     RETURNING post_id",
                )?
                .query_map(params![agent.as_str(), session.as_str(), posts, now], |r| {
                    r.get(0)
                })?
                .collect::<rusqlite::Result<_>>()?;
            for post in &found {
                has_taken(tx, *post, now)?;
            }
            Ok(found)
        })
    }

    /// Whether a running operator that is to answer the post got it. See `Handed::operator_answers`.
    pub fn operator_answers(&self, post: i64) -> Result<bool> {
        self.read(|db| operator_answers(db, post))
    }

    /// Notes that a post entered a turn. A mark nobody knows is passed over: the store may have been put back to before
    /// it was minted, and the session would otherwise report it for ever.
    pub fn take(&self, session: &SessionId, mark: &str, now: i64) -> Result<()> {
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            let taken: Option<i64> = tx
                .prepare_cached(
                    "UPDATE deliveries SET taken_at = ?4, taken_by = ?3,
                         taken_after = (SELECT MAX(id) FROM posts)
                     WHERE mark = ?1 AND agent_id = ?2 AND taken_at IS NULL RETURNING post_id",
                )?
                .query_row(params![mark, agent.as_str(), session.as_str(), now], |r| {
                    r.get(0)
                })
                .optional()?;
            match taken {
                Some(post) => has_taken(tx, post, now),
                None => news::seen(tx, session, mark, now),
            }
        })
    }

    /// Takes the end of a turn. An agent that finished without a word in a ticket where it was written to is told so, once
    /// for each time. What it says in its own chat is posted nowhere.
    pub fn end_turn(&self, session: &SessionId, ended: &Ended<'_>, now: i64) -> Result<()> {
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            if ended.how != Ending::Finished {
                return Ok(());
            }
            // By the ticket, so that several posts in one bring one message.
            let mut left = BTreeMap::new();
            for mark in ended.posts {
                if let Some((post, ticket)) = left_in_ticket(tx, &agent, mark)? {
                    let brought = walkthroughs::of_post(tx, post)?.is_some();
                    let (last, has_comments) = left.entry(ticket).or_insert((post, false));
                    *last = post;
                    *has_comments |= brought;
                }
            }
            for (ticket, (post, has_comments)) in left {
                // A report can come twice.
                let key = told_of_silence(post, &agent);
                if conversations::find_key(tx, &key)?.is_none() {
                    let text = left_unanswered(TicketNumber(ticket), has_comments);
                    news::tell_once(tx, &agent, News::Message, &text, &key, now)?;
                }
            }
            Ok(())
        })
    }
}

/// The key of the message to an agent that it left a post without a word. No caller's key has a colon.
fn told_of_silence(post: i64, agent: &AgentId) -> String {
    format!("unanswered:{post}:{}", agent.as_str())
}

/// The post with its ticket, when the agent read it and wrote nothing there since, the ticket is open, and somebody may
/// wait for an answer. Comments on a text are answered by what the agent does with the text, unless it had taken it back
/// before they came.
fn left_in_ticket(tx: &Transaction<'_>, agent: &AgentId, mark: &str) -> Result<Option<(i64, u32)>> {
    // Without `taken`, which comes first, there is nothing to answer.
    let found: Option<(i64, u32, Option<Named>)> = tx
        .prepare_cached(
            "SELECT s.id, t.number, s.author_kind, s.author_agent
             FROM deliveries d JOIN posts s ON s.id = d.post_id
             JOIN conversations c ON c.id = s.conversation_id JOIN tickets t ON t.id = c.ticket_id
             WHERE d.mark = ?1 AND d.agent_id = ?2 AND d.taken_at IS NOT NULL AND d.answer IS NULL
               AND t.state <> 'closed'
               AND NOT EXISTS (SELECT 1 FROM outbox_comments m JOIN outbox_texts x ON x.id = m.text_id
                               WHERE m.post_id = s.id AND x.standing ->> '$.stage.state' <> 'returned'
                                 AND NOT (x.standing ->> '$.stage.state' = 'taken_back'
                                          AND x.standing ->> '$.stage.at' <= s.at))",
        )?
        .query_row(params![mark, agent.as_str()], |r| {
            Ok((r.get(0)?, r.get(1)?, Named::from_row(r, 2)?))
        })
        .optional()?;
    let Some((post, ticket, Some(author))) = found else {
        return Ok(None);
    };
    let may_wait = match People::load(tx, [Some(&author)])?.get(&author)? {
        Person::Human | Person::Foreman { .. } => true,
        Person::Operator { .. } => silences(tx, agent, post)? < SILENCES_AMONG_OPERATORS,
        Person::Program => false,
    };
    Ok(may_wait.then_some((post, ticket)))
}

/// How often the agent was told of its silence in the post's conversation since the person or a foreman last wrote there.
fn silences(tx: &Transaction<'_>, agent: &AgentId, post: i64) -> Result<u32> {
    let mut left = tx.prepare_cached(
        "SELECT s.id FROM deliveries d JOIN posts s ON s.id = d.post_id
         WHERE d.agent_id = ?1 AND s.conversation_id = (SELECT conversation_id FROM posts WHERE id = ?2)
           AND s.id > (SELECT coalesce(max(p.id), 0) FROM posts p LEFT JOIN agents a ON a.id = p.author_agent
                       WHERE p.conversation_id = s.conversation_id
                         AND (p.author_kind = 'human' OR a.kind = 'foreman'))",
    )?;
    let mut told = 0;
    for post in left.query_map(params![agent.as_str(), post], |r| r.get(0))? {
        if conversations::find_key(tx, &told_of_silence(post?, agent))?.is_some() {
            told += 1;
        }
    }
    Ok(told)
}

fn handed(db: &Connection, post: i64, mark: String) -> Result<Handed> {
    type Raw = (i64, String, Option<String>, Option<Named>);
    let (conversation, text, change, author): Raw = db
        .prepare_cached(
            "SELECT conversation_id, text, change, author_kind, author_agent FROM posts WHERE id = ?1",
        )?
        .query_row([post], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, Named::from_row(r, 3)?))
        })?;
    let author = People::load(db, [author.as_ref()])?
        .maybe(author.as_ref())?
        .ok_or_else(|| unreadable("a post"))?;
    let conversation = conversations::by_id(db, conversation)?;
    Ok(Handed {
        mark,
        author,
        about: conversation.about,
        worksite: conversation.worksite,
        change: change
            .as_deref()
            .map(conversations::update_kind)
            .transpose()?,
        text,
        attachments: attachments::of_posts(db, &[post])?
            .remove(&post)
            .unwrap_or_default(),
        comments: walkthroughs::of_post(db, post)?,
        text_comments: outbox::of_post(db, post)?,
        operator_answers: operator_answers(db, post)?,
    })
}

/// Whether a running operator got a post that holds its ticket, or that made what its comments are about. One that
/// finished the ticket gets other posts too, and may be gone for good.
fn operator_answers(db: &Connection, post: i64) -> Result<bool> {
    Ok(db
        .prepare_cached(
            "SELECT EXISTS (
                 SELECT 1 FROM posts p JOIN conversations c ON c.id = p.conversation_id
                 JOIN tickets t ON t.id = c.ticket_id
                 LEFT JOIN walkthrough_comments m ON m.post_id = p.id
                 LEFT JOIN walkthroughs w ON w.id = m.walkthrough_id
                 LEFT JOIN outbox_comments n ON n.post_id = p.id
                 LEFT JOIN outbox_texts x ON x.id = n.text_id
                 JOIN agents a ON a.id = COALESCE(w.author_agent, x.author_agent, t.holder_agent)
                     AND a.kind = 'operator'
                 JOIN deliveries d ON d.post_id = p.id AND d.agent_id = a.id
                 JOIN sessions s ON s.agent_id = a.id AND s.ended_at IS NULL
                 WHERE p.id = ?1)",
        )?
        .query_row([post], |r| r.get(0))?)
}

/// An agent has the post now, and was told of its files.
fn has_taken(tx: &Transaction<'_>, post: i64, now: i64) -> Result<()> {
    attachments::used(tx, post, now)?;
    announce(tx, post, now)
}

/// Tells the feed that a post's receipts or files changed.
pub(crate) fn announce(tx: &Transaction<'_>, post_id: i64, now: i64) -> Result<()> {
    let (conversation_id, worksite): (i64, String) = tx
        .prepare_cached(
            "SELECT c.id, c.worksite FROM posts s JOIN conversations c ON c.id = s.conversation_id WHERE s.id = ?1",
        )?
        .query_row([post_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let worksite = stored::worksite_key(&worksite)?;
    let body = ChangeBody::Receipt {
        conversation_id,
        post_id,
    };
    changes::record(tx, now, &worksite, &body)
}
