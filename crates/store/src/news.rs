//! The posts that an agent is only told the number of, until it reads them.

use crate::conversations::{self, Audience, NewPost};
use crate::{Result, Store, unreadable};
use hopper_domain::deliveries::{CountDue, Counted, Landed, News, Origin, Way, count_due};
use hopper_domain::fleet::{Finding, LeftBehind, OtherDefault, SETUP_LEFT_FILES, SetupFailed};
use hopper_domain::{Actor, AgentId, SessionId};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// Puts a post before an agent.
pub(crate) fn deliver(tx: &Transaction<'_>, post: i64, agent: &AgentId, way: Way) -> Result<()> {
    let news = match way {
        Way::Whole => None,
        Way::Counted(news) => Some(news.as_str()),
    };
    tx.prepare_cached("INSERT INTO deliveries (post_id, agent_id, news) VALUES (?1, ?2, ?3)")?
        .execute(params![post, agent.as_str(), news])?;
    Ok(())
}

/// Tells an agent something in Hopper's own words, in its direct line.
pub(crate) fn tell(
    tx: &Transaction<'_>,
    agent: &AgentId,
    news: News,
    text: &str,
    now: i64,
) -> Result<()> {
    say(tx, agent, news, text, None, now)
}

/// The same, under a key by which the caller can tell that it was said.
pub(crate) fn tell_once(
    tx: &Transaction<'_>,
    agent: &AgentId,
    news: News,
    text: &str,
    key: &str,
    now: i64,
) -> Result<()> {
    say(tx, agent, news, text, Some(key), now)
}

fn say(
    tx: &Transaction<'_>,
    agent: &AgentId,
    news: News,
    text: &str,
    key: Option<&str>,
    now: i64,
) -> Result<()> {
    let line = conversations::direct_line(tx, agent)?;
    let post = NewPost {
        text,
        change: None,
        key,
        origin: Origin::Told(news),
        audience: Audience {
            addressed: Some(agent),
            ..Audience::default()
        },
    };
    conversations::say(tx, line, &Actor::Program, &post, now).map(drop)
}

/// Tells a foreman that the remote has another default branch, once for each change from one to another.
pub(crate) fn tell_other_default(
    tx: &Transaction<'_>,
    foreman: &AgentId,
    other: &OtherDefault,
    now: i64,
) -> Result<()> {
    let OtherDefault { remote, from, to } = other;
    // No caller's key has a colon, and neither has a name that git takes for a remote or a branch.
    let key = format!("other-default:{}:{remote}:{from}:{to}", foreman.as_str());
    if conversations::find_key(tx, &key)?.is_some() {
        return Ok(());
    }
    let text = other.told_foreman();
    tell_once(tx, foreman, News::Message, &text, &key, now)
}

/// What a session is to be told of the posts that wait to be read.
pub(crate) enum Due {
    Line {
        mark: String,
        waiting: Vec<News>,
    },
    /// Nothing before this time.
    At(i64),
    Nothing,
}

/// `holding` is a JSON list of the marks that the session has and that entered no turn yet.
pub(crate) fn due(
    tx: &Transaction<'_>,
    (session, agent): (&SessionId, &AgentId),
    holding: &str,
    mark: &str,
    now: i64,
) -> Result<Due> {
    let (newest, waiting) = waiting(tx, agent)?;
    let last: Option<(i64, String, Counted)> = tx
        .prepare_cached(
            "SELECT id, mark, at, through, taken_at IS NOT NULL,
                 mark IN (SELECT value FROM json_each(?2))
             FROM counts WHERE session_id = ?1 ORDER BY id DESC LIMIT 1",
        )?
        .query_row(params![session.as_str(), holding], |r| {
            let landed = match (r.get(4)?, r.get(5)?) {
                (true, _) => Landed::Taken,
                (false, true) => Landed::Held,
                (false, false) => Landed::Lost,
            };
            let counted = Counted {
                at: r.get(2)?,
                through: r.get(3)?,
                landed,
            };
            Ok((r.get(0)?, r.get(1)?, counted))
        })
        .optional()?;
    let mark = match (
        count_due(newest, last.as_ref().map(|last| last.2), now),
        last,
    ) {
        (CountDue::No, _) => return Ok(Due::Nothing),
        (CountDue::At(at), _) => return Ok(Due::At(at)),
        (CountDue::Again, Some((id, known, _))) => {
            tx.prepare_cached("UPDATE counts SET through = ?2 WHERE id = ?1")?
                .execute(params![id, newest])?;
            known
        }
        (CountDue::Now | CountDue::Again, _) => {
            tx.prepare_cached(
                "INSERT INTO counts (session_id, mark, at, through) VALUES (?1, ?2, ?3, ?4)",
            )?
            .execute(params![session.as_str(), mark, now, newest])?;
            mark.to_owned()
        }
    };
    Ok(Due::Line { mark, waiting })
}

/// Notes that a line entered a turn. A mark that nobody knows is passed over.
pub(crate) fn seen(tx: &Transaction<'_>, session: &SessionId, mark: &str, now: i64) -> Result<()> {
    tx.prepare_cached(
        "UPDATE counts SET taken_at = ?3 WHERE mark = ?2 AND session_id = ?1 AND taken_at IS NULL",
    )?
    .execute(params![session.as_str(), mark, now])?;
    Ok(())
}

impl Store {
    /// Tells a foreman that its checkout stays behind.
    pub fn folder_left_behind(&self, agent: &AgentId, left: LeftBehind, now: i64) -> Result<()> {
        self.write(|tx| tell(tx, agent, News::Folder, &left.told(), now))
    }

    /// Tells a foreman what was found out about the remote when its checkout was made.
    pub fn floor_started(&self, agent: &AgentId, found: &Finding, now: i64) -> Result<()> {
        self.write(|tx| match found {
            Finding::Unreached(it) => tell(tx, agent, News::Folder, &it.told_foreman(), now),
            Finding::OtherDefault(it) => tell_other_default(tx, agent, it, now),
        })
    }

    /// Tells a foreman that the set-up command did not succeed in its checkout.
    pub fn folder_not_set_up(&self, agent: &AgentId, failed: &SetupFailed, now: i64) -> Result<()> {
        self.write(|tx| tell(tx, agent, News::Folder, &failed.told_foreman(), now))
    }

    /// Tells a foreman that the set-up command left files that hold its checkout where it is.
    pub fn folder_holds_setup_files(&self, agent: &AgentId, now: i64) -> Result<()> {
        self.write(|tx| tell(tx, agent, News::Folder, SETUP_LEFT_FILES, now))
    }

    /// Tells a foreman again of what waits for it.
    pub fn remind(&self, agent: &AgentId, text: &str, now: i64) -> Result<()> {
        self.write(|tx| tell(tx, agent, News::Reminder, text, now))
    }

    /// What the posts are about that wait to be read by an agent.
    pub fn unread(&self, agent: &AgentId) -> Result<Vec<News>> {
        self.read(|db| Ok(waiting(db, agent)?.1))
    }
}

/// The newest post that waits to be read, and what each of them is about.
fn waiting(db: &Connection, agent: &AgentId) -> Result<(Option<i64>, Vec<News>)> {
    let found: Vec<(i64, String)> = db
        .prepare_cached(
            "SELECT post_id, news FROM deliveries
             WHERE agent_id = ?1 AND taken_at IS NULL AND news IS NOT NULL ORDER BY post_id",
        )?
        .query_map([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let newest = found.last().map(|(post, _)| *post);
    let about = found.iter().map(|(_, news)| News::parse(news));
    let about: Option<Vec<News>> = about.collect();
    Ok((newest, about.ok_or_else(|| unreadable("an update"))?))
}
