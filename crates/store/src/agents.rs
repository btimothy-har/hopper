//! The life of an agent: opened, run, ended, run again and closed. What it is doing right now is not kept here, since
//! only the machine it runs on knows.

use crate::asked::Asked;
use crate::tickets::{refs, release_held, withdraw_all};
use crate::{
    Result, Store, asked, changes, comebacks, fleet, news, sessions, stored, unreadable, worksites,
};
use crate::{blueprints, people};
use hopper_domain::asked::Door;
use hopper_domain::comeback::{Comeback, ProgramEnd};
use hopper_domain::deliveries::News;
use hopper_domain::fleet::{
    FOREMAN, Finding, JobLevel, Post, Trouble, check_floor_may_close, check_runs, job_name,
};
use hopper_domain::{AgentId, Caller, FloorId, JobId, Refusal, SessionId, WorksiteKey};
use hopper_protocol::{ChangeBody, Person, TicketRef};
use rusqlite::{Connection, OptionalExtension, Params, Row, Transaction, params};

/// A job's own checkout. Everything that is needed to remove it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CopyRecord {
    pub path: String,
    pub branch: String,
    /// The full ref that the branch was cut from.
    pub base: String,
    /// The folder in it that matches the worksite, when the worksite is a folder in a repository.
    pub subfolder: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    /// It was opened or is to run again, and has no session yet.
    Preparing,
    Running {
        session: SessionId,
        started_at: i64,
        /// Its adapter has called.
        opened: bool,
    },
    Ended {
        why: String,
        at: i64,
    },
    /// The person ended it, and it stays so until somebody starts it again.
    Stopped {
        at: i64,
    },
    Closed {
        note: Option<String>,
        at: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRecord {
    pub id: AgentId,
    pub person: Person,
    pub worksite: WorksiteKey,
    pub conversation_id: i64,
    pub run: Run,
    /// What somebody asked to be done with it, while that is under way. Never of a closed one.
    pub asked: Option<Asked>,
    /// Of a foreman whose program ended although nobody asked for that.
    pub comeback: Option<Comeback>,
    pub holds: Vec<TicketRef>,
    pub copy: Option<CopyRecord>,
    /// Of an operator's job.
    pub level: Option<JobLevel>,
    /// The step of its blueprint that is being checked, counted from 1.
    pub checking: Option<usize>,
}

const RECORD: &str = "
SELECT a.id, d.worksite, c.id,
    b.copy_path, b.copy_branch, b.copy_base, b.copy_subfolder,
    COALESCE(b.closed_at, d.ended_at), a.closed_note,
    s.id, s.started_at, s.opened_at IS NOT NULL,
    a.ended_why, a.ended_at, b.level, a.stopped_at,
    k.tries, k.away_since IS NOT NULL, k.due_at
FROM agents a
JOIN floors d ON d.id = a.floor_id
JOIN conversations c ON c.agent_id = a.id
LEFT JOIN jobs b ON b.id = a.job_id
LEFT JOIN sessions s ON s.agent_id = a.id AND s.ended_at IS NULL
LEFT JOIN comebacks k ON k.agent_id = a.id
";

fn copy(r: &Row<'_>) -> rusqlite::Result<Option<CopyRecord>> {
    let Some(path) = r.get(3)? else {
        return Ok(None);
    };
    Ok(Some(CopyRecord {
        path,
        branch: r.get(4)?,
        base: r.get(5)?,
        subfolder: r.get(6)?,
    }))
}

fn run(r: &Row<'_>) -> Result<Run> {
    if let Some(at) = r.get(7)? {
        return Ok(Run::Closed {
            note: r.get(8)?,
            at,
        });
    }
    if let Some(session) = r.get::<_, Option<String>>(9)? {
        return Ok(Run::Running {
            session: stored::session_id(&session)?,
            started_at: r.get(10)?,
            opened: r.get(11)?,
        });
    }
    if let Some(at) = r.get(15)? {
        return Ok(Run::Stopped { at });
    }
    match r.get(12)? {
        Some(why) => Ok(Run::Ended {
            why,
            at: r.get(13)?,
        }),
        None => Ok(Run::Preparing),
    }
}

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<AgentRecord>> {
    let mut query = db.prepare_cached(&format!("{RECORD} {which}"))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let raw: String = r.get(0)?;
        let id = stored::agent_id(&raw)?;
        let worksite: String = r.get(1)?;
        let level: Option<String> = r.get(14)?;
        let person = people::find(db, &id)?.ok_or_else(|| unreadable("an agent"))?;
        let checking = match &person {
            Person::Operator { job, .. } => blueprints::checking_of(db, &job.id)?,
            _ => None,
        };
        found.push(AgentRecord {
            person,
            checking,
            worksite: stored::worksite_key(&worksite)?,
            conversation_id: r.get(2)?,
            copy: copy(r)?,
            run: run(r)?,
            asked: asked::of(db, &id)?,
            comeback: comebacks::read(r, 16)?,
            level: level.as_deref().map(stored::job_level).transpose()?,
            holds: refs(db, "WHERE t.holder_agent = ?1", [id.as_str()])?,
            id,
        });
    }
    Ok(found)
}

pub(crate) fn one(db: &Connection, agent: &AgentId) -> Result<AgentRecord> {
    select(db, "WHERE a.id = ?1", [agent.as_str()])?
        .pop()
        .ok_or_else(|| Refusal::not_found("there is no such agent").into())
}

/// The open agents of a worksite.
pub(crate) fn open_in(db: &Connection, worksite: &WorksiteKey) -> Result<Vec<AgentRecord>> {
    select(
        db,
        "WHERE d.worksite = ?1 AND d.ended_at IS NULL AND b.closed_at IS NULL ORDER BY a.id",
        [worksite.as_str()],
    )
}

pub(crate) fn announce(
    tx: &Transaction<'_>,
    worksite: &WorksiteKey,
    agent: &AgentId,
    now: i64,
) -> Result<()> {
    let body = ChangeBody::AgentChanged {
        agent_id: agent.clone(),
    };
    changes::record(tx, now, worksite, &body)
}

pub(crate) fn changed(tx: &Transaction<'_>, agent: &AgentId, now: i64) -> Result<()> {
    let record = one(tx, agent)?;
    announce(tx, &record.worksite, agent, now)
}

fn open_floor_of(db: &Connection, worksite: &WorksiteKey) -> Result<Option<(FloorId, AgentId)>> {
    let found: Option<(String, String)> = db
        .prepare_cached(
            "SELECT d.id, a.id FROM floors d JOIN agents a ON a.floor_id = d.id AND a.kind = 'foreman'
             WHERE d.worksite = ?1 AND d.ended_at IS NULL ORDER BY d.created_at LIMIT 1",
        )?
        .query_row([worksite.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    found
        .map(|(floor, agent)| Ok((stored::floor_id(&floor)?, stored::agent_id(&agent)?)))
        .transpose()
}

impl Store {
    /// Opens a floor over a worksite, with its foreman still to be started. The worksite's open floor answers as it is.
    /// The second part of the answer says whether it is new.
    pub fn open_floor(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        (floor, foreman): (&FloorId, &AgentId),
        now: i64,
    ) -> Result<(AgentRecord, bool)> {
        check_runs(caller, Post::Foreman)?;
        self.write(|tx| {
            worksites::check_exists(tx, worksite)?;
            worksites::check_active(tx, worksite.as_str())?;
            if let Some((_, agent)) = open_floor_of(tx, worksite)? {
                return Ok((one(tx, &agent)?, false));
            }
            fleet::insert_floor(tx, floor, worksite, foreman, now)?;
            announce(tx, worksite, foreman, now)?;
            Ok((one(tx, foreman)?, true))
        })
    }

    /// Opens a job in a worksite's floor, with its operator still to be started.
    pub fn open_job(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        (name, level): (&str, JobLevel),
        (job, operator): (&JobId, &AgentId),
        now: i64,
    ) -> Result<AgentRecord> {
        let name = job_name(name)?;
        self.write(|tx| {
            worksites::check_exists(tx, worksite)?;
            worksites::check_active(tx, worksite.as_str())?;
            let Some((floor, foreman)) = open_floor_of(tx, worksite)? else {
                return Err(Refusal::conflict("this worksite has no Foreman: start one first").into());
            };
            check_runs(caller, Post::Operator(&floor))?;
            asked::check(tx, &foreman, Door::OpenJob)?;
            let taken: bool = tx
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM jobs
                                    WHERE floor_id = ?1 AND closed_at IS NULL AND name = ?2 COLLATE NOCASE)",
                )?
                .query_row(params![floor.as_str(), name], |r| r.get(0))?;
            if taken {
                return Err(Refusal::conflict(
                    "an open Job in this worksite has that name already: choose another",
                )
                .into());
            }
            fleet::insert_job(tx, job, &floor, (&name, level), operator, now)?;
            announce(tx, worksite, operator, now)?;
            one(tx, operator)
        })
    }

    /// The agents by worksite, each foreman before its operators. Closed ones only when asked for.
    pub fn agents(&self, worksite: Option<&WorksiteKey>, closed: bool) -> Result<Vec<AgentRecord>> {
        self.read(|db| {
            select(
                db,
                "JOIN worksites p ON p.key = d.worksite
                 WHERE (?1 IS NULL OR d.worksite = ?1)
                   AND (?2 OR (d.ended_at IS NULL AND b.closed_at IS NULL))
                 ORDER BY p.label COLLATE NOCASE, p.key, d.created_at, d.id, a.kind, b.name COLLATE NOCASE, a.id",
                params![worksite.map(WorksiteKey::as_str), closed],
            )
        })
    }

    /// An open job's operator or, by the word that agents use, the foreman of a worksite.
    pub fn agent_named(&self, worksite: &WorksiteKey, name: &str) -> Result<AgentRecord> {
        let found = self
            .agents(Some(worksite), false)?
            .into_iter()
            .find(|agent| {
                let known = match &agent.person {
                    Person::Operator { job, .. } => &job.name,
                    _ => FOREMAN,
                };
                known.eq_ignore_ascii_case(name.trim())
            });
        found.ok_or_else(|| {
            Refusal::not_found("no open Job here has that name: list_jobs shows them").into()
        })
    }

    pub fn agent(&self, agent: &AgentId) -> Result<AgentRecord> {
        self.read(|db| one(db, agent))
    }

    /// Keeps where an operator's working copy is, and tells what was found out about the remote when it was made: the
    /// operator that it may be behind, or the foreman that the remote has another default branch.
    pub fn keep_copy(
        &self,
        job: &JobId,
        copy: &CopyRecord,
        found: Option<&Finding>,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE jobs SET copy_path = ?2, copy_branch = ?3, copy_base = ?4, copy_subfolder = ?5 WHERE id = ?1",
                params![job.as_str(), copy.path, copy.branch, copy.base, copy.subfolder],
            )?;
            let operator = fleet::operator_of(tx, job)?;
            match found {
                Some(Finding::Unreached(it)) => {
                    news::tell(tx, &operator, News::Folder, &it.told_operator(), now)?;
                }
                Some(Finding::OtherDefault(it)) => {
                    if let Some(foreman) = fleet::foreman_over(tx, &operator)? {
                        news::tell_other_default(tx, &foreman, it, now)?;
                    }
                }
                None => {}
            }
            changed(tx, &operator, now)
        })
    }

    /// Notes that an agent does not run any more, or could not be started, and ends its session and credential. A
    /// closed agent stays closed, and one that the person stopped stays stopped. While something else is under way with
    /// it, that is why it does not run, and that has the last word. Whether a foreman is to be started again is decided
    /// here, from how and when its program ended.
    pub fn agent_ended(
        &self,
        agent: &AgentId,
        why: &str,
        (ending, at): (ProgramEnd, i64),
        now: i64,
    ) -> Result<()> {
        self.write(|tx| {
            let record = one(tx, agent)?;
            if record.asked.is_some()
                || matches!(record.run, Run::Closed { .. } | Run::Stopped { .. })
            {
                return Ok(());
            }
            sessions::end_of(tx, agent, now)?;
            // There it is as if the person had stopped it: nothing starts it again by itself.
            if worksites::is_inactive(tx, record.worksite.as_str())? {
                tx.execute(
                    "UPDATE agents SET stopped_at = ?2 WHERE id = ?1",
                    params![agent.as_str(), now],
                )?;
                return announce(tx, &record.worksite, agent, now);
            }
            tx.execute(
                "UPDATE agents SET ended_why = ?2, ended_at = ?3 WHERE id = ?1",
                params![agent.as_str(), why, now],
            )?;
            if matches!(record.person, Person::Foreman { .. }) {
                comebacks::ended(tx, &record, (ending, at), now)?;
            }
            tell_trouble(tx, &record, Trouble::Ended, why, now)?;
            announce(tx, &record.worksite, agent, now)
        })
    }

    /// Notes that the person stopped an agent that ran, and ends its session and credential.
    pub fn stop_agent(&self, caller: &Caller, agent: &AgentId, now: i64) -> Result<()> {
        self.write(|tx| {
            let record = may_stop(tx, caller, agent)?;
            asked::done(tx, agent)?;
            sessions::end_of(tx, agent, now)?;
            tx.execute(
                "UPDATE agents SET stopped_at = ?2, ended_why = NULL, ended_at = NULL WHERE id = ?1",
                params![agent.as_str(), now],
            )?;
            tell_trouble(tx, &record, Trouble::Stopped, "", now)?;
            announce(tx, &record.worksite, agent, now)
        })
    }

    /// Ends whatever run an agent has, so that it can be started again.
    pub fn run_again(&self, caller: &Caller, agent: &AgentId, now: i64) -> Result<AgentRecord> {
        self.write(|tx| {
            let record = one(tx, agent)?;
            check_runs(caller, post(&record)?)?;
            if matches!(record.run, Run::Closed { .. }) {
                return Err(Refusal::conflict("that agent was closed: open a new one").into());
            }
            worksites::check_active(tx, record.worksite.as_str())?;
            asked::done(tx, agent)?;
            sessions::end_of(tx, agent, now)?;
            comebacks::begin_anew(tx, agent)?;
            is_to_start(tx, agent)?;
            announce(tx, &record.worksite, agent, now)?;
            one(tx, agent)
        })
    }

    /// Closes a job, or a floor whose jobs are closed. Its tickets go back to the queue, and nothing stays assigned to
    /// it. Closing it again changes nothing.
    pub fn close_agent(
        &self,
        caller: &Caller,
        agent: &AgentId,
        note: Option<&str>,
        now: i64,
    ) -> Result<AgentRecord> {
        self.write(|tx| {
            let record = one(tx, agent)?;
            check_runs(caller, post(&record)?)?;
            if matches!(record.run, Run::Closed { .. }) {
                return Ok(record);
            }
            may_close(tx, &record)?;
            asked::done(tx, agent)?;
            release_held(tx, agent, now)?;
            sessions::end_of(tx, agent, now)?;
            match &record.person {
                Person::Operator { job, .. } => {
                    withdraw_all(tx, &job.id, now)?;
                    blueprints::stop_with_job(tx, &job.id, now)?;
                    tx.execute(
                        "UPDATE jobs SET closed_at = ?2 WHERE id = ?1",
                        params![job.id.as_str(), now],
                    )?;
                }
                Person::Foreman { floor_id, .. } => {
                    tx.execute(
                        "UPDATE floors SET ended_at = ?2 WHERE id = ?1",
                        params![floor_id.as_str(), now],
                    )?;
                }
                Person::Human | Person::Program => return Err(unreadable("an agent")),
            }
            tx.execute(
                "UPDATE agents SET closed_note = ?2 WHERE id = ?1",
                params![agent.as_str(), note],
            )?;
            announce(tx, &record.worksite, agent, now)?;
            one(tx, agent)
        })
    }

    /// Announces that an agent is in another state. What state that is, the server knows.
    pub fn agent_changed(&self, agent: &AgentId, now: i64) -> Result<()> {
        self.write(|tx| changed(tx, agent, now))
    }

    /// Tells an operator's foreman what keeps it from going on, unless that was the last thing it was told about it.
    /// `line` is what its terminal says.
    pub fn operator_stopped(
        &self,
        agent: &AgentId,
        trouble: Trouble,
        line: &str,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| tell_trouble(tx, &one(tx, agent)?, trouble, line, now))
    }

    /// Notes that an agent works, so that its foreman hears of the next trouble whatever it is.
    pub fn agent_works(&self, agent: &AgentId) -> Result<()> {
        self.write(|tx| {
            tx.prepare_cached(
                "UPDATE agents SET told_of = NULL WHERE id = ?1 AND told_of IS NOT NULL",
            )?
            .execute([agent.as_str()])?;
            Ok(())
        })
    }
}

/// Nobody is told about a foreman or a job that was closed.
fn tell_trouble(
    tx: &Transaction<'_>,
    record: &AgentRecord,
    trouble: Trouble,
    line: &str,
    now: i64,
) -> Result<()> {
    let Person::Operator { job, .. } = &record.person else {
        return Ok(());
    };
    if matches!(record.run, Run::Closed { .. }) {
        return Ok(());
    }
    let is_new = tx.execute(
        "UPDATE agents SET told_of = ?2 WHERE id = ?1 AND told_of IS NOT ?2",
        params![record.id.as_str(), trouble.as_str()],
    )?;
    if is_new > 0
        && let Some(over) = fleet::foreman_over(tx, &record.id)?
    {
        let text = trouble.told(&job.name, line);
        news::tell(tx, &over, News::Job(trouble), &text, now)?;
    }
    Ok(())
}

pub(crate) fn post(record: &AgentRecord) -> Result<Post<'_>> {
    match &record.person {
        Person::Foreman { .. } => Ok(Post::Foreman),
        Person::Operator { floor_id, .. } => Ok(Post::Operator(floor_id)),
        Person::Human | Person::Program => Err(unreadable("an agent")),
    }
}

/// One that Hopper is about to start again can be stopped too, or nobody could keep it down.
pub(crate) fn check_stops(record: &AgentRecord) -> Result<()> {
    let comes_back = record.comeback.is_some_and(|it| it.due_at.is_some());
    if matches!(record.run, Run::Running { .. }) || comes_back {
        return Ok(());
    }
    Err(Refusal::conflict("that agent does not run").into())
}

/// Nothing says any more why it does not run, so it is being started.
pub(crate) fn is_to_start(tx: &Transaction<'_>, agent: &AgentId) -> Result<()> {
    tx.execute(
        "UPDATE agents SET ended_why = NULL, ended_at = NULL, stopped_at = NULL, told_of = NULL
         WHERE id = ?1",
        [agent.as_str()],
    )?;
    Ok(())
}

fn may_stop(db: &Connection, caller: &Caller, agent: &AgentId) -> Result<AgentRecord> {
    if !matches!(caller, Caller::Human) {
        return Err(Refusal::forbidden("only the person stops an agent").into());
    }
    let record = one(db, agent)?;
    check_stops(&record)?;
    Ok(record)
}

pub(crate) fn may_close(db: &Connection, record: &AgentRecord) -> Result<()> {
    let Person::Foreman { floor_id, .. } = &record.person else {
        return Ok(());
    };
    let open: u32 = db
        .prepare_cached("SELECT COUNT(*) FROM jobs WHERE floor_id = ?1 AND closed_at IS NULL")?
        .query_row([floor_id.as_str()], |r| r.get(0))?;
    Ok(check_floor_may_close(open)?)
}
