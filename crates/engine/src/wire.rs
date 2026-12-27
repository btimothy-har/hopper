//! What an adapter and the server say to each other.
//!
//! The adapter always asks and the server always answers, so a session needs no open port. Every request is a `POST` of
//! JSON to the paths below, with the session's key as `Authorization: Bearer`. The key says which session is asking,
//! and a request never does. A refusal has the body of every other refusal, with a `message` to show.
//!
//! The adapter sends a request again until it is answered, so the server must take each one twice without doing it
//! twice. A `401` means that the session was ended: the adapter stops asking.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::path::PathBuf;

/// Where the server listens, in the adapter's environment.
pub const SERVER_VARIABLE: &str = "HOPPER_SERVER";
/// The session's key, in the adapter's environment.
pub const KEY_VARIABLE: &str = "HOPPER_KEY";
/// `1` in the adapter's environment where the agent gets a [`Guard`]. An engine goes on without the server's answer
/// after a while, and the adapter knows by this that it must refuse to write until the answer is there.
pub const GUARDED_VARIABLE: &str = "HOPPER_GUARDED";

/// Takes [`Opened`] and answers with [`Brief`].
pub const SESSION: &str = "/agent/v1/session";
/// Takes [`Ask`] and answers with [`Next`], at the latest after [`LONGEST_WAIT_SECONDS`].
pub const NEXT: &str = "/agent/v1/next";
/// Takes [`Taken`].
pub const TAKEN: &str = "/agent/v1/taken";
/// Takes [`TurnEnded`].
pub const TURN_ENDED: &str = "/agent/v1/turn-ended";
/// Takes an empty object and answers with [`Reminder`].
pub const COMPACTED: &str = "/agent/v1/compacted";
/// Takes [`ToolCall`] and answers with [`ToolResult`].
pub const TOOL: &str = "/agent/v1/tool";

/// How long `next` may keep a request open. An adapter gives up a little later and asks again.
pub const LONGEST_WAIT_SECONDS: u64 = 25;

/// Proves which session is asking. It never shows in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    pub fn new(secret: impl Into<String>) -> Self {
        Self(secret.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(..)")
    }
}

/// Which conversation an engine is in. The server stores it and hands it back, and only the engine reads it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Reference(pub String);

/// Sent when the session starts, and again whenever it moves to another conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub conversation: Reference,
}

/// Everything the session needs to play its role. The adapter keeps none of it for another session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Brief {
    /// What the server adds to the system prompt. Absent when there is nothing, and then the adapter adds nothing.
    pub rules: Option<String>,
    pub tools: Vec<Tool>,
    pub guards: Vec<Guard>,
    /// Where the agent stands, when it goes on from an earlier session. It is put before the next turn and starts none.
    pub state: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub description: String,
    /// A JSON Schema of an object.
    pub parameters: Value,
    /// A subagent may call it too.
    pub for_subagents: bool,
}

/// Catches a mistake early. What must hold is enforced elsewhere, because a shell command can get around a guard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Guard {
    /// The engine's own tools for changing files are refused outside these folders.
    WritesOnlyIn {
        folders: Vec<PathBuf>,
        /// What the agent is told instead.
        reason: String,
    },
}

/// Asks for the next post.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    /// Posts that were handed to the engine and have not entered a turn yet. The server leaves these out.
    pub holding: Vec<Mark>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Next {
    /// Nothing came. Ask again.
    Nothing,
    /// The oldest post that was neither taken nor held.
    Post(Delivery),
}

/// Names one delivery of one post: `post_` and 16 hex digits. The server mints it when it hands the post out for the
/// first time and keeps it until the post is taken. The words of a post are older than its mark, so they cannot contain
/// it, and finding the mark in a turn proves that the post is in there.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Mark(String);

impl Mark {
    const PREFIX: &str = "post_";

    /// Makes the mark from 64 random bits that the caller drew.
    pub fn mint(random: u64) -> Self {
        Self(format!("{}{random:016x}", Self::PREFIX))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Mark {
    type Error = &'static str;

    fn try_from(raw: String) -> Result<Self, Self::Error> {
        let digits = raw.strip_prefix(Self::PREFIX).unwrap_or_default();
        let is_hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        if digits.len() == 16 && digits.bytes().all(is_hex) {
            Ok(Self(raw))
        } else {
            Err("that is not a post's mark (post_ and 16 hex digits)")
        }
    }
}

impl From<Mark> for String {
    fn from(mark: Mark) -> Self {
        mark.0
    }
}

/// One post, ready to be put before the agent as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delivery {
    pub mark: Mark,
    pub text: String,
}

impl Delivery {
    /// Frames the words of a post so that the agent can tell where they start and end, and who wrote them. `heading`
    /// says so in Hopper's own words, on one line.
    pub fn new(mark: Mark, heading: &str, words: &str) -> Self {
        let text = format!("[{0} {heading}]\n{words}\n[end of {0}]", mark.0);
        Self { mark, text }
    }
}

/// The post entered a turn. Nothing else proves that it landed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken {
    pub mark: Mark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnEnded {
    /// Made up by the adapter for this turn. The same key again is the same turn.
    pub turn: String,
    /// Every post that the agent read in it, in that order, whether it started the turn or joined it. A post that was
    /// left over when a turn was cut off is in the next one that goes on with it.
    pub posts: Vec<Mark>,
    pub how: Ending,
    /// The last thing the agent said, if the turn finished and it said anything. It stays in the agent's own chat: the
    /// server posts it nowhere. The tests of every engine tell by it what a turn had read.
    pub answer: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// The agent had nothing left to do.
    Finished,
    /// Somebody stopped it.
    Stopped,
    /// The engine could not go on. The host's state says why.
    Failed,
}

/// Where the agent stands, to follow what is left of its conversation once that was shortened. The rules need no
/// reminder: they are in the system prompt, which is never shortened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// The engine's own id for the call. The same id again is the same call.
    pub call: String,
    pub name: String,
    pub arguments: Value,
    pub by_subagent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolResult {
    pub text: String,
    pub failed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_delivery_always_carries_its_mark() {
        let post = Delivery::new(Mark::mint(42), "from the person, in ticket 7", "Fix it.\n");
        assert_eq!(
            post.text,
            "[post_000000000000002a from the person, in ticket 7]\nFix it.\n\n[end of post_000000000000002a]"
        );
    }

    #[test]
    fn a_mark_has_one_form() {
        for bad in [
            "",
            "post_",
            "post_2a",
            "post_000000000000002A",
            "x_000000000000002a",
        ] {
            assert!(
                serde_json::from_value::<Mark>(json!(bad)).is_err(),
                "{bad:?}"
            );
        }
        assert_eq!(
            serde_json::to_value(Mark::mint(1)).unwrap(),
            json!("post_0000000000000001")
        );
    }

    #[test]
    fn a_key_stays_out_of_logs() {
        assert_eq!(format!("{:?}", Key::new("secret")), "Key(..)");
    }

    #[test]
    fn answers_read_the_way_adapters_expect() {
        let post = Next::Post(Delivery {
            mark: Mark::mint(1),
            text: "hi".into(),
        });
        assert_eq!(
            serde_json::to_value(post).unwrap(),
            json!({"kind": "post", "mark": "post_0000000000000001", "text": "hi"})
        );
        assert_eq!(
            serde_json::to_value(Next::Nothing).unwrap(),
            json!({"kind": "nothing"})
        );
    }
}
