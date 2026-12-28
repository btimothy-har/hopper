use super::{Row, load, read};
use crate::{
    Result, Store, blueprints, changes,
    conversations::{Audience, NewPost, find_key, key_taken},
    fleet, scratchpad, stored, unreadable, worksites,
};
use hopper_domain::conversations;
use hopper_domain::deliveries::Origin;
use hopper_domain::tickets::{
    self, AssignOutcome, AssignRequest, Assignment, FirstMessage, HandIn, JobFacts, Seen,
    TicketNumber, Undo, UpdateKind, assignment_text, check_worksite, limits, undo_assignment,
    withdraw_assignment,
};
use hopper_domain::{AgentId, Caller, JobId, Refusal, WorksiteKey};
use hopper_protocol::{AssignResponse, AssignTicket, ChangeBody, Ticket};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// What an assignment did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assigned {
    pub response: AssignResponse,
    /// Takes this one assignment back, for when the job could not be told. Absent when nothing was assigned.
    pub undo: Option<Undo>,
    /// The job had this ticket before, so it was told the note alone.
    pub sent_back: bool,
}

impl Store {
    /// Assigns a ticket to a job. What the job is told becomes a post in the ticket's conversation: the whole first
    /// message, or the note alone when it had the ticket before.
    pub fn assign_ticket(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: TicketNumber,
        wanted: &AssignTicket,
        hand_in: HandIn,
        now: i64,
    ) -> Result<Assigned> {
        check_worksite(caller, worksite)?;
        let note = assignment_text(wanted.text.as_deref())?;
        let key = wanted.key.as_deref().map(conversations::key).transpose()?;
        let seen = wanted.seen_holder.clone().map(Seen::from);
        self.write(|tx| {
            let row = load(tx, worksite, number)?;
            if let Some(key) = &key
                && let Some(used) = find_key(tx, key)?
            {
                let same = used.conversation == row.conversation
                    && used.author == caller.as_actor()
                    && used.change.is_none();
                if !same {
                    return Err(key_taken().into());
                }
                return Ok(Assigned {
                    response: AssignResponse {
                        assigned: true,
                        ticket: read::one(tx, worksite, number)?,
                    },
                    undo: None,
                    sent_back: false,
                });
            }
            let job = job(tx, &wanted.job_id, worksite)?;
            let request = AssignRequest {
                job: &job,
                seen_holder: seen.as_ref(),
                withdrawn_at: withdrawn_at(tx, &row, &job.id)?,
            };
            let assigned = match tickets::assign(&row.ticket, caller, request)? {
                AssignOutcome::HolderChanged => None,
                AssignOutcome::Assigned(assigned) => Some(assigned),
            };
            let mut sent_back = false;
            if let Some(assigned) = &assigned {
                let operator = fleet::operator_of(tx, &job.id)?;
                sent_back = had_before(tx, &row, &job.id, &operator)?;
                let words = match sent_back {
                    true => note.clone(),
                    false => {
                        let note = note.as_deref().unwrap_or_default();
                        Some(first_message(tx, &row, caller, note, wanted, hand_in)?)
                    }
                };
                set(tx, &row, Some(&assigned.assignment), now)?;
                tx.prepare_cached("UPDATE tickets SET assignments_made = ?2 WHERE id = ?1")?
                    .execute(params![row.id.0, assigned.assignment.serial])?;
                tx.prepare_cached(
                    "DELETE FROM ticket_withdrawals WHERE ticket_id = ?1 AND job_id = ?2",
                )?
                .execute(params![row.id.0, job.id.as_str()])?;
                tx.prepare_cached(
                    "INSERT OR REPLACE INTO ticket_briefings (ticket_id, job_id, blueprint, after)
                     VALUES (?1, ?2, ?3, ?4)",
                )?
                .execute(params![
                    row.id.0,
                    job.id.as_str(),
                    wanted.blueprint.map(|choice| choice.as_str()),
                    blueprints::newest_over(tx, &job.id)?
                ])?;
                if let Some(words) = &words {
                    let entry = NewPost {
                        text: words,
                        change: None,
                        key: key.as_deref(),
                        origin: Origin::Written,
                        audience: Audience {
                            addressed: Some(&operator),
                            ..Audience::default()
                        },
                    };
                    row.say(tx, &caller.as_actor(), &entry, now)?;
                }
            }
            Ok(Assigned {
                response: AssignResponse {
                    assigned: assigned.is_some(),
                    ticket: read::one(tx, worksite, number)?,
                },
                undo: assigned.map(|a| a.undo),
                sent_back,
            })
        })
    }

    /// Puts back what an assignment replaced. `false` when the ticket was claimed or assigned again since. What the
    /// job was told is a post like any other, and stays in the ticket's conversation.
    pub fn undo_assignment(
        &self,
        worksite: &WorksiteKey,
        number: TicketNumber,
        undo: &Undo,
        now: i64,
    ) -> Result<bool> {
        self.write(|tx| {
            let row = load(tx, worksite, number)?;
            let (Some(undone), Some(current)) =
                (undo_assignment(&row.ticket, undo), &row.ticket.assignment)
            else {
                return Ok(false);
            };
            set(tx, &row, undone.assignment.as_ref(), now)?;
            tx.prepare_cached("DELETE FROM ticket_briefings WHERE ticket_id = ?1 AND job_id = ?2")?
                .execute(params![row.id.0, current.job.as_str()])?;
            if let Some(at) = undone.withdrawn_at {
                withdraw(tx, &row, &current.job, at)?;
            }
            Ok(true)
        })
    }

    /// Takes the ticket's assignment back. The job may not claim it until it is assigned again.
    pub fn withdraw_assignment(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: TicketNumber,
        now: i64,
    ) -> Result<Ticket> {
        check_worksite(caller, worksite)?;
        self.write(|tx| {
            let row = load(tx, worksite, number)?;
            if let Some(withdrawn) = withdraw_assignment(&row.ticket, caller)? {
                set(tx, &row, None, now)?;
                withdraw(tx, &row, &withdrawn.job, now)?;
            }
            read::one(tx, worksite, number)
        })
    }
}

/// Whether the job was told of this ticket and then took it.
fn had_before(db: &Connection, row: &Row, job: &JobId, operator: &AgentId) -> Result<bool> {
    Ok(db
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM ticket_briefings WHERE ticket_id = ?1 AND job_id = ?2)
                AND EXISTS (SELECT 1 FROM posts
                    WHERE conversation_id = ?3 AND author_agent = ?4 AND change IN (?5, ?6))",
        )?
        .query_row(
            params![
                row.id.0,
                job.as_str(),
                row.conversation,
                operator.as_str(),
                UpdateKind::Claim.as_str(),
                UpdateKind::Takeover.as_str()
            ],
            |r| r.get(0),
        )?)
}

fn first_message(
    db: &Connection,
    row: &Row,
    from: &Caller,
    note: &str,
    wanted: &AssignTicket,
    hand_in: HandIn,
) -> Result<String> {
    let (title, branch): (String, Option<String>) = db
        .prepare_cached(
            "SELECT t.title, b.copy_branch FROM tickets t, jobs b WHERE t.id = ?1 AND b.id = ?2",
        )?
        .query_row(params![row.id.0, wanted.job_id.as_str()], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })?;
    let worksite = worksites::find(db, &row.worksite)?;
    let message = FirstMessage {
        from,
        number: row.ticket.number,
        title: &title,
        repository: &worksite.ok_or_else(|| unreadable("a worksite"))?.label,
        branch: branch.as_deref(),
        note,
        rules: &scratchpad::rules_by_number(db, &row.worksite, &wanted.rules)?,
        limits: &limits(&wanted.limits),
        blueprint: wanted.blueprint,
        hand_in,
    };
    Ok(message.text()?)
}

/// Writes who the ticket is assigned to, and announces it.
fn set(tx: &Transaction<'_>, row: &Row, to: Option<&Assignment>, now: i64) -> Result<()> {
    tx.prepare_cached(
        "UPDATE tickets SET assigned_job = ?2, assignment_serial = ?3, updated_at = ?4 WHERE id = ?1",
    )?
    .execute(params![
        row.id.0,
        to.map(|a| a.job.as_str()),
        to.map(|a| a.serial),
        now
    ])?;
    let body = ChangeBody::TicketAssigned {
        number: row.ticket.number,
        job_id: to.map(|a| a.job.clone()),
    };
    changes::record(tx, now, &row.worksite, &body)
}

fn withdraw(tx: &Transaction<'_>, row: &Row, job: &JobId, at: i64) -> Result<()> {
    tx.prepare_cached(
        "INSERT OR REPLACE INTO ticket_withdrawals (ticket_id, job_id, at) VALUES (?1, ?2, ?3)",
    )?
    .execute(params![row.id.0, job.as_str(), at])?;
    Ok(())
}

/// Takes back whatever is assigned to a job, because it closes. A closed ticket keeps what it says.
pub(crate) fn withdraw_all(tx: &Transaction<'_>, job: &JobId, now: i64) -> Result<()> {
    let assigned: Vec<(String, u32)> = tx
        .prepare_cached(
            "SELECT worksite, number FROM tickets WHERE assigned_job = ?1 AND state <> 'closed' ORDER BY id",
        )?
        .query_map([job.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (worksite, number) in assigned {
        let worksite = stored::worksite_key(&worksite)?;
        let row = load(tx, &worksite, TicketNumber(number))?;
        set(tx, &row, None, now)?;
    }
    Ok(())
}

fn job(db: &Connection, id: &JobId, worksite: &WorksiteKey) -> Result<JobFacts> {
    let (floor, open, in_worksite): (String, bool, bool) = db
        .prepare_cached(
            "SELECT d.id, b.closed_at IS NULL AND d.ended_at IS NULL, d.worksite = ?2
             FROM jobs b JOIN floors d ON d.id = b.floor_id WHERE b.id = ?1",
        )?
        .query_row(params![id.as_str(), worksite.as_str()], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?
        .ok_or_else(|| Refusal::not_found("there is no such Job"))?;
    Ok(JobFacts {
        id: id.clone(),
        floor: stored::floor_id(&floor)?,
        open,
        in_worksite,
    })
}

fn withdrawn_at(db: &Connection, row: &Row, job: &JobId) -> Result<Option<i64>> {
    Ok(db
        .prepare_cached("SELECT at FROM ticket_withdrawals WHERE ticket_id = ?1 AND job_id = ?2")?
        .query_row(params![row.id.0, job.as_str()], |r| r.get(0))
        .optional()?)
}
