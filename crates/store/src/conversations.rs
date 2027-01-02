//! Conversations and their posts. A ticket's changes are posts too, so one id sequence orders everything. Agents know a
//! post by its number, which counts by worksite.

mod read;
mod say;

pub(crate) use read::{by_id, find, holder, posts as posts_before, update_kind};
pub(crate) use say::{Audience, NewPost, TOLD, find_key, key_taken, say, say_to_maker};

use crate::worksites::INACTIVE;
use crate::{Result, Store, attachments, changes, deliveries, fleet, news, worksites};
use hopper_domain::attachments::{check_files, may_send};
use hopper_domain::conversations::{
    self as rules, Topic, channel_description, channel_name, check_may_archive, check_may_rename,
    check_takes_posts, may_change_channels, may_mark_read, may_take_part, page,
};
use hopper_domain::deliveries::{News, Origin, Way};
use hopper_domain::{AgentId, Caller, Refusal, WorksiteKey};
use hopper_protocol::{
    ChangeBody, Conversation, ConversationKind, EditChannel, ListedChannel, OpenChannel, Post,
    PostsResponse, WritePost,
};
use read::{post, posts, select, topic};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

pub(crate) fn open_channel(
    tx: &Transaction<'_>,
    worksite: &WorksiteKey,
    name: &str,
    description: &str,
    now: i64,
) -> Result<i64> {
    tx.execute(
        "INSERT INTO conversations (worksite, channel, description, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![worksite.as_str(), name, description, now],
    )?;
    Ok(tx.last_insert_rowid())
}

pub(crate) fn open_for_ticket(
    tx: &Transaction<'_>,
    worksite: &WorksiteKey,
    ticket: i64,
    now: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO conversations (worksite, ticket_id, created_at) VALUES (?1, ?2, ?3)",
        params![worksite.as_str(), ticket, now],
    )?;
    Ok(())
}

pub(crate) fn open_direct_line(
    tx: &Transaction<'_>,
    worksite: &WorksiteKey,
    agent: &AgentId,
    now: i64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO conversations (worksite, agent_id, created_at) VALUES (?1, ?2, ?3)",
        params![worksite.as_str(), agent.as_str(), now],
    )?;
    Ok(())
}

/// Puts before a foreman what the person wrote in its worksite's channels and tickets and no foreman there has read.
/// What the person did to a ticket is on the board.
pub(crate) fn catch_up(
    tx: &Transaction<'_>,
    worksite: &WorksiteKey,
    foreman: &AgentId,
    now: i64,
) -> Result<()> {
    let theirs = "FROM posts s JOIN conversations c ON c.id = s.conversation_id
         WHERE c.worksite = ?1 AND c.agent_id IS NULL AND c.archived_at IS NULL AND s.author_kind = 'human'
           AND s.change IS NULL";
    let of_the_worksite = "SELECT a.id FROM agents a JOIN floors d ON d.id = a.floor_id
         WHERE d.worksite = ?1 AND a.kind = 'foreman'";
    let left: Vec<i64> = tx
        .prepare_cached(&format!(
            "UPDATE deliveries SET agent_id = ?2
             WHERE taken_at IS NULL AND agent_id <> ?2 AND agent_id IN ({of_the_worksite})
               AND post_id IN (SELECT s.id {theirs})
             RETURNING post_id"
        ))?
        .query_map(params![worksite.as_str(), foreman.as_str()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let unheard: Vec<i64> = tx
        .prepare_cached(&format!(
            "SELECT s.id {theirs}
               AND NOT EXISTS (SELECT 1 FROM deliveries x WHERE x.post_id = s.id AND x.agent_id IN ({of_the_worksite}))
             ORDER BY s.id"
        ))?
        .query_map([worksite.as_str()], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for post in &unheard {
        news::deliver(tx, *post, foreman, Way::Counted(News::Person))?;
    }
    left.iter()
        .chain(&unheard)
        .try_for_each(|post| deliveries::announce(tx, *post, now))
}

/// Only a foreman names a channel, so this may name a tool of its own.
pub(crate) fn no_such_channel() -> Refusal {
    Refusal::not_found("there is no such channel in this worksite: list_channels shows them")
}

/// A name is one channel's in a worksite, and an archived channel keeps its own.
fn check_is_free(db: &Connection, worksite: &WorksiteKey, name: &str) -> Result<()> {
    let archived: Option<bool> = db
        .prepare_cached(
            "SELECT archived_at IS NOT NULL FROM conversations WHERE worksite = ?1 AND channel = ?2",
        )?
        .query_row(params![worksite.as_str(), name], |r| r.get(0))
        .optional()?;
    match archived {
        None => Ok(()),
        Some(false) => {
            Err(Refusal::conflict("another channel has that name: choose another one").into())
        }
        Some(true) => Err(Refusal::conflict(
            "an archived channel has that name: choose another one, or rename that one first",
        )
        .into()),
    }
}

pub(crate) fn direct_line(db: &Connection, agent: &AgentId) -> Result<i64> {
    Ok(db
        .prepare_cached("SELECT id FROM conversations WHERE agent_id = ?1")?
        .query_row([agent.as_str()], |r| r.get(0))?)
}

impl Store {
    /// Channels by name, then direct lines and tickets with the newest post first. A closed ticket, or the line to an
    /// agent whose work was closed, is listed only while it has something unread, and an archived channel only when
    /// `archived` asks for it.
    pub fn conversations(
        &self,
        caller: &Caller,
        worksite: Option<&WorksiteKey>,
        archived: bool,
    ) -> Result<Vec<Conversation>> {
        self.read(|db| {
            if let Some(worksite) = worksite {
                may_take_part(caller, worksite, Topic::Ticket)?;
                worksites::check_exists(db, worksite)?;
            }
            let mut found = select(
                db,
                &format!("WHERE (?1 IS NULL AND c.worksite NOT IN {INACTIVE} OR c.worksite = ?1)
                   AND (?2 OR c.archived_at IS NULL)
                   AND (t.state IS NULL OR t.state <> 'closed' OR unread > 0)
                   AND (c.agent_id IS NULL OR unread > 0 OR EXISTS (
                       SELECT 1 FROM agents a JOIN floors d ON d.id = a.floor_id LEFT JOIN jobs b ON b.id = a.job_id
                       WHERE a.id = c.agent_id AND d.ended_at IS NULL AND b.closed_at IS NULL))
                 ORDER BY c.channel IS NULL, c.channel, c.agent_id IS NULL, newest DESC, c.worksite, c.id"),
                params![worksite.map(WorksiteKey::as_str), archived],
            )?;
            found.retain(|c| may_take_part(caller, &c.worksite, topic(c)).is_ok());
            Ok(found)
        })
    }

    /// Opens a channel. Opening one that is open answers with it, and its description stays.
    pub fn open_channel(
        &self,
        caller: &Caller,
        wanted: &OpenChannel,
        now: i64,
    ) -> Result<Conversation> {
        may_change_channels(caller)?;
        let name = channel_name(&wanted.name)?;
        let description = channel_description(&wanted.description)?;
        self.write(|tx| {
            worksites::check_exists(tx, &wanted.worksite)?;
            let known = select(
                tx,
                "WHERE c.worksite = ?1 AND c.channel = ?2",
                params![wanted.worksite.as_str(), name],
            )?
            .pop();
            match known {
                Some(Conversation {
                    about:
                        ConversationKind::Channel {
                            archived_at: Some(_),
                            ..
                        },
                    ..
                }) => Err(Refusal::conflict(
                    "there is an archived channel with that name: bring it back instead",
                )
                .into()),
                Some(open) => Ok(open),
                None => {
                    let conversation_id =
                        open_channel(tx, &wanted.worksite, &name, &description, now)?;
                    let body = ChangeBody::ChannelChanged { conversation_id };
                    changes::record(tx, now, &wanted.worksite, &body)?;
                    find(tx, caller, conversation_id)
                }
            }
        })
    }

    /// A worksite's open channels, in the order of the alphabet.
    pub fn open_channels(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
    ) -> Result<Vec<ListedChannel>> {
        may_take_part(caller, worksite, Topic::Channel)?;
        self.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT channel, description FROM conversations
                     WHERE worksite = ?1 AND channel IS NOT NULL AND archived_at IS NULL ORDER BY channel",
                )?
                .query_map([worksite.as_str()], |r| {
                    Ok(ListedChannel {
                        name: r.get(0)?,
                        description: r.get(1)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?)
        })
    }

    /// The id of a worksite's channel.
    pub fn channel(&self, caller: &Caller, worksite: &WorksiteKey, name: &str) -> Result<i64> {
        may_take_part(caller, worksite, Topic::Channel)?;
        let name = channel_name(name)?;
        self.read(|db| {
            db.prepare_cached("SELECT id FROM conversations WHERE worksite = ?1 AND channel = ?2")?
                .query_row(params![worksite.as_str(), name], |r| r.get(0))
                .optional()?
                .ok_or_else(|| no_such_channel().into())
        })
    }

    /// Archives a channel or brings it back.
    pub fn archive_channel(
        &self,
        caller: &Caller,
        id: i64,
        archived: bool,
        now: i64,
    ) -> Result<Conversation> {
        let wanted = EditChannel {
            archived: Some(archived),
            name: None,
            description: None,
        };
        self.edit_channel(caller, id, &wanted, now)
    }

    /// Changes what is asked for of a channel, all of it or nothing. One that comes back brings with it what no
    /// foreman has read there.
    pub fn edit_channel(
        &self,
        caller: &Caller,
        id: i64,
        wanted: &EditChannel,
        now: i64,
    ) -> Result<Conversation> {
        may_change_channels(caller)?;
        let new_name = wanted.name.as_deref().map(channel_name).transpose()?;
        let description = wanted.description.as_deref().map(channel_description);
        let description = description.transpose()?;
        self.write(|tx| {
            let found = find(tx, caller, id)?;
            let ConversationKind::Channel {
                name,
                description: old,
                archived_at,
            } = &found.about
            else {
                return Err(Refusal::not_found("there is no such channel").into());
            };
            let name_to = new_name.as_ref().filter(|to| *to != name);
            let description_to = description.as_ref().filter(|to| *to != old);
            let archived_to = wanted.archived.filter(|to| *to != archived_at.is_some());
            if name_to.is_none() && description_to.is_none() && archived_to.is_none() {
                return Ok(found);
            }
            if let Some(to) = name_to {
                check_may_rename(name, to)?;
                check_is_free(tx, &found.worksite, to)?;
            }
            if archived_to == Some(true) {
                check_may_archive(name)?;
            }
            tx.execute(
                "UPDATE conversations SET channel = COALESCE(?2, channel), description = COALESCE(?3, description)
                 WHERE id = ?1",
                params![id, name_to, description_to],
            )?;
            if let Some(archived) = archived_to {
                tx.execute(
                    "UPDATE conversations SET archived_at = ?2 WHERE id = ?1",
                    params![id, archived.then_some(now)],
                )?;
                if !archived && let Some(foreman) = fleet::foreman_of(tx, found.worksite.as_str())? {
                    catch_up(tx, &found.worksite, &foreman, now)?;
                }
            }
            let body = ChangeBody::ChannelChanged {
                conversation_id: id,
            };
            changes::record(tx, now, &found.worksite, &body)?;
            find(tx, caller, id)
        })
    }

    /// The page before the post with this number, or the newest one, for a caller that knows posts by their numbers.
    pub fn posts_before_number(
        &self,
        caller: &Caller,
        id: i64,
        number: Option<i64>,
        limit: Option<usize>,
    ) -> Result<PostsResponse> {
        let before = match number {
            None => None,
            // Within a conversation both go up together. Without a post from there on, it is the newest page.
            Some(number) => self.read(|db| {
                find(db, caller, id)?;
                let found: Option<i64> = db
                    .prepare_cached(
                        "SELECT MIN(id) FROM posts WHERE conversation_id = ?1 AND number >= ?2",
                    )?
                    .query_row([id, number], |r| r.get(0))?;
                Ok(found)
            })?,
        };
        self.posts(caller, id, before, limit)
    }

    /// The newest page of posts, or the page before the post with the id `before`.
    pub fn posts(
        &self,
        caller: &Caller,
        id: i64,
        before: Option<i64>,
        limit: Option<usize>,
    ) -> Result<PostsResponse> {
        let limit = page(limit)?;
        self.read(|db| {
            let conversation = find(db, caller, id)?;
            let mut posts = posts(db, id, before.unwrap_or(i64::MAX), limit + 1)?;
            let older = posts.len() > limit;
            if older {
                posts.remove(0);
            }
            Ok(PostsResponse {
                conversation,
                posts,
                older,
            })
        })
    }

    /// One post of a worksite by its number, whichever conversation it is in.
    pub fn post(&self, caller: &Caller, worksite: &WorksiteKey, number: i64) -> Result<Post> {
        self.read(|db| {
            let (conversation, id) = db
                .prepare_cached(
                    "SELECT s.conversation_id, s.id FROM conversations c JOIN posts s ON s.conversation_id = c.id
                     WHERE c.worksite = ?1 AND s.number = ?2",
                )?
                .query_row(params![worksite.as_str(), number], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?
                .ok_or_else(|| Refusal::not_found("there is no post with that number"))?;
            find(db, caller, conversation)?;
            post(db, conversation, id)
        })
    }

    /// Writes a post, or answers with the one this caller wrote here with the same key.
    pub fn write_post(
        &self,
        caller: &Caller,
        id: i64,
        wanted: &WritePost,
        now: i64,
    ) -> Result<Post> {
        let files = &wanted.attachments;
        if !files.is_empty() {
            may_send(caller)?;
        }
        check_files(files)?;
        let text = rules::post(&wanted.text, !files.is_empty())?;
        let key = wanted.key.as_deref().map(rules::key).transpose()?;
        let author = caller.as_actor();
        self.write(|tx| {
            let conversation = find(tx, caller, id)?;
            // An agent that is still being stopped may say its last words.
            if *caller == Caller::Human {
                worksites::check_active(tx, conversation.worksite.as_str())?;
            }
            if let Some(key) = &key
                && let Some(used) = find_key(tx, key)?
            {
                let same = used.conversation == id && used.author == author;
                if !same || used.change.is_some() {
                    return Err(key_taken().into());
                }
                return post(tx, id, used.post);
            }
            if let ConversationKind::Channel { archived_at, .. } = &conversation.about {
                check_takes_posts(archived_at.is_some())?;
            }
            let about = topic(&conversation);
            let addressed = match about {
                Topic::Direct(agent) => Some(agent),
                Topic::Channel | Topic::Ticket => None,
            };
            for agent in wanted.mentions.iter().chain(addressed) {
                may_take_part(&fleet::caller(tx, agent)?, &conversation.worksite, about)?;
            }
            let holder = holder(tx, id)?;
            let new = NewPost {
                text: &text,
                change: None,
                key: key.as_deref(),
                origin: Origin::Written,
                audience: Audience {
                    holder: holder.as_ref(),
                    addressed,
                    mentioned: &wanted.mentions,
                },
            };
            let post_id = say(tx, id, &author, &new, now)?;
            attachments::give(tx, post_id, files, now)?;
            post(tx, id, post_id)
        })
    }

    /// Notes how far the person has read. It never goes backwards, nor past the newest post.
    pub fn mark_read(&self, caller: &Caller, id: i64, through: i64, now: i64) -> Result<()> {
        may_mark_read(caller)?;
        self.write(|tx| {
            let conversation = find(tx, caller, id)?;
            let moved = tx.execute(
                "UPDATE conversations SET read_through = n.id
                 FROM (SELECT MAX(id) AS id FROM posts WHERE conversation_id = ?1 AND id <= ?2) n
                 WHERE conversations.id = ?1 AND n.id > read_through",
                params![id, through],
            )?;
            if moved > 0 {
                let body = ChangeBody::Read {
                    conversation_id: id,
                };
                changes::record(tx, now, &conversation.worksite, &body)?;
            }
            Ok(())
        })
    }
}
