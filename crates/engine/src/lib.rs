//! The seam between Hopper and the programs that run agents.
//!
//! An engine has two halves. Its recipe implements [`Engine`] and is linked into the server: it knows how to start the
//! program and how to read what it wrote. Its adapter runs inside the agent's session and speaks to the server in the
//! shapes of [`wire`]. Neither half says whether an agent is working or idle, and neither can stop a turn: the host
//! does both, for every engine alike.

mod contract;
pub mod lines;
pub mod rules;
pub mod skills;
pub mod tools;
pub mod wire;

/// What a Foreman is, in place of the engine's own system prompt. The server adds what belongs to a worksite.
pub const FOREMAN_PROMPT: &str = include_str!("../prompts/foreman.md");

/// What a model used for one question, which a check keeps.
pub use hopper_domain::blueprints::Used;
/// What the person set for a role, in the engine's own words.
pub use hopper_protocol::{ModelChoice, OfferedModel};

pub use contract::{
    Answered, Can, Carried, Command, Engine, EngineError, Entry, EntryKind, File, Launch, Models,
    Once, Page, Position, Role,
};
