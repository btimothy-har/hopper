//! Comments on a walkthrough. The person's wait here until they are sent, and no agent sees them before that. A post in
//! the ticket brings them, and names them by their numbers, so that each text is in one place.

use super::{Found, changes_of, find, json, stops_of};
use crate::conversations::{self, Audience, NewPost, key_taken};
use crate::people::{self, Named, People};
use crate::{Result, Store, stored, unreadable, worksites};
use hopper_domain::conversations::key;
use hopper_domain::deliveries::Origin;
use hopper_domain::walkthroughs::{
    Place, Stop, WalkthroughNumber, check_answer, check_not_sent, check_place, check_unsent,
    comment, label, may_keep, sent_words,
};
use hopper_domain::{AgentId, Caller, Refusal, WorksiteKey};
use hopper_protocol::{Comment, CommentsResponse, KeepComment, SentComments};
use rusqlite::{Connection, OptionalExtension, Params, Transaction, params};
use std::collections::HashMap;

/// The comments that a post brought, as an agent is handed them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brought {
    pub walkthrough: WalkthroughNumber,
    pub title: String,
    pub comments: Vec<Comment>,
}

fn select(
    db: &Connection,
    stops: &[Stop],
    which: &str,
    params: impl Params,
) -> Result<Vec<Comment>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT c.number, c.author_kind, c.author_agent, c.about, o.number, c.text, c.at, s.at
         FROM walkthrough_comments c LEFT JOIN walkthrough_comments o ON o.id = c.answers
         LEFT JOIN posts s ON s.id = c.post_id {which} ORDER BY c.number"
    ))?;
    let mut rows = query.query(params)?;
    let mut raw = Vec::new();
    while let Some(r) = rows.next()? {
        let place = match (r.get::<_, Option<String>>(3)?, r.get(4)?) {
            (Some(place), None) => {
                serde_json::from_str(&place).map_err(|_| unreadable("a place"))?
            }
            (None, Some(number)) => Place::Comment { number },
            _ => return Err(unreadable("a place")),
        };
        let author = Named::from_row(r, 1)?.ok_or_else(|| unreadable("a comment"))?;
        raw.push((r.get(0)?, author, place, r.get(5)?, r.get(6)?, r.get(7)?));
    }
    let people = People::load(db, raw.iter().map(|one| Some(&one.1)))?;
    raw.into_iter()
        .map(|(number, author, place, text, at, sent_at)| {
            Ok(Comment {
                number,
                author: people.get(&author)?,
                label: label(&place, stops),
                place,
                text,
                at,
                sent_at,
            })
        })
        .collect()
}

/// Those that the caller may see.
pub(super) fn of(
    db: &Connection,
    caller: &Caller,
    walkthrough: i64,
    stops: &[Stop],
) -> Result<Vec<Comment>> {
    select(
        db,
        stops,
        "WHERE c.walkthrough_id = ?1 AND (?2 OR c.post_id IS NOT NULL)",
        params![walkthrough, *caller == Caller::Human],
    )
}

fn one(db: &Connection, walkthrough: i64, number: u32) -> Result<Comment> {
    select(
        db,
        &stops_of(db, walkthrough)?,
        "WHERE c.walkthrough_id = ?1 AND c.number = ?2",
        [walkthrough, i64::from(number)],
    )?
    .pop()
    .ok_or_else(|| no_comment().into())
}

fn no_comment() -> Refusal {
    Refusal::not_found("there is no such comment on this walkthrough")
}

/// The numbers of the comments that each of these posts brought.
pub(crate) fn numbers_of_posts(
    db: &Connection,
    posts: &[i64],
) -> Result<HashMap<i64, SentComments>> {
    let mut query = db.prepare_cached(
        "SELECT c.post_id, w.number, c.number FROM walkthrough_comments c JOIN walkthroughs w ON w.id = c.walkthrough_id
         WHERE c.post_id IN (SELECT value FROM json_each(?1)) ORDER BY c.post_id, c.number",
    )?;
    let mut rows = query.query([json(&posts)?])?;
    let mut found: HashMap<i64, SentComments> = HashMap::new();
    while let Some(r) = rows.next()? {
        let walkthrough = WalkthroughNumber(r.get(1)?);
        let sent = found.entry(r.get(0)?).or_insert_with(|| SentComments {
            walkthrough,
            comments: vec![],
        });
        sent.comments.push(r.get(2)?);
    }
    Ok(found)
}

/// The comments themselves, for a post that brought some.
pub(crate) fn of_post(db: &Connection, post: i64) -> Result<Option<Brought>> {
    let found: Option<(i64, u32, String)> = db
        .prepare_cached(
            "SELECT w.id, w.number, w.title FROM walkthrough_comments c JOIN walkthroughs w ON w.id = c.walkthrough_id
             WHERE c.post_id = ?1 LIMIT 1",
        )?
        .query_row([post], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    let Some((id, number, title)) = found else {
        return Ok(None);
    };
    Ok(Some(Brought {
        walkthrough: WalkthroughNumber(number),
        title,
        comments: select(db, &stops_of(db, id)?, "WHERE c.post_id = ?1", [post])?,
    }))
}

/// Writes a comment down, for its author alone. Answers with its number.
fn write(
    tx: &Transaction<'_>,
    caller: &Caller,
    found: &Found,
    (place, text, key): (&Place, &str, Option<&str>),
    now: i64,
) -> Result<u32> {
    let id = found.id;
    let (place, answers) = match place {
        Place::Comment { number } => {
            let known = tx
                .prepare_cached(
                    "SELECT c.post_id IS NOT NULL, o.number FROM walkthrough_comments c
                     LEFT JOIN walkthrough_comments o ON o.id = c.answers
                     WHERE c.walkthrough_id = ?1 AND c.number = ?2 AND (?3 OR c.post_id IS NOT NULL)",
                )?
                .query_row(params![id, number, *caller == Caller::Human], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?;
            match check_answer(*number, known)? {
                Place::Comment { number } => (None, Some(number)),
                _ => return Err(unreadable("a place")),
            }
        }
        place => {
            // Only the file that it is in, since a diff can be large.
            let changes = match place {
                Place::File { path, .. } => changes_of(tx, id, Some(path))?,
                _ => vec![],
            };
            let place = check_place(place.clone(), &stops_of(tx, id)?, &changes)?;
            (Some(json(&place)?), None)
        }
    };
    let number: u32 = tx.query_row(
        "UPDATE walkthroughs SET last_comment = last_comment + 1 WHERE id = ?1 RETURNING last_comment",
        [id],
        |r| r.get(0),
    )?;
    let author = caller.as_actor();
    let (kind, agent) = people::columns(&author);
    // An agent's is sent in the same transaction, and has its post from the start.
    let post = match caller {
        Caller::Human => None,
        _ => Some(post(tx, caller, found, &[number], now)?),
    };
    tx.prepare_cached(
        "INSERT INTO walkthrough_comments
             (walkthrough_id, number, author_kind, author_agent, about, answers, text, at, post_id, key)
         VALUES (?1, ?2, ?3, ?4, ?5,
             (SELECT id FROM walkthrough_comments WHERE walkthrough_id = ?1 AND number = ?6), ?7, ?8, ?9, ?10)",
    )?
    .execute(params![
        id, number, kind, agent, place, answers, text, now, post, key
    ])?;
    Ok(number)
}

/// Puts the post into the ticket that brings these comments. The maker of the walkthrough hears of it as long as it is
/// open, whoever holds the ticket now. After that the foreman alone does, and not another agent that took the ticket.
fn post(
    tx: &Transaction<'_>,
    caller: &Caller,
    found: &Found,
    numbers: &[u32],
    now: i64,
) -> Result<i64> {
    let maker: Option<String> = tx
        .prepare_cached(
            "SELECT a.id FROM walkthroughs w JOIN agents a ON a.id = w.author_agent
             JOIN floors d ON d.id = a.floor_id LEFT JOIN jobs b ON b.id = a.job_id
             WHERE w.id = ?1 AND d.ended_at IS NULL AND b.closed_at IS NULL",
        )?
        .query_row([found.id], |r| r.get(0))
        .optional()?;
    let maker: Option<AgentId> = maker.map(|raw| stored::agent_id(&raw)).transpose()?;
    let holder = match maker {
        Some(_) => conversations::holder(tx, found.conversation)?,
        None => None,
    };
    let new = NewPost {
        text: &sent_words(found.number, numbers),
        change: None,
        key: None,
        origin: Origin::Written,
        audience: Audience {
            holder: holder.as_ref(),
            addressed: None,
            mentioned: maker.as_slice(),
        },
    };
    conversations::say(tx, found.conversation, &caller.as_actor(), &new, now)
}

/// The number of the comment that a key was used for, by the same author on the same walkthrough.
fn written_before(
    db: &Connection,
    caller: &Caller,
    found: &Found,
    key: &str,
) -> Result<Option<u32>> {
    let used: Option<(i64, u32, String, Option<String>)> = db
        .prepare_cached(
            "SELECT walkthrough_id, number, author_kind, author_agent FROM walkthrough_comments WHERE key = ?1",
        )?
        .query_row([key], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    let Some((walkthrough, number, kind, agent)) = used else {
        return Ok(None);
    };
    let author = caller.as_actor();
    if walkthrough != found.id || (kind.as_str(), agent.as_deref()) != people::columns(&author) {
        return Err(key_taken().into());
    }
    Ok(Some(number))
}

/// The row of one of the person's comments that was not sent yet.
fn unsent(db: &Connection, walkthrough: i64, number: u32) -> Result<i64> {
    let (id, is_sent) = db
        .prepare_cached(
            "SELECT id, post_id IS NOT NULL FROM walkthrough_comments WHERE walkthrough_id = ?1 AND number = ?2",
        )?
        .query_row([walkthrough, i64::from(number)], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?
        .ok_or_else(no_comment)?;
    check_not_sent(is_sent)?;
    Ok(id)
}

impl Store {
    /// Writes a comment down. The person's waits until they send it. An agent's is sent at once.
    pub fn write_comment(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: WalkthroughNumber,
        wanted: &KeepComment,
        now: i64,
    ) -> Result<Comment> {
        let text = comment(&wanted.text)?;
        let key = wanted.key.as_deref().map(key).transpose()?;
        self.write(|tx| {
            let found = find(tx, caller, worksite, number)?;
            if let Some(key) = &key
                && let Some(number) = written_before(tx, caller, &found, key)?
            {
                return one(tx, found.id, number);
            }
            if *caller == Caller::Human {
                let waiting = tx
                    .prepare_cached(
                        "SELECT COUNT(*) FROM walkthrough_comments WHERE walkthrough_id = ?1 AND post_id IS NULL",
                    )?
                    .query_row([found.id], |r| r.get(0))?;
                check_unsent(waiting)?;
            }
            let number = write(tx, caller, &found, (&wanted.place, &text, key.as_deref()), now)?;
            found.announce(tx, now)?;
            one(tx, found.id, number)
        })
    }

    /// Changes the words of a comment that was not sent yet.
    pub fn edit_comment(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        (number, comment_number): (WalkthroughNumber, u32),
        text: &str,
        now: i64,
    ) -> Result<Comment> {
        may_keep(caller)?;
        let text = comment(text)?;
        self.write(|tx| {
            let found = find(tx, caller, worksite, number)?;
            let id = unsent(tx, found.id, comment_number)?;
            let changed = tx.execute(
                "UPDATE walkthrough_comments SET text = ?2 WHERE id = ?1 AND text <> ?2",
                params![id, text],
            )?;
            if changed > 0 {
                found.announce(tx, now)?;
            }
            one(tx, found.id, comment_number)
        })
    }

    /// Takes a comment back that was not sent yet.
    pub fn take_back_comment(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        (number, comment_number): (WalkthroughNumber, u32),
        now: i64,
    ) -> Result<()> {
        may_keep(caller)?;
        self.write(|tx| {
            let found = find(tx, caller, worksite, number)?;
            let id = unsent(tx, found.id, comment_number)?;
            tx.execute("DELETE FROM walkthrough_comments WHERE id = ?1", [id])?;
            found.announce(tx, now)
        })
    }

    /// Sends every comment that waits, in one post. Without any it posts nothing, so it can be asked for twice.
    pub fn send_comments(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: WalkthroughNumber,
        now: i64,
    ) -> Result<CommentsResponse> {
        may_keep(caller)?;
        self.write(|tx| {
            let found = find(tx, caller, worksite, number)?;
            let numbers: Vec<u32> = tx
                .prepare_cached(
                    "SELECT number FROM walkthrough_comments WHERE walkthrough_id = ?1 AND post_id IS NULL
                     ORDER BY number",
                )?
                .query_map([found.id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if !numbers.is_empty() {
                // It wakes an agent.
                worksites::check_active(tx, worksite.as_str())?;
                let post = post(tx, caller, &found, &numbers, now)?;
                tx.execute(
                    "UPDATE walkthrough_comments SET post_id = ?2 WHERE walkthrough_id = ?1 AND post_id IS NULL",
                    [found.id, post],
                )?;
                found.announce(tx, now)?;
            }
            let comments = of(tx, caller, found.id, &stops_of(tx, found.id)?)?;
            Ok(CommentsResponse { comments })
        })
    }

    /// The comments that a post brought, each with its place in words.
    pub fn comments_of_post(&self, post: i64) -> Result<Option<Brought>> {
        self.read(|db| of_post(db, post))
    }
}
