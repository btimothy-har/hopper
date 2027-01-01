//! Blueprints. Every change loads the whole blueprint, lets `hopper-domain` make the next one, writes that, and tells
//! whoever could not know.

use crate::worksites::INACTIVE;
use crate::{
    CopyRecord, Result, Run, Store, StoreError, agents, changes, fleet, news, people, stored,
    unreadable, worksites,
};
use hopper_domain::blueprints::{
    self as rules, Account, Change, Files, ItemAnswer, ItemId, Mover, NewStep, Outcome, Stage,
    Used, Verdict,
};
use hopper_domain::deliveries::News;
use hopper_domain::tickets::TicketNumber;
use hopper_domain::{AgentId, Caller, JobId, Refusal, WorksiteKey};
use hopper_protocol::{ActOnBlueprint, Blueprint, ChangeBody, Person};
use rusqlite::{Connection, OptionalExtension, Params, Transaction, params};

/// A blueprint with what the store keeps beside it.
pub(crate) struct Row {
    pub blueprint: Blueprint,
    operator: AgentId,
    start_tree: String,
    step_tree: String,
    end_tree: Option<String>,
    seen_tree: Option<String>,
}

/// What became of a step that was handed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandedIn {
    pub blueprint: Blueprint,
    /// This call handed it in. Otherwise an earlier one did, and nothing changed.
    pub is_new: bool,
}

/// How an operator hears of what became of its step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// Here, by a post.
    ByPost,
    /// By the server, which answers this call that waits for it. It is owed until `settle_answer`.
    ByCall(String),
}

/// A check that the server has to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueCheck {
    pub blueprint: Blueprint,
    /// Its number, to come back with.
    pub check: u32,
    /// The files when the step began.
    pub step_tree: String,
    /// What the whole change of the blueprint is measured from.
    pub start_tree: String,
    /// The files that are to be checked.
    pub end_tree: String,
    pub copy: CopyRecord,
}

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<Row>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT p.id, p.body, p.step_tree, p.created_at, p.updated_at, d.worksite, a.id, p.seen_tree,
                p.start_tree, p.end_tree
         FROM blueprints p JOIN jobs b ON b.id = p.job_id JOIN floors d ON d.id = b.floor_id
         JOIN agents a ON a.job_id = b.id {which}"
    ))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(r) = rows.next()? {
        let (body, worksite, agent): (String, String, String) = (r.get(1)?, r.get(5)?, r.get(6)?);
        let operator = stored::agent_id(&agent)?;
        found.push(Row {
            blueprint: Blueprint {
                id: r.get(0)?,
                worksite: stored::worksite_key(&worksite)?,
                operator: people::find(db, &operator)?.ok_or_else(|| unreadable("an agent"))?,
                blueprint: serde_json::from_str(&body).map_err(|_| unreadable("a blueprint"))?,
                created_at: r.get(3)?,
                updated_at: r.get(4)?,
            },
            operator,
            step_tree: r.get(2)?,
            seen_tree: r.get(7)?,
            start_tree: r.get(8)?,
            end_tree: r.get(9)?,
        });
    }
    Ok(found)
}

fn load(db: &Connection, id: i64) -> Result<Row> {
    select(db, "WHERE p.id = ?1", [id])?
        .pop()
        .ok_or_else(|| Refusal::not_found("there is no such blueprint").into())
}

/// The blueprint of a job that is not over.
pub(crate) fn open_of(db: &Connection, job: &JobId) -> Result<Option<Row>> {
    let open = "WHERE p.job_id = ?1 AND p.stage IN ('working', 'checking', 'held')";
    Ok(select(db, open, [job.as_str()])?.pop())
}

/// The step of a job's blueprint that is being checked, counted from 1.
pub(crate) fn checking_of(db: &Connection, job: &JobId) -> Result<Option<usize>> {
    let checking = "WHERE p.job_id = ?1 AND p.stage = 'checking'";
    let row = select(db, checking, [job.as_str()])?.pop();
    let step = row.and_then(|row| row.blueprint.blueprint.open_step());
    Ok(step.map(|step| step + 1))
}

/// The newest blueprint of a job that is over, or 0.
pub(crate) fn newest_over(db: &Connection, job: &JobId) -> Result<i64> {
    Ok(db
        .prepare_cached(
            "SELECT COALESCE(MAX(id), 0) FROM blueprints WHERE job_id = ?1 AND stage IN ('finished', 'stopped')",
        )?
        .query_row([job.as_str()], |r| r.get(0))?)
}

/// Whether a job filed a blueprint for this ticket after the one with that number.
pub(crate) fn filed_since(
    db: &Connection,
    job: &JobId,
    ticket: TicketNumber,
    after: i64,
) -> Result<bool> {
    Ok(db
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM blueprints b JOIN json_each(b.body, '$.tickets') t
                 WHERE b.job_id = ?1 AND b.id > ?2 AND t.value = ?3)",
        )?
        .query_row(params![job.as_str(), after, ticket.0], |r| r.get(0))?)
}

fn own_job(caller: &Caller) -> Result<&JobId> {
    let job = caller.job();
    Ok(job.ok_or_else(|| Refusal::forbidden("only an Operator has a blueprint"))?)
}

/// The caller's own blueprint that is not over.
fn own(db: &Connection, caller: &Caller) -> Result<Row> {
    open_of(db, own_job(caller)?)?.ok_or_else(has_none)
}

/// The caller's own blueprint that it filed last, over or not. A job has one open at a time, so no older one is.
fn own_newest(db: &Connection, caller: &Caller) -> Result<Row> {
    let newest = "WHERE p.job_id = ?1 ORDER BY p.id DESC LIMIT 1";
    let mut found = select(db, newest, [own_job(caller)?.as_str()])?;
    found.pop().ok_or_else(has_none)
}

fn has_none() -> StoreError {
    Refusal::conflict("you have no open blueprint: file one with file_blueprint").into()
}

fn person(blueprint: &Blueprint) -> Result<(&str, &JobId, &hopper_domain::FloorId)> {
    match &blueprint.operator {
        Person::Operator { job, floor_id, .. } => Ok((&job.name, &job.id, floor_id)),
        _ => Err(unreadable("a blueprint")),
    }
}

fn stage(blueprint: &rules::Blueprint) -> &'static str {
    match blueprint.stage {
        Stage::Working => "working",
        Stage::Checking { .. } => "checking",
        Stage::Held { .. } => "held",
        Stage::Finished => "finished",
        Stage::Stopped { .. } => "stopped",
    }
}

fn written(blueprint: &rules::Blueprint) -> Result<String> {
    serde_json::to_string(blueprint).map_err(|_| unreadable("a blueprint"))
}

fn announce(
    tx: &Transaction<'_>,
    worksite: &WorksiteKey,
    blueprint_id: i64,
    now: i64,
) -> Result<()> {
    changes::record(
        tx,
        now,
        worksite,
        &ChangeBody::BlueprintChanged { blueprint_id },
    )
}

/// Writes the next blueprint. `tree` is how the files are now, and what the next step is measured from when one begins.
fn store(
    tx: &Transaction<'_>,
    row: &Row,
    next: &rules::Blueprint,
    tree: &str,
    now: i64,
) -> Result<()> {
    let begins = next.open_step() != row.blueprint.blueprint.open_step();
    let step = if begins { tree } else { &row.step_tree };
    let sent = matches!(next.stage, Stage::Checking { .. });
    let end = if sent {
        Some(tree)
    } else {
        row.end_tree.as_deref()
    };
    tx.prepare_cached(
        "UPDATE blueprints SET stage = ?2, body = ?3, step_tree = ?4, end_tree = ?5, updated_at = ?6
         WHERE id = ?1",
    )?
    .execute(params![
        row.blueprint.id,
        stage(next),
        written(next)?,
        step,
        end,
        now
    ])?;
    // An agent says which of its steps is being checked.
    let was_sent = matches!(row.blueprint.blueprint.stage, Stage::Checking { .. });
    if sent != was_sent {
        agents::changed(tx, &row.operator, now)?;
    }
    announce(tx, &row.blueprint.worksite, row.blueprint.id, now)
}

fn tell(tx: &Transaction<'_>, operator: &AgentId, text: &str, how: Told, now: i64) -> Result<()> {
    match how {
        Told::ByPost => news::tell(tx, operator, News::Blueprint, text, now),
        Told::ByCall(call) => {
            let owe =
                "INSERT OR REPLACE INTO owed_answers (agent_id, call, text) VALUES (?1, ?2, ?3)";
            tx.execute(owe, params![operator.as_str(), call, text])?;
            Ok(())
        }
    }
}

fn go_on(
    tx: &Transaction<'_>,
    row: &Row,
    next: &rules::Blueprint,
    (by, text): (Mover<'_>, &str),
    tree: &str,
    how: Told,
    now: i64,
) -> Result<Blueprint> {
    store(tx, row, next, tree, now)?;
    let (job, ..) = person(&row.blueprint)?;
    let told = rules::notices(&row.blueprint.blueprint, next, by, job, text);
    if let Some(text) = told.operator {
        tell(tx, &row.operator, &text, how, now)?;
    }
    if let Some(text) = told.foreman
        && let Some(over) = fleet::foreman_over(tx, &row.operator)?
    {
        news::tell(tx, &over, News::Blueprint, &text, now)?;
    }
    Ok(load(tx, row.blueprint.id)?.blueprint)
}

/// A blueprint ends with its job. Its operator is gone, so nobody is told.
pub(crate) fn stop_with_job(tx: &Transaction<'_>, job: &JobId, now: i64) -> Result<()> {
    if let Some(row) = open_of(tx, job)? {
        let next = rules::stop(&row.blueprint.blueprint, "The Job was closed", now)?;
        store(tx, &row, &next, &row.step_tree, now)?;
    }
    Ok(())
}

impl Store {
    /// Files the caller's blueprint for tickets that it holds. `tree` is how its files are now, and `base` the commit
    /// that its branch started from. The whole change of a job's first blueprint is measured from there, so that work
    /// done before the blueprint is seen too. A later blueprint goes on from what the checker of the last one saw.
    pub fn file_blueprint(
        &self,
        caller: &Caller,
        (goals, tickets, steps): (&[String], &[TicketNumber], &[NewStep]),
        (tree, base): (&str, &str),
        now: i64,
    ) -> Result<Blueprint> {
        let job = own_job(caller)?;
        self.write(|tx| {
            if open_of(tx, job)?.is_some() {
                return Err(Refusal::conflict(
                    "you have a blueprint already: change it with change_blueprint, or ask your Foreman to stop it",
                )
                .into());
            }
            let operator = fleet::operator_of(tx, job)?;
            let record = agents::one(tx, &operator)?;
            let held: Vec<TicketNumber> = record.holds.iter().map(|held| held.number).collect();
            let blueprint = rules::file(goals, tickets, steps, &held)?;
            // A stopped blueprint may have left work that nobody checked, so the next one starts where it did.
            let last: Option<String> = tx
                .query_row(
                    "SELECT iif(stage = 'finished', coalesce(seen_tree, start_tree), start_tree)
                     FROM blueprints WHERE job_id = ?1 ORDER BY id DESC LIMIT 1",
                    [job.as_str()],
                    |r| r.get(0),
                )
                .optional()?;
            let start = last.as_deref().unwrap_or(base);
            tx.execute(
                "INSERT INTO blueprints (job_id, stage, body, start_tree, step_tree, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![job.as_str(), stage(&blueprint), written(&blueprint)?, start, tree, now],
            )?;
            let id = tx.last_insert_rowid();
            announce(tx, &record.worksite, id, now)?;
            Ok(load(tx, id)?.blueprint)
        })
    }

    pub fn answer_blueprint_items(
        &self,
        caller: &Caller,
        answers: &[(ItemId, ItemAnswer, String)],
        now: i64,
    ) -> Result<Blueprint> {
        self.write(|tx| {
            let row = own(tx, caller)?;
            let next = rules::answer_items(&row.blueprint.blueprint, answers)?;
            go_on(
                tx,
                &row,
                &next,
                (Mover::Operator, ""),
                &row.step_tree,
                Told::ByPost,
                now,
            )
        })
    }

    /// Hands in a step of the caller's newest blueprint, by its number from 1. When that is new and the blueprint is
    /// `checking` after it, the server has a check to run.
    pub fn end_blueprint_step(
        &self,
        caller: &Caller,
        (step, result): (usize, &str),
        tree: &str,
        now: i64,
    ) -> Result<HandedIn> {
        self.write(|tx| {
            let row = own_newest(tx, caller)?;
            let files = if row.seen_tree.as_deref() == Some(tree) {
                Files::Seen
            } else {
                Files::Unseen
            };
            match rules::hand_in(&row.blueprint.blueprint, step, result, files)? {
                rules::HandedIn::Now(next) => Ok(HandedIn {
                    blueprint: go_on(
                        tx,
                        &row,
                        &next,
                        (Mover::Operator, ""),
                        tree,
                        Told::ByPost,
                        now,
                    )?,
                    is_new: true,
                }),
                rules::HandedIn::Before => Ok(HandedIn {
                    blueprint: row.blueprint,
                    is_new: false,
                }),
            }
        })
    }

    pub fn change_blueprint(
        &self,
        caller: &Caller,
        wanted: &Change,
        now: i64,
    ) -> Result<Blueprint> {
        self.write(|tx| {
            let row = own(tx, caller)?;
            let next = rules::change(&row.blueprint.blueprint, wanted)?;
            go_on(
                tx,
                &row,
                &next,
                (Mover::Operator, ""),
                &row.step_tree,
                Told::ByPost,
                now,
            )
        })
    }

    /// Answers a hold, or stops the blueprint. `tree` is how the files are now, for the step that may begin with it.
    /// `how` is for a stop: no call waits while a blueprint is held.
    pub fn act_on_blueprint(
        &self,
        caller: &Caller,
        id: i64,
        wanted: &ActOnBlueprint,
        tree: &str,
        how: Told,
        now: i64,
    ) -> Result<Blueprint> {
        self.write(|tx| {
            let row = load(tx, id)?;
            let (_, _, floor) = person(&row.blueprint)?;
            let judge = rules::check_judges(caller, floor)?;
            let before = &row.blueprint.blueprint;
            let (hold, verdict, text) = match wanted {
                ActOnBlueprint::Continue { hold, text } => (*hold, Verdict::Continue, text),
                ActOnBlueprint::Approve { hold, text } => (*hold, Verdict::Approve, text),
                ActOnBlueprint::Refuse { hold, text } => (*hold, Verdict::Refuse, text),
                ActOnBlueprint::Stop { text } => {
                    let next = rules::stop(before, text, now)?;
                    store(tx, &row, &next, tree, now)?;
                    let notice = rules::stop_notice(judge, text.trim());
                    tell(tx, &row.operator, &notice, how, now)?;
                    return Ok(load(tx, id)?.blueprint);
                }
            };
            let next = rules::answer_hold(before, judge, hold, verdict, text)?;
            let by = (Mover::Judge(judge, verdict), text.trim());
            go_on(tx, &row, &next, by, tree, Told::ByPost, now)
        })
    }

    /// Keeps that a run of a check begins now, and how long it may take. False when the blueprint does not wait for the
    /// check any more.
    pub fn blueprint_check_begins(
        &self,
        id: i64,
        check: u32,
        limit_ms: i64,
        now: i64,
    ) -> Result<bool> {
        self.write(|tx| {
            let row = load(tx, id)?;
            let Some(next) = rules::begin(&row.blueprint.blueprint, check, limit_ms, now) else {
                return Ok(false);
            };
            // Neither the stage nor the files that are being checked change.
            tx.prepare_cached("UPDATE blueprints SET body = ?2, updated_at = ?3 WHERE id = ?1")?
                .execute(params![id, written(&next)?, now])?;
            announce(tx, &row.blueprint.worksite, id, now)?;
            Ok(true)
        })
    }

    /// Takes what came of a check that the server ran. `None` when the blueprint does not wait for it any more. What
    /// its time went on is told to a foreman that has to judge it, and is not kept.
    pub fn blueprint_checked(
        &self,
        id: i64,
        check: u32,
        (outcome, used, account): (&Outcome, &[Used], Option<&Account>),
        tree: &str,
        how: Told,
        now: i64,
    ) -> Result<Option<Blueprint>> {
        self.write(|tx| {
            let row = load(tx, id)?;
            let Some(next) = rules::look(&row.blueprint.blueprint, check, outcome, used, tree, now)
            else {
                return Ok(None);
            };
            if matches!(outcome, Outcome::Reported(_)) {
                tx.prepare_cached("UPDATE blueprints SET seen_tree = ?2 WHERE id = ?1")?
                    .execute(params![id, tree])?;
            }
            go_on(
                tx,
                &row,
                &next,
                (Mover::Checker(account), ""),
                tree,
                how,
                now,
            )
            .map(Some)
        })
    }

    /// The answer to a call is owed no more. One that its operator has not read is posted, once. Nobody reads what a
    /// closed one is told.
    pub fn settle_answer(
        &self,
        operator: &AgentId,
        call: &str,
        is_read: bool,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| {
            let settle =
                "DELETE FROM owed_answers WHERE agent_id = ?1 AND call = ?2 RETURNING text";
            let owed = tx
                .query_row(settle, params![operator.as_str(), call], |r| r.get(0))
                .optional()?;
            let owed: Option<String> = owed;
            let Some(text) = owed.filter(|_| !is_read) else {
                return Ok(());
            };
            match agents::one(tx, operator)?.run {
                Run::Closed { .. } => Ok(()),
                Run::Preparing | Run::Running { .. } | Run::Ended { .. } | Run::Stopped { .. } => {
                    news::tell(tx, operator, News::Blueprint, &text, now)
                }
            }
        })
    }

    /// The calls whose answers the last server did not settle, with the operators that made them.
    pub fn owed_answers(&self) -> Result<Vec<(AgentId, String)>> {
        self.read(|db| {
            let mut owed = db.prepare("SELECT agent_id, call FROM owed_answers ORDER BY rowid")?;
            let rows = owed.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get(1)?)))?;
            rows.map(|row| {
                let (agent, call) = row?;
                Ok((stored::agent_id(&agent)?, call))
            })
            .collect()
        })
    }

    /// The check a blueprint waits for, if it waits for one.
    pub fn due_check(&self, id: i64) -> Result<Option<DueCheck>> {
        self.read(|db| due(db, load(db, id)?))
    }

    /// Every check that blueprints wait for, for a server that has just started.
    pub fn due_checks(&self) -> Result<Vec<DueCheck>> {
        self.read(|db| {
            let waiting = select(db, "WHERE p.stage = 'checking' ORDER BY p.id", [])?;
            let due = waiting.into_iter().map(|row| due(db, row));
            due.filter_map(Result::transpose).collect()
        })
    }

    pub fn blueprint(&self, caller: &Caller, id: i64) -> Result<Blueprint> {
        self.read(|db| {
            let row = load(db, id)?;
            let (_, job, floor) = person(&row.blueprint)?;
            rules::check_reads(caller, job, floor)?;
            Ok(row.blueprint)
        })
    }

    /// The newest blueprint of an operator, over or not.
    pub fn blueprint_of(&self, caller: &Caller, operator: &AgentId) -> Result<Blueprint> {
        let newest = "WHERE a.id = ?1 ORDER BY p.id DESC LIMIT 1";
        let found = self.read(|db| Ok(select(db, newest, [operator.as_str()])?.pop()))?;
        match found {
            Some(row) => self.blueprint(caller, row.blueprint.id),
            None => Err(Refusal::not_found("that Job has filed no blueprint").into()),
        }
    }

    /// Those that are not over, the newest first, and then the others when `over` asks for them.
    pub fn blueprints(
        &self,
        worksite: Option<&WorksiteKey>,
        operator: Option<&AgentId>,
        over: bool,
    ) -> Result<Vec<Blueprint>> {
        self.read(|db| {
            if let Some(worksite) = worksite {
                worksites::check_exists(db, worksite)?;
            }
            let found = select(
                db,
                &format!("WHERE (?1 IS NULL AND (?2 IS NOT NULL OR d.worksite NOT IN {INACTIVE}) OR d.worksite = ?1)
                   AND (?2 IS NULL OR a.id = ?2)
                   AND (?3 OR p.stage NOT IN ('finished', 'stopped'))
                 ORDER BY p.stage IN ('finished', 'stopped'), p.id DESC"),
                params![
                    worksite.map(WorksiteKey::as_str),
                    operator.map(AgentId::as_str),
                    over
                ],
            )?;
            Ok(found.into_iter().map(|row| row.blueprint).collect())
        })
    }
}

fn due(db: &Connection, row: Row) -> Result<Option<DueCheck>> {
    let Stage::Checking { check } = row.blueprint.blueprint.stage else {
        return Ok(None);
    };
    // It waits until its worksite is active again.
    if worksites::is_inactive(db, row.blueprint.worksite.as_str())? {
        return Ok(None);
    }
    let copy = agents::one(db, &row.operator)?.copy;
    Ok(Some(DueCheck {
        check,
        copy: copy.ok_or_else(|| unreadable("a job without a working copy"))?,
        start_tree: row.start_tree,
        end_tree: row
            .end_tree
            .ok_or_else(|| unreadable("a check without files"))?,
        step_tree: row.step_tree,
        blueprint: row.blueprint,
    }))
}
