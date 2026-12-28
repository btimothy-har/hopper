use super::{CloseReason, Hold, QueueMove, Standing, Ticket, TicketNumber, UpdateKind};
use crate::{Caller, Holder, Refusal, text as length};

pub const MAX_TEXT: usize = 8000;
pub const MAX_LINK: usize = 300;

/// What a caller asks to do to a ticket. It names the act and never the state the caller believes the ticket is in,
/// so a request that arrives late is refused instead of being read as something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// New to ready, at `rank` in the queue or at the top.
    Promote {
        rank: Option<u32>,
    },
    /// Move a ready ticket within the queue.
    Rerank {
        rank: u32,
    },
    /// Take a ready ticket, take over one assigned to this job, or pick a blocked one up again.
    Claim,
    /// Stop on a held ticket and say what it waits for.
    Block,
    /// Report a held ticket finished.
    Finish,
    /// Let go of a held ticket, back to where it stood in the queue or to `rank`.
    Release {
        rank: Option<u32>,
    },
    /// Send a finished ticket back to the queue.
    Return {
        rank: Option<u32>,
    },
    Close {
        reason: CloseReason,
    },
}

/// How a ticket stands with a blueprint of the caller's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BlueprintDuty {
    /// Nobody said whether it needs one, and it has none.
    #[default]
    Unsaid,
    NotNeeded,
    /// It needs one, and none was filed since the ticket was assigned.
    Owed,
    /// It has one that is not over.
    Open,
    /// It had the one that it needs.
    Over,
}

/// Facts the store reads in the same transaction as the ticket.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    /// Tickets under this one that are not closed, in number order.
    pub open_children: Vec<TicketNumber>,
    /// Whether an assignment to the caller's job was withdrawn and not made again.
    pub withdrawn_from_caller: bool,
    pub blueprint: BlueprintDuty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// The caller already has what it asked for. Nothing is written.
    Unchanged,
    Change(Change),
}

/// The ticket as it stands afterwards. The store writes these values as they are and decides nothing itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: UpdateKind,
    pub standing: Standing,
    pub keeps_assignment: bool,
    pub queue: QueueMove,
}

/// The words that go with an action, trimmed. They may be empty only where [`decide`] says so.
pub fn text(raw: &str) -> Result<String, Refusal> {
    length::at_most(raw, MAX_TEXT, || {
        format!("a ticket update has a text of at most {MAX_TEXT} characters")
    })
}

/// A branch or pull request to record with an action. Blank counts as absent.
pub fn link(raw: Option<&str>) -> Result<Option<String>, Refusal> {
    match raw.map(str::trim) {
        None | Some("") => Ok(None),
        Some(value) => length::one_line(value, MAX_LINK, || {
            format!("a branch or pull request is one line of at most {MAX_LINK} characters")
        })
        .map(Some),
    }
}

/// Decides what `action` does to `ticket`. `text` has been through [`text`]; `now` is in milliseconds.
pub fn decide(
    ticket: &Ticket,
    facts: &Facts,
    caller: &Caller,
    action: Action,
    text: &str,
    now: i64,
) -> Result<Decision, Refusal> {
    let number = ticket.number;
    if let Standing::Closed(_) = ticket.standing {
        return Err(Refusal::conflict(format!("ticket {number} is closed")));
    }
    check_same_floor(ticket, caller)?;

    let (change, needs_text) = match action {
        Action::Promote { rank } => (promote(ticket, caller, rank)?, false),
        Action::Rerank { rank } => (rerank(ticket, caller, rank)?, false),
        Action::Claim => match claim(ticket, facts, caller, now)? {
            Some(change) => (change, false),
            // Saying something while already holding the ticket is a post, so refuse it rather than drop the words.
            None if text.is_empty() => return Ok(Decision::Unchanged),
            None => {
                return Err(Refusal::conflict(format!(
                    "you hold ticket {number} already: post in its conversation instead. To link a \
                     branch or a pull request, claim it again without a text"
                )));
            }
        },
        Action::Block => {
            let hold = own_hold(ticket, caller)?;
            (
                Change {
                    kind: UpdateKind::Block,
                    standing: Standing::Blocked(hold.clone()),
                    keeps_assignment: true,
                    queue: QueueMove::Stay,
                },
                true,
            )
        }
        Action::Finish => {
            own_hold(ticket, caller)?;
            match facts.blueprint {
                BlueprintDuty::Open => {
                    return Err(Refusal::conflict(format!(
                        "ticket {number} belongs to your blueprint, which is not finished: end its steps first, or \
                         ask your Foreman to stop it"
                    )));
                }
                BlueprintDuty::Owed => {
                    return Err(Refusal::conflict(format!(
                        "ticket {number} needs a blueprint, and you filed none for it: file one with file_blueprint \
                         and have its steps checked, or ask your Foreman to assign the ticket again without one"
                    )));
                }
                BlueprintDuty::Unsaid | BlueprintDuty::NotNeeded | BlueprintDuty::Over => {}
            }
            (
                Change {
                    kind: UpdateKind::Done,
                    standing: Standing::Done,
                    keeps_assignment: false,
                    queue: QueueMove::Stay,
                },
                true,
            )
        }
        Action::Release { rank } => {
            own_hold(ticket, caller)?;
            (
                back_to_ready(UpdateKind::Release, checked_rank(rank)?),
                true,
            )
        }
        Action::Return { rank } => {
            if ticket.standing != Standing::Done {
                return Err(wrong_state(ticket, "only a done ticket can be returned"));
            }
            if !caller.runs_the_board() {
                return Err(Refusal::forbidden(
                    "only a Foreman or the person may return a ticket to the queue",
                ));
            }
            (
                back_to_ready(UpdateKind::Return, checked_rank(rank)?),
                false,
            )
        }
        Action::Close { reason } => (close(ticket, facts, caller, reason)?, false),
    };
    if needs_text && text.is_empty() {
        return Err(Refusal::invalid(format!(
            "this update needs a text of 1 to {MAX_TEXT} characters"
        )));
    }
    Ok(Decision::Change(change))
}

/// A floor never touches a ticket that another floor's agent holds. The person may.
pub(super) fn check_same_floor(ticket: &Ticket, caller: &Caller) -> Result<(), Refusal> {
    let held_from = ticket.standing.hold().and_then(|hold| hold.holder.floor());
    match (caller.floor(), held_from) {
        (Some(own), Some(other)) if own != other => Err(Refusal::forbidden(format!(
            "ticket {} is held by another Foreman or one of its Jobs: ask for it in a post on the ticket",
            ticket.number
        ))),
        _ => Ok(()),
    }
}

fn wrong_state(ticket: &Ticket, rule: &str) -> Refusal {
    let (number, state) = (ticket.number, ticket.standing.state());
    Refusal::conflict(format!("ticket {number} is {state}: {rule}"))
}

/// What the caller can do instead. A caller that holds the ticket is never refused with this.
fn held_by(ticket: &Ticket, holder: &Holder, caller: &Caller) -> Refusal {
    const OF_A_JOB: &str =
        "assign the ticket to another Job, or close that Job, which releases all that it holds";
    let next = match (holder, caller) {
        (Holder::Operator { .. }, Caller::Human) => format!(": ask it to release it, {OF_A_JOB}"),
        (Holder::Operator { .. }, Caller::Foreman { .. }) => {
            format!(": read_ticket says which. Ask it to release it, {OF_A_JOB}")
        }
        (Holder::Operator { .. }, Caller::Operator { .. }) => {
            ": read_ticket says which. Ask it to release it, in a post on the ticket".to_owned()
        }
        (Holder::Foreman { .. }, Caller::Human) => {
            ": ask the Foreman to release it, or assign the ticket to a Job".to_owned()
        }
        (Holder::Foreman { .. }, _) => {
            ": ask the Foreman to release it, in a post on the ticket".to_owned()
        }
        (Holder::Human, _) => ": ask them to release it, in a post on the ticket".to_owned(),
    };
    let (number, who) = (ticket.number, holder.describe());
    Refusal::conflict(format!("ticket {number} is held by {who}{next}"))
}

pub(super) fn checked_rank(rank: Option<u32>) -> Result<Option<u32>, Refusal> {
    match rank {
        Some(0) => Err(Refusal::invalid("a rank starts at 1")),
        other => Ok(other),
    }
}

fn own_hold<'t>(ticket: &'t Ticket, caller: &Caller) -> Result<&'t Hold, Refusal> {
    match ticket.standing.hold() {
        None => Err(wrong_state(ticket, "claim it first")),
        Some(hold) if hold.holder.is(caller) => Ok(hold),
        Some(hold) => Err(held_by(ticket, &hold.holder, caller)),
    }
}

fn back_to_ready(kind: UpdateKind, rank: Option<u32>) -> Change {
    Change {
        kind,
        standing: Standing::Ready,
        keeps_assignment: false,
        queue: rank.map_or(QueueMove::GoBack, QueueMove::EnterAt),
    }
}

fn promote(ticket: &Ticket, caller: &Caller, rank: Option<u32>) -> Result<Change, Refusal> {
    if !caller.runs_the_board() {
        return Err(Refusal::forbidden(
            "only a Foreman or the person may promote a ticket",
        ));
    }
    if ticket.standing != Standing::New {
        return Err(wrong_state(ticket, "only a new ticket can be promoted"));
    }
    Ok(Change {
        kind: UpdateKind::Promote,
        standing: Standing::Ready,
        keeps_assignment: true,
        queue: QueueMove::EnterAt(checked_rank(rank)?.unwrap_or(1)),
    })
}

fn rerank(ticket: &Ticket, caller: &Caller, rank: u32) -> Result<Change, Refusal> {
    if !caller.runs_the_board() {
        return Err(Refusal::forbidden(
            "only a Foreman or the person may reorder the queue",
        ));
    }
    if ticket.standing != Standing::Ready {
        return Err(wrong_state(ticket, "only a ready ticket is in the queue"));
    }
    checked_rank(Some(rank))?;
    Ok(Change {
        kind: UpdateKind::Rerank,
        standing: Standing::Ready,
        keeps_assignment: true,
        queue: QueueMove::EnterAt(rank),
    })
}

/// `None` when the caller holds the ticket as claimed already.
fn claim(
    ticket: &Ticket,
    facts: &Facts,
    caller: &Caller,
    now: i64,
) -> Result<Option<Change>, Refusal> {
    let assigned_to_caller = match (&ticket.assignment, caller.job()) {
        (Some(assignment), Some(job)) => assignment.job == *job,
        _ => false,
    };
    let (kind, since, queue) = match &ticket.standing {
        Standing::New => return Err(wrong_state(ticket, "promote it first")),
        Standing::Ready => (UpdateKind::Claim, now, QueueMove::Leave),
        Standing::Claimed(hold) if hold.holder.is(caller) => return Ok(None),
        Standing::Blocked(hold) if hold.holder.is(caller) => {
            // Work picked up again: no assignment is being used, so a withdrawn one does not matter.
            return Ok(Some(Change {
                kind: UpdateKind::Claim,
                standing: Standing::Claimed(Hold {
                    holder: caller.as_holder(),
                    since: hold.since,
                }),
                keeps_assignment: false,
                queue: QueueMove::Stay,
            }));
        }
        Standing::Claimed(_) | Standing::Blocked(_) if assigned_to_caller => {
            (UpdateKind::Takeover, now, QueueMove::Stay)
        }
        Standing::Claimed(hold) | Standing::Blocked(hold) => {
            return Err(held_by(ticket, &hold.holder, caller));
        }
        Standing::Done if assigned_to_caller => (UpdateKind::Claim, now, QueueMove::Stay),
        Standing::Done => return Err(wrong_state(ticket, "a Foreman must assign it first")),
        Standing::Closed(_) => unreachable!("closed tickets are refused before any action"),
    };
    if facts.withdrawn_from_caller {
        return Err(Refusal::forbidden(format!(
            "ticket {} was withdrawn from your Job",
            ticket.number
        )));
    }
    Ok(Some(Change {
        kind,
        standing: Standing::Claimed(Hold {
            holder: caller.as_holder(),
            since,
        }),
        keeps_assignment: false,
        queue,
    }))
}

fn close(
    ticket: &Ticket,
    facts: &Facts,
    caller: &Caller,
    reason: CloseReason,
) -> Result<Change, Refusal> {
    if !caller.runs_the_board() {
        return Err(Refusal::forbidden(
            "only a Foreman or the person may close a ticket",
        ));
    }
    // A foreman closes over its own jobs, but not over the person.
    if let (Caller::Foreman { .. }, Some(hold)) = (caller, ticket.standing.hold())
        && hold.holder == Holder::Human
    {
        return Err(held_by(ticket, &hold.holder, caller));
    }
    if !facts.open_children.is_empty() {
        let list: Vec<String> = facts
            .open_children
            .iter()
            .map(ToString::to_string)
            .collect();
        return Err(Refusal::conflict(format!(
            "ticket {} has open tickets under it: {}",
            ticket.number,
            list.join(", ")
        )));
    }
    Ok(Change {
        kind: UpdateKind::Close,
        standing: Standing::Closed(reason),
        keeps_assignment: false,
        queue: if ticket.standing == Standing::Ready {
            QueueMove::Leave
        } else {
            QueueMove::Stay
        },
    })
}
