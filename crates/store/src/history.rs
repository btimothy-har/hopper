//! Who has worked in a worksite, open and closed: its Jobs, found by what they did, and its Foremen. Nothing here is
//! kept for it: it is read from what the Jobs, their tickets and their blueprints left.

use crate::scratchpad::{score, words_of};
use crate::{Result, Store, fleet, stored};
use hopper_domain::blueprints::Blueprint;
use hopper_domain::tickets::TicketNumber;
use hopper_domain::{AgentId, Caller, JobId, Refusal, WorksiteKey};
use rusqlite::{Connection, params};

/// A Job as it can be told apart from every other one: a name is taken again once its Job is closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastJob {
    pub id: JobId,
    pub name: String,
    /// Its Operator.
    pub agent: AgentId,
    pub opened_at: i64,
    /// None while it is open.
    pub closed_at: Option<i64>,
}

/// What a Job worked on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    pub job: PastJob,
    /// The tickets it was given or did something in, oldest first.
    pub tickets: Vec<WorkedOn>,
    pub branch: Option<String>,
    pub pull: Option<String>,
    /// What it said last when it let go of a ticket, or else the newest result or goal of its blueprints.
    pub did: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkedOn {
    pub number: TicketNumber,
    pub title: String,
    pub state: String,
    pub closed_as: Option<String>,
}

/// One floor's Foreman.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PastForeman {
    pub agent: AgentId,
    pub began_at: i64,
    pub ended_at: Option<i64>,
}

/// A Job's work, and the words it can be found by.
struct Found {
    work: Work,
    /// Its name and the titles of its tickets, which count for more.
    named: String,
    told: String,
}

fn caller_worksite(db: &Connection, caller: &Caller) -> Result<WorksiteKey> {
    let floor = caller
        .floor()
        .ok_or_else(|| Refusal::forbidden("only an agent of a worksite may ask this"))?;
    fleet::worksite_of(db, floor)
}

/// The newest first.
fn jobs_of(db: &Connection, worksite: &WorksiteKey) -> Result<Vec<PastJob>> {
    let mut query = db.prepare_cached(
        "SELECT b.id, b.name, a.id, b.created_at, COALESCE(b.closed_at, d.ended_at)
         FROM jobs b JOIN floors d ON d.id = b.floor_id JOIN agents a ON a.job_id = b.id
         WHERE d.worksite = ?1 ORDER BY b.created_at DESC, b.rowid DESC",
    )?;
    let mut rows = query.query([worksite.as_str()])?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        found.push(PastJob {
            id: stored::job_id(&r.get::<_, String>(0)?)?,
            name: r.get(1)?,
            agent: stored::agent_id(&r.get::<_, String>(2)?)?,
            opened_at: r.get(3)?,
            closed_at: r.get(4)?,
        });
    }
    Ok(found)
}

/// The newest link of a kind that an agent recorded.
fn link(db: &Connection, agent: &AgentId, kind: &str) -> Result<Option<String>> {
    Ok(db
        .prepare_cached(
            "SELECT value FROM ticket_links WHERE author_agent = ?1 AND kind = ?2 ORDER BY id DESC LIMIT 1",
        )?
        .query_map(params![agent.as_str(), kind], |r| r.get(0))?
        .next()
        .transpose()?)
}

fn found(
    db: &Connection,
    worksite: &WorksiteKey,
    job: PastJob,
    blueprints: &[(String, Blueprint)],
) -> Result<Found> {
    let mut named = vec![job.name.clone()];
    let mut told = Vec::new();
    let mut tickets = Vec::new();
    let mut query = db.prepare_cached(
        "SELECT t.id, t.number, t.title, t.body, t.state, t.closed_as FROM tickets t
         WHERE t.worksite = ?1 AND (t.assigned_job = ?2 OR t.holder_agent = ?3 OR EXISTS (
             SELECT 1 FROM conversations c JOIN posts p ON p.conversation_id = c.id
             WHERE c.ticket_id = t.id AND p.author_agent = ?3
               AND p.change IN ('claim', 'takeover', 'block', 'done', 'release')))
         ORDER BY t.number",
    )?;
    let mut rows = query.query(params![
        worksite.as_str(),
        job.id.as_str(),
        job.agent.as_str()
    ])?;
    // What was recorded when the Job let go of a ticket, and when one of them was closed.
    let mut ends = db.prepare_cached(
        "SELECT p.text, p.author_agent IS ?2 FROM conversations c JOIN posts p ON p.conversation_id = c.id
         WHERE c.ticket_id = ?1 AND p.text <> ''
           AND (p.change = 'close' OR (p.author_agent = ?2 AND p.change IN ('block', 'done', 'release')))
         ORDER BY p.id",
    )?;
    let mut said: Option<(i64, String)> = None;
    while let Some(r) = rows.next()? {
        let ticket: i64 = r.get(0)?;
        let title: String = r.get(2)?;
        named.push(title.clone());
        told.push(r.get::<_, String>(3)?);
        tickets.push(WorkedOn {
            number: TicketNumber(r.get(1)?),
            title,
            state: r.get(4)?,
            closed_as: r.get(5)?,
        });
        let mut posts = ends.query(params![ticket, job.agent.as_str()])?;
        while let Some(post) = posts.next()? {
            let text: String = post.get(0)?;
            if post.get(1)? {
                said = Some((ticket, text.clone()));
            }
            told.push(text);
        }
    }
    let mut did = said.map(|(_, text)| text);
    let mut planned = None;
    for (_, blueprint) in blueprints.iter().filter(|(of, _)| of == job.agent.as_str()) {
        told.extend(blueprint.goals.iter().cloned());
        for step in &blueprint.steps {
            told.push(step.goal.clone());
            told.extend(step.criteria.iter().cloned());
        }
        let results = blueprint
            .steps
            .iter()
            .filter_map(|step| step.result.clone());
        told.extend(results.clone());
        planned = results
            .clone()
            .next_back()
            .or_else(|| blueprint.goals.first().cloned());
    }
    did = did.or(planned);
    let copy: Option<String> = db
        .prepare_cached("SELECT copy_branch FROM jobs WHERE id = ?1")?
        .query_row([job.id.as_str()], |r| r.get(0))?;
    Ok(Found {
        work: Work {
            branch: link(db, &job.agent, "branch")?.or(copy),
            pull: link(db, &job.agent, "pull")?,
            tickets,
            did,
            job,
        },
        named: named.join(" "),
        told: told.join(" "),
    })
}

/// Every blueprint of a worksite with its Operator, the oldest first.
fn blueprints_of(db: &Connection, worksite: &WorksiteKey) -> Result<Vec<(String, Blueprint)>> {
    let mut query = db.prepare_cached(
        "SELECT a.id, p.body FROM blueprints p JOIN jobs b ON b.id = p.job_id JOIN floors d ON d.id = b.floor_id
         JOIN agents a ON a.job_id = b.id WHERE d.worksite = ?1 ORDER BY p.id",
    )?;
    let mut rows = query.query([worksite.as_str()])?;
    let mut all = Vec::new();
    while let Some(r) = rows.next()? {
        let body: String = r.get(1)?;
        let blueprint =
            serde_json::from_str(&body).map_err(|_| crate::unreadable("a blueprint"))?;
        all.push((r.get(0)?, blueprint));
    }
    Ok(all)
}

impl Store {
    /// The Jobs of the caller's worksite that worked on these words, spelled roughly, the best match first and among
    /// equals the newest. Without words, the newest. The second part of the answer is how many more there are.
    pub fn find_jobs(
        &self,
        caller: &Caller,
        words: Option<&str>,
        limit: usize,
    ) -> Result<(Vec<Work>, usize)> {
        let query = words.map(words_of).filter(|words| !words.is_empty());
        self.read(|db| {
            let worksite = caller_worksite(db, caller)?;
            let blueprints = blueprints_of(db, &worksite)?;
            let mut jobs = jobs_of(db, &worksite)?;
            let mut more = 0;
            if query.is_none() {
                more = jobs.len().saturating_sub(limit);
                jobs.truncate(limit);
            }
            let mut scored = Vec::new();
            for job in jobs {
                let found = found(db, &worksite, job, &blueprints)?;
                let score = query.as_ref().map_or(1, |query| {
                    2 * score(query, &found.named) + score(query, &found.told)
                });
                if score > 0 {
                    scored.push((score, found.work));
                }
            }
            // Stable, so equal scores stay newest first.
            scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            more += scored.len().saturating_sub(limit);
            scored.truncate(limit);
            Ok((scored.into_iter().map(|(_, work)| work).collect(), more))
        })
    }

    /// Every Job of the caller's worksite, the newest first.
    pub fn past_jobs(&self, caller: &Caller) -> Result<Vec<PastJob>> {
        self.read(|db| jobs_of(db, &caller_worksite(db, caller)?))
    }

    /// The Foremen of the caller's worksite, the newest first.
    pub fn past_foremen(&self, caller: &Caller) -> Result<Vec<PastForeman>> {
        self.read(|db| {
            let worksite = caller_worksite(db, caller)?;
            let mut query = db.prepare_cached(
                "SELECT a.id, d.created_at, d.ended_at FROM floors d
                 JOIN agents a ON a.floor_id = d.id AND a.kind = 'foreman'
                 WHERE d.worksite = ?1 ORDER BY d.ended_at IS NOT NULL, d.created_at DESC, d.rowid DESC",
            )?;
            let mut rows = query.query([worksite.as_str()])?;
            let mut all = Vec::new();
            while let Some(r) = rows.next()? {
                all.push(PastForeman {
                    agent: stored::agent_id(&r.get::<_, String>(0)?)?,
                    began_at: r.get(1)?,
                    ended_at: r.get(2)?,
                });
            }
            Ok(all)
        })
    }
}
