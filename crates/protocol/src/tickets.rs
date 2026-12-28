use crate::{JobRef, Person};
use hopper_domain::tickets::{
    Action, BlueprintChoice, CloseReason, LabelColour, LinkKind, Seen, TicketNumber, TicketState,
};
use hopper_domain::{AgentId, JobId, WorksiteKey};
use serde::{Deserialize, Deserializer, Serialize};

/// A ticket as the board shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ticket {
    pub worksite: WorksiteKey,
    pub number: TicketNumber,
    /// Where it is talked about, and where its changes are recorded.
    pub conversation_id: i64,
    pub title: String,
    pub body: String,
    pub state: TicketState,
    /// Its place in the queue, from 1. Only a ready ticket has one.
    pub rank: Option<u32>,
    pub holder: Option<Person>,
    pub held_since: Option<i64>,
    pub assigned_to: Option<JobRef>,
    /// Who last reported it done, while it is done.
    pub done_by: Option<Person>,
    pub closed_as: Option<CloseReason>,
    pub filed_by: Person,
    pub parent: Option<TicketNumber>,
    pub children: ChildCount,
    /// The tickets it waits for that are not closed.
    pub open_waits: Vec<TicketNumber>,
    pub labels: Vec<TicketLabel>,
    /// The newest branch and pull request recorded on it.
    pub branch: Option<String>,
    pub pull: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChildCount {
    pub all: u32,
    pub closed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketLabel {
    pub name: String,
    pub colour: LabelColour,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketRef {
    pub number: TicketNumber,
    pub title: String,
    pub state: TicketState,
    pub closed_as: Option<CloseReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub kind: LinkKind,
    pub value: String,
    pub author: Person,
    pub at: i64,
}

/// A ticket with everything around it. What was said and done on it is in its conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketDetail {
    #[serde(flatten)]
    pub ticket: Ticket,
    pub parent_ticket: Option<TicketRef>,
    pub child_tickets: Vec<TicketRef>,
    pub waits_for: Vec<TicketRef>,
    /// Oldest first.
    pub links: Vec<Link>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketsResponse {
    pub tickets: Vec<Ticket>,
    /// The limit cut the list short.
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileTicket {
    pub worksite: WorksiteKey,
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub parent: Option<TicketNumber>,
    #[serde(default)]
    pub waits_for: Vec<TicketNumber>,
    #[serde(default)]
    pub labels: Vec<String>,
    /// Chosen by the sender. Filing again with the same key answers with the ticket filed the first time.
    #[serde(default)]
    pub key: Option<String>,
}

/// What to do, named. The request never says what state the sender believes the ticket is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum TicketAction {
    Promote {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rank: Option<u32>,
    },
    Rerank {
        rank: u32,
    },
    Claim,
    Block,
    Finish,
    Release {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rank: Option<u32>,
    },
    Return {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rank: Option<u32>,
    },
    Close {
        reason: CloseReason,
    },
}

impl From<TicketAction> for Action {
    fn from(action: TicketAction) -> Self {
        match action {
            TicketAction::Promote { rank } => Self::Promote { rank },
            TicketAction::Rerank { rank } => Self::Rerank { rank },
            TicketAction::Claim => Self::Claim,
            TicketAction::Block => Self::Block,
            TicketAction::Finish => Self::Finish,
            TicketAction::Release { rank } => Self::Release { rank },
            TicketAction::Return { rank } => Self::Return { rank },
            TicketAction::Close { reason } => Self::Close { reason },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActOnTicket {
    #[serde(flatten)]
    pub action: TicketAction,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub pull: Option<String>,
}

/// Changes a ticket's own words, or what stands around it. A field that is left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditTicket {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// `null` takes the ticket out from under its parent.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub parent: Option<Option<TicketNumber>>,
    /// The whole new set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<Vec<TicketNumber>>,
    /// The whole new set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
}

/// Tells a field that is `null` from one that is not there.
fn present<'de, D: Deserializer<'de>>(raw: D) -> Result<Option<Option<TicketNumber>>, D::Error> {
    Option::deserialize(raw).map(Some)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SeenHolder {
    Human,
    Foreman { agent_id: AgentId },
    Operator { job_id: JobId },
}

impl From<SeenHolder> for Seen {
    fn from(seen: SeenHolder) -> Self {
        match seen {
            SeenHolder::Human => Self::Human,
            SeenHolder::Foreman { agent_id } => Self::Foreman(agent_id),
            SeenHolder::Operator { job_id } => Self::Operator(job_id),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignTicket {
    pub job_id: JobId,
    /// Where to start. It goes into the first message that Hopper writes for a new ticket. A job that had the ticket
    /// before gets it alone.
    #[serde(default)]
    pub text: Option<String>,
    /// Standing rules of the worksite, by their number in the scratchpad. The job gets their words with a new ticket.
    #[serde(default)]
    pub rules: Vec<i64>,
    /// What holds for this job only, told like the rules.
    #[serde(default)]
    pub limits: Vec<String>,
    /// Whether the job has to file a blueprint before it changes code. Without one that is needed it cannot finish.
    #[serde(default)]
    pub blueprint: Option<BlueprintChoice>,
    /// Who held the ticket when the sender last read it. Needed when someone else does.
    #[serde(default)]
    pub seen_holder: Option<SeenHolder>,
    /// As in `FileTicket`.
    #[serde(default)]
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssignResponse {
    /// `false` when somebody other than `seen_holder` holds the ticket. Nothing was changed.
    pub assigned: bool,
    pub ticket: Ticket,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelsResponse {
    pub labels: Vec<TicketLabel>,
}
