//! Who has worked in a worksite, open and closed: its Jobs, found by what they did, and its Foremen. Nothing here is
//! kept for it: it is read from what the Jobs, their tickets and their blueprints left.

use crate::scratchpad::{score, words_of};
use crate::{Result, Store, fleet, stored};
use hopper_domain::blueprints::Blueprint;
use hopper_domain::tickets::TicketNumber;
use hopper_domain::{AgentId, Caller, JobId, Refusal, WorksiteKey};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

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

/// A Job with the branch of its working copy.
type Job = (PastJob, Option<String>);

/// The newest first.
fn jobs_of(db: &Connection, worksite: &WorksiteKey) -> Result<Vec<Job>> {
    let mut query = db.prepare_cached(
        "SELECT b.id, b.name, a.id, b.created_at, COALESCE(b.closed_at, d.ended_at), b.copy_branch
         FROM jobs b JOIN floors d ON d.id = b.floor_id JOIN agents a ON a.job_id = b.id
         WHERE d.worksite = ?1 ORDER BY b.created_at DESC, b.rowid DESC",
    )?;
    let mut rows = query.query([worksite.as_str()])?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let job = PastJob {
            id: stored::job_id(&r.get::<_, String>(0)?)?,
            name: r.get(1)?,
            agent: stored::agent_id(&r.get::<_, String>(2)?)?,
            opened_at: r.get(3)?,
            closed_at: r.get(4)?,
        };
        found.push((job, r.get(5)?));
    }
    Ok(found)
}

struct TicketRow {
    id: i64,
    worked: WorkedOn,
    body: String,
    assigned_job: Option<String>,
    holder: Option<String>,
}

/// What moved a ticket, or closed it.
struct Move {
    ticket: i64,
    by: Option<String>,
    change: String,
    text: String,
}

/// All that a search reads, as it is stored. It is read in one go and looked through afterwards, since everything else
/// that uses the store waits while it is read.
struct Stored {
    jobs: Vec<Job>,
    /// Oldest first, by number.
    tickets: Vec<TicketRow>,
    /// Oldest first.
    moves: Vec<Move>,
    /// The agent, kind and value of each link, oldest first.
    links: Vec<(String, String, String)>,
    /// The Operator and body of each blueprint, oldest first.
    blueprints: Vec<(String, String)>,
}

fn load(db: &Connection, worksite: &WorksiteKey) -> Result<Stored> {
    let of = [worksite.as_str()];
    let tickets = db
        .prepare_cached(
            "SELECT id, number, title, state, closed_as, body, assigned_job, holder_agent
             FROM tickets WHERE worksite = ?1 ORDER BY number",
        )?
        .query_map(of, |r| {
            Ok(TicketRow {
                id: r.get(0)?,
                worked: WorkedOn {
                    number: TicketNumber(r.get(1)?),
                    title: r.get(2)?,
                    state: r.get(3)?,
                    closed_as: r.get(4)?,
                },
                body: r.get(5)?,
                assigned_job: r.get(6)?,
                holder: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let moves = db
        .prepare_cached(
            "SELECT c.ticket_id, p.author_agent, p.change, p.text
             FROM conversations c JOIN posts p ON p.conversation_id = c.id
             WHERE c.worksite = ?1 AND c.ticket_id IS NOT NULL
               AND p.change IN ('claim', 'takeover', 'block', 'done', 'release', 'close')
             ORDER BY p.id",
        )?
        .query_map(of, |r| {
            Ok(Move {
                ticket: r.get(0)?,
                by: r.get(1)?,
                change: r.get(2)?,
                text: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let links = db
        .prepare_cached(
            "SELECT l.author_agent, l.kind, l.value FROM ticket_links l JOIN tickets t ON t.id = l.ticket_id
             WHERE t.worksite = ?1 AND l.author_agent IS NOT NULL ORDER BY l.id",
        )?
        .query_map(of, |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let blueprints = db
        .prepare_cached(
            "SELECT a.id, p.body FROM blueprints p JOIN jobs b ON b.id = p.job_id JOIN floors d ON d.id = b.floor_id
             JOIN agents a ON a.job_id = b.id WHERE d.worksite = ?1 ORDER BY p.id",
        )?
        .query_map(of, |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Stored {
        jobs: jobs_of(db, worksite)?,
        tickets,
        moves,
        links,
        blueprints,
    })
}

/// What was read, by what it is looked up with.
struct Index<'a> {
    tickets: &'a [TicketRow],
    /// The tickets that an agent moved.
    moved: HashMap<&'a str, HashSet<i64>>,
    /// The moves of a ticket, with their place among all.
    moves: HashMap<i64, Vec<(usize, &'a Move)>>,
    /// The newest link of a kind that an agent recorded.
    links: HashMap<(&'a str, &'a str), &'a str>,
    blueprints: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Index<'a> {
    fn new(stored: &'a Stored) -> Self {
        let mut index = Self {
            tickets: &stored.tickets,
            moved: HashMap::new(),
            moves: HashMap::new(),
            links: HashMap::new(),
            blueprints: HashMap::new(),
        };
        for (place, one) in stored.moves.iter().enumerate() {
            index
                .moves
                .entry(one.ticket)
                .or_default()
                .push((place, one));
            // Closing a ticket is no work on it.
            if let Some(by) = one.by.as_deref().filter(|_| one.change != "close") {
                index.moved.entry(by).or_default().insert(one.ticket);
            }
        }
        for (agent, kind, value) in &stored.links {
            index.links.insert((agent, kind), value);
        }
        for (agent, body) in &stored.blueprints {
            index.blueprints.entry(agent).or_default().push(body);
        }
        index
    }

    fn found(&self, job: &PastJob, copy: Option<&str>) -> Result<Found> {
        let agent = job.agent.as_str();
        let moved = self.moved.get(agent);
        let mut named = vec![job.name.clone()];
        let mut told = Vec::new();
        let mut tickets = Vec::new();
        // The newest thing it said, by its place among all moves.
        let mut said: Option<(usize, &str)> = None;
        for ticket in self.tickets.iter().filter(|ticket| {
            ticket.assigned_job.as_deref() == Some(job.id.as_str())
                || ticket.holder.as_deref() == Some(agent)
                || moved.is_some_and(|moved| moved.contains(&ticket.id))
        }) {
            named.push(ticket.worked.title.clone());
            told.push(ticket.body.clone());
            tickets.push(ticket.worked.clone());
            for (place, one) in self.moves.get(&ticket.id).into_iter().flatten() {
                let its = one.by.as_deref() == Some(agent)
                    && matches!(one.change.as_str(), "block" | "done" | "release");
                if one.text.is_empty() || !(its || one.change == "close") {
                    continue;
                }
                if its && said.is_none_or(|(newest, _)| *place > newest) {
                    said = Some((*place, &one.text));
                }
                told.push(one.text.clone());
            }
        }
        let mut planned = None;
        for body in self.blueprints.get(agent).into_iter().flatten() {
            let blueprint: Blueprint =
                serde_json::from_str(body).map_err(|_| crate::unreadable("a blueprint"))?;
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
        let link = |kind| {
            self.links
                .get(&(agent, kind))
                .map(|&value| value.to_owned())
        };
        Ok(Found {
            work: Work {
                branch: link("branch").or_else(|| copy.map(str::to_owned)),
                pull: link("pull"),
                tickets,
                did: said.map(|(_, text)| text.to_owned()).or(planned),
                job: job.clone(),
            },
            named: named.join(" "),
            told: told.join(" "),
        })
    }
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
        let stored = self.read(|db| load(db, &caller_worksite(db, caller)?))?;
        let index = Index::new(&stored);
        let mut jobs = &stored.jobs[..];
        let mut more = 0;
        if query.is_none() {
            more = jobs.len().saturating_sub(limit);
            jobs = &jobs[..jobs.len() - more];
        }
        let mut scored = Vec::new();
        for (job, copy) in jobs {
            let found = index.found(job, copy.as_deref())?;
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
    }

    /// Every Job of the caller's worksite, the newest first.
    pub fn past_jobs(&self, caller: &Caller) -> Result<Vec<PastJob>> {
        let jobs = self.read(|db| jobs_of(db, &caller_worksite(db, caller)?))?;
        Ok(jobs.into_iter().map(|(job, _)| job).collect())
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
