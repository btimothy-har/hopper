use super::{Assignment, Standing, Ticket, TicketNumber, moves::check_same_floor};
use crate::{AgentId, Caller, FloorId, Holder, JobId, Refusal, text as length};

pub const MAX_ASSIGNMENT_TEXT: usize = 2000;

/// The job a ticket is being assigned to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobFacts {
    pub id: JobId,
    pub floor: FloorId,
    pub open: bool,
    /// Whether its floor works in the ticket's worksite. An operator cannot reach a ticket anywhere else.
    pub in_worksite: bool,
}

/// Who the caller saw holding the ticket when it decided to assign it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    Human,
    Foreman(AgentId),
    Operator(JobId),
}

impl Seen {
    fn is(&self, holder: &Holder) -> bool {
        match (self, holder) {
            (Self::Human, Holder::Human) => true,
            (Self::Foreman(seen), Holder::Foreman { agent, .. }) => seen == agent,
            (Self::Operator(seen), Holder::Operator { job, .. }) => seen == job,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignRequest<'a> {
    pub job: &'a JobFacts,
    pub seen_holder: Option<&'a Seen>,
    /// When an earlier assignment to this job was withdrawn, if it was.
    pub withdrawn_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignOutcome {
    /// Someone the caller did not know about holds the ticket now. Nothing is written, so it can look again.
    HolderChanged,
    Assigned(Assigned),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assigned {
    pub assignment: Assignment,
    pub undo: Undo,
}

/// What it takes to undo one assignment whose job could not be told about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undo {
    pub serial: u32,
    pub previous: Option<Assignment>,
    pub withdrawn_at: Option<i64>,
}

/// Decides an assignment. It does not move the ticket: the job still has to claim it.
pub fn assign(
    ticket: &Ticket,
    caller: &Caller,
    request: AssignRequest<'_>,
) -> Result<AssignOutcome, Refusal> {
    let number = ticket.number;
    check_may_assign(caller)?;
    if let Standing::Closed(_) = ticket.standing {
        return Err(Refusal::conflict(format!("ticket {number} is closed")));
    }
    let job = request.job;
    if !job.open {
        return Err(Refusal::conflict(format!("Job {} is closed", job.id)));
    }
    if !job.in_worksite {
        return Err(Refusal::invalid(format!(
            "Job {} works in another worksite than ticket {number}",
            job.id
        )));
    }
    if caller.floor().is_some_and(|floor| *floor != job.floor) {
        return Err(Refusal::forbidden(
            "a Foreman may assign tickets only to its own Jobs",
        ));
    }
    check_same_floor(ticket, caller)?;
    if ticket.standing == Standing::New {
        return Err(Refusal::conflict(format!(
            "ticket {number} is new: promote it first"
        )));
    }
    if let Some(hold) = ticket.standing.hold() {
        let known = request
            .seen_holder
            .is_some_and(|seen| seen.is(&hold.holder));
        if !known && hold.holder.job() != Some(&job.id) {
            return Ok(AssignOutcome::HolderChanged);
        }
    }
    let serial = ticket.assignments_made + 1;
    Ok(AssignOutcome::Assigned(Assigned {
        assignment: Assignment {
            job: job.id.clone(),
            serial,
        },
        undo: Undo {
            serial,
            previous: ticket.assignment.clone(),
            withdrawn_at: request.withdrawn_at,
        },
    }))
}

/// The ticket's assignment and the job's withdrawal after an undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    pub assignment: Option<Assignment>,
    /// The withdrawal to put back for the job that was assigned.
    pub withdrawn_at: Option<i64>,
}

/// Puts back what an assignment replaced, unless the ticket has been claimed or assigned again since.
///
/// The ticket's last change time would not do. Promoting any other ticket changes that too, so the undo would be
/// skipped and the ticket would stay assigned to a job that never heard of it.
pub fn undo_assignment(ticket: &Ticket, undo: &Undo) -> Option<Undone> {
    let current = ticket.assignment.as_ref()?;
    (current.serial == undo.serial).then(|| Undone {
        assignment: undo.previous.clone(),
        withdrawn_at: undo.withdrawn_at,
    })
}

/// The job whose assignment ends. Until it is assigned again it may not claim the ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Withdrawn {
    pub ticket: TicketNumber,
    pub job: JobId,
}

/// `None` when the ticket is not assigned.
pub fn withdraw_assignment(ticket: &Ticket, caller: &Caller) -> Result<Option<Withdrawn>, Refusal> {
    check_may_assign(caller)?;
    check_same_floor(ticket, caller)?;
    Ok(ticket.assignment.as_ref().map(|assignment| Withdrawn {
        ticket: ticket.number,
        job: assignment.job.clone(),
    }))
}

/// What to tell the job, trimmed. Blank counts as nothing to say.
pub fn assignment_text(raw: Option<&str>) -> Result<Option<String>, Refusal> {
    let text = length::at_most(raw.unwrap_or_default(), MAX_ASSIGNMENT_TEXT, || {
        format!("an assignment has a text of at most {MAX_ASSIGNMENT_TEXT} characters")
    })?;
    Ok((!text.is_empty()).then_some(text))
}

fn check_may_assign(caller: &Caller) -> Result<(), Refusal> {
    if caller.runs_the_board() {
        Ok(())
    } else {
        Err(Refusal::forbidden("an Operator may not assign tickets"))
    }
}
