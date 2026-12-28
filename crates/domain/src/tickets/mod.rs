//! Tickets: what each state means and who may change it.
//!
//! A ticket's conversation is not here. Talking is a post in that conversation, and only an [`Action`] changes a
//! ticket. A note that was also an update could claim a ticket for whoever wrote it, if the ticket moved just before.

mod assignment;
mod filing;
mod first_message;
mod labels;
mod moves;
mod queue;
mod release;
mod ticket;

pub use assignment::{
    AssignOutcome, AssignRequest, Assigned, JobFacts, MAX_ASSIGNMENT_TEXT, Seen, Undo, Undone,
    Withdrawn, assign, assignment_text, undo_assignment, withdraw_assignment,
};
pub use filing::{
    DEFAULT_LIST, Family, MAX_BODY, MAX_LIST, MAX_TITLE, NewTicket, body, check_new_parent,
    check_worksite, list_limit, may_edit, parent_for_new, title, waits_for,
};
pub use first_message::{BlueprintChoice, FirstMessage, HandIn, limits};
pub use labels::{LabelColour, MAX_LABEL, MAX_LABELS, label, labels};
pub use moves::{
    Action, BlueprintDuty, Change, Decision, Facts, MAX_LINK, MAX_TEXT, decide, link, text,
};
pub use queue::{QueueMove, arrange};
pub use release::release_at_session_end;
pub(crate) use ticket::words;
pub use ticket::{
    Assignment, CloseReason, Hold, LinkKind, Standing, Ticket, TicketNumber, TicketState,
    UpdateKind,
};
