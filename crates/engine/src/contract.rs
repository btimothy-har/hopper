use crate::wire::{Key, Reference};
use hopper_domain::SessionId;
use hopper_domain::blueprints::Used;
use hopper_protocol::{ModelChoice, OfferedModel};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What the server needs from an engine outside a running session.
pub trait Engine: Send + Sync {
    fn can(&self) -> Can;

    /// The version on this machine, or why it cannot be used, in words for the person who has to fix it. Being signed
    /// out belongs here when the engine can tell without a session. Asked before each session and each check, so it
    /// has to be quick.
    fn installed(&self) -> Result<String, EngineError>;

    /// The models that this person can use now, without asking any of them. Only for the settings page, so it may take
    /// a few seconds.
    fn models(&self) -> Result<Vec<OfferedModel>, EngineError>;

    /// The files its sessions read. The server unpacks them into a folder named after what they hold, so that an
    /// upgrade never changes them under a running session.
    fn files(&self) -> Vec<File>;

    /// What an agent of this role takes with it when it starts, and keeps until its next start. Where this is not what
    /// it was, a Restart gives the agent something new, and the person is told so. The server adds the tools.
    fn carried(&self, role: Role) -> Carried;

    /// How to start or resume a session. The host runs it.
    fn command(&self, launch: &Launch) -> Result<Command, EngineError>;

    /// The branch that the engine made for a subagent with this worktree, given by its path inside the folder of the
    /// subagent's agent. Nothing for a worktree that is not a subagent's. The server saves what is in those copies when
    /// the agent closes, since the engine's own program is gone by then.
    fn subagents_branch(&self, inside: &Path) -> Option<String>;

    /// What was said and done in a conversation, from where the last page stopped.
    fn transcript(&self, conversation: &Reference, from: Position) -> Result<Page, EngineError>;

    /// The end of a conversation, however long that is: as much of what was said and done last as fits on a page.
    fn newest(&self, conversation: &Reference) -> Result<Vec<Entry>, EngineError>;

    /// The file that holds a conversation, for an agent to search in. [`EngineError::NoConversation`] when there is
    /// none.
    fn conversation_file(&self, conversation: &Reference) -> Result<PathBuf, EngineError>;

    /// Asks one question outside any session and waits for an answer that fits a schema.
    fn run_once(&self, once: &Once) -> Answered;
}

/// What an engine offers. The contract's tests ask of it only what it offers. The server does
/// not, so an engine that lacks something needs a fallback there first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Can {
    /// A post can join a turn that is running. Otherwise it waits for the turn to end.
    pub deliver_while_busy: bool,
    /// A tool call says whether a subagent made it.
    pub tell_subagents_apart: bool,
    /// The engine's words for how hard a model thinks, the least first.
    pub efforts: &'static [&'static str],
    /// Subagents can have a model of their own, whatever their agent has.
    pub subagent_model: bool,
    pub subagent_effort: bool,
}

/// What an agent works with. Where nothing is set the engine decides, by the person's own settings of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Models {
    pub own: ModelChoice,
    pub subagents: ModelChoice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Foreman,
    Operator,
}

/// One of an engine's own files, by its path inside the folder that the server unpacks to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    pub path: &'static str,
    pub contents: &'static [u8],
}

/// What a session of one role is started with, apart from what the person set and what differs from start to start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Carried {
    /// Those of [`Engine::files`] that the role reads.
    pub files: Vec<File>,
    /// The fixed words of how it is started: flags, variables and settings.
    pub start: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub session: SessionId,
    pub role: Role,
    /// Where the agent works.
    pub cwd: PathBuf,
    /// Where the engine's files were unpacked.
    pub files: PathBuf,
    /// The conversation to go on with. A new one starts without it.
    pub resume: Option<Reference>,
    /// Where the server listens, such as `http://127.0.0.1:7430`.
    pub server: String,
    pub key: Key,
    pub models: Models,
}

/// What the host runs. The environment holds only what the engine and its adapter need on top of the person's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Once {
    pub prompt: String,
    /// A JSON Schema of an object.
    pub schema: Value,
    /// Where it works, with tools that read, run and write. Without a folder it gets no tool at all: everything it
    /// may know is in the prompt.
    pub cwd: Option<PathBuf>,
    pub limit: Duration,
    pub models: Models,
}

/// What came of one question.
#[derive(Debug, Clone, PartialEq)]
pub struct Answered {
    pub answer: Result<Value, EngineError>,
    /// What it took, with an answer or without. Empty when the engine cannot say.
    pub used: Vec<Used>,
    /// What was said and done for it, oldest first, also when it was stopped at its limit. A call that ran at that
    /// moment is there. The engine keeps nothing of it. Whatever it saw is in it, secrets included.
    pub record: Vec<Entry>,
}

impl From<EngineError> for Answered {
    fn from(why: EngineError) -> Self {
        Self {
            answer: Err(why),
            used: Vec::new(),
            record: Vec::new(),
        }
    }
}

/// Where a page of a transcript ended. Only the engine that made it knows what it means.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Position(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Oldest first.
    pub entries: Vec<Entry>,
    /// Ask from here next time.
    pub next: Position,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Milliseconds since the epoch, when the engine recorded it.
    pub at: Option<i64>,
    #[serde(flatten)]
    pub kind: EntryKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EntryKind {
    /// What the agent was told, by a post or at its terminal.
    Told {
        text: String,
    },
    /// What the agent said.
    Said {
        text: String,
    },
    Thought {
        text: String,
    },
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

/// Why an engine could not do something, in words for the person or the log. It never carries what an agent wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// The program is missing or unusable.
    NotInstalled(String),
    /// The conversation is not where its reference says.
    NoConversation,
    TimedOut,
    Failed(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInstalled(why) | Self::Failed(why) => f.write_str(why),
            Self::NoConversation => f.write_str("the engine no longer has that conversation"),
            Self::TimedOut => f.write_str("the engine did not answer in time"),
        }
    }
}

impl std::error::Error for EngineError {}
