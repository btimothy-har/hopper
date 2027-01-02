use crate::{Blueprint, Person, TicketRef};
use hopper_domain::fleet::JobLevel;
use hopper_domain::{SessionId, WorksiteKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A foreman or an operator, with how it is doing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agent {
    pub person: Person,
    pub worksite: WorksiteKey,
    /// Its direct line.
    pub conversation_id: i64,
    #[serde(flatten)]
    pub state: AgentState,
    /// When it got into this state, if that is known.
    pub since: Option<i64>,
    /// The tickets it holds. One that is idle or done and still has some stopped with open work.
    pub holds: Vec<TicketRef>,
    /// An operator's own checkout, once there is one.
    pub copy: Option<Copy>,
    /// The level that an operator's job was opened with.
    pub level: Option<JobLevel>,
    /// The step of an operator's blueprint that is being checked, counted from 1. It works meanwhile when it waits for
    /// that in a call, and the check goes on when the call was cut off.
    pub checking: Option<usize>,
    /// It runs, and a restart would start it with other files, tools or flags than it has.
    pub outdated: bool,
}

/// `Done` is the end of a turn and not of the work, and no state says that a post was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum AgentState {
    /// Its working copy is being made, or its engine has not called yet. `line` says what the start waits for, when
    /// that is something that may take long.
    Starting {
        line: Option<String>,
    },
    Idle,
    Working,
    Done,
    /// It waits for a person at its terminal. `line` is the engine's own text for what it wants.
    Blocked {
        on: WaitsFor,
        line: String,
    },
    /// Its last turn failed, for example because a sign-in ran out, and `line` is the engine's own text. Or what holds
    /// its terminal is gone and does not start, and `line` says why. That one goes on by itself once it does.
    Failed {
        line: String,
    },
    /// Nobody can tell right now.
    Unknown,
    /// It does not run. `why` is for the person. Restarting it goes on with the same conversation. With `again`, Hopper
    /// does that by itself.
    Ended {
        why: String,
        again: Option<TryAgain>,
    },
    /// The person stopped it. Restarting it goes on with the same conversation, and nothing else starts it.
    Stopped,
    /// Its work was closed, and it cannot be restarted. `note` says what became of its working copy.
    Closed {
        note: Option<String>,
    },
}

/// Hopper's next try to start a Foreman whose program ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TryAgain {
    /// How many tries there were since it last stayed up.
    pub tries: u32,
    /// When the next one is due.
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaitsFor {
    Permission,
    Question,
    SignIn,
    /// The engine did not say.
    Unsaid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Copy {
    pub path: String,
    pub branch: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentsResponse {
    pub agents: Vec<Agent>,
}

/// Opens a floor over a worksite, which starts its foreman.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartForeman {
    pub worksite: WorksiteKey,
}

/// Opens a job in the worksite's floor, which makes a working copy and starts an operator in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenJob {
    pub worksite: WorksiteKey,
    /// No other open job in the worksite has it, so sending this again opens no second one.
    pub name: String,
    /// `default` when it is left out. The job keeps it.
    #[serde(default)]
    pub level: Option<JobLevel>,
}

/// An agent, and how a program on the server's own machine finds its terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentTerminal {
    pub agent: Agent,
    /// The run it is in, which has a terminal of its own. A restart gives it another one, and `null` says that it has
    /// none now.
    pub session: Option<SessionId>,
    /// Where what holds the terminals listens.
    pub socket: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    /// Plain text, one line for each row.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalKey {
    Enter,
    Escape,
    Up,
    Down,
    Left,
    Right,
}

impl TerminalKey {
    pub const ALL: &[Self] = &[
        Self::Enter,
        Self::Escape,
        Self::Up,
        Self::Down,
        Self::Left,
        Self::Right,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressKey {
    pub key: TerminalKey,
}

/// What an agent saw, said and did, whatever its engine. It may hold secrets, so only the person can read it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptResponse {
    /// Oldest first.
    pub entries: Vec<TranscriptEntry>,
    /// Ask with this as `from` for what comes after. Opaque.
    pub next: String,
    /// The agent has another conversation than the one `from` belongs to, so these entries replace all that came
    /// before.
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TranscriptEntry {
    pub at: Option<i64>,
    #[serde(flatten)]
    pub said: Said,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Said {
    /// What the agent was told, by a post or at its terminal.
    Told {
        text: String,
    },
    Said {
        text: String,
    },
    Thought {
        text: String,
    },
    /// It called a tool. The `returned` with the same `call` has the answer, and may come much later.
    Called {
        call: String,
        tool: String,
        arguments: Value,
    },
    Returned {
        call: String,
        text: String,
        failed: bool,
    },
    /// The conversation was shortened, and this stands for what came before.
    Shortened {
        summary: String,
    },
    /// The engine reported a failure.
    Failed {
        text: String,
    },
}

/// Everything that does not go on without the person, in every worksite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaitingResponse {
    /// Blueprints that are held, oldest first.
    pub blueprints: Vec<Blueprint>,
    /// Those that are blocked, failed or ended, and those that stopped with open work and wait for nothing.
    pub agents: Vec<Agent>,
}
