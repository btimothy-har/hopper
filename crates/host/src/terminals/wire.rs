//! What the core sends and takes: one JSON-RPC message to a line, over a Unix socket.

use super::{End, OWNER, SESSION, Session, State, TerminalError, Wait};
use hopper_domain::SessionId;
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

const GENERATION: u64 = 1;

/// One connection. A request that got no answer in time leaves it useless, so a caller gives up with it.
pub(super) struct Line {
    pub(super) reader: BufReader<UnixStream>,
    last_id: u64,
}

pub(super) enum Failure {
    NotSent(io::Error),
    NoAnswer,
    Refused { kind: String, message: String },
    Unintelligible(String),
}

impl Failure {
    pub(super) fn is(&self, wanted: &str) -> bool {
        matches!(self, Self::Refused { kind, .. } if kind == wanted)
    }
}

impl From<Failure> for TerminalError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::NotSent(error) => Self::CoreUnreachable(error.to_string()),
            Failure::NoAnswer => Self::NoAnswer,
            Failure::Unintelligible(what) => Self::Unintelligible(what),
            Failure::Refused { kind, message } => match kind.as_str() {
                "not_found" => Self::NoSuchSession,
                "finished" => Self::HasEnded,
                _ => Self::Refused(message),
            },
        }
    }
}

impl Line {
    /// Connects to a core that runs. Only [`Terminals::wake`](super::Terminals::wake) starts one.
    pub(super) fn open(socket: &Path, limit: Duration) -> Result<Self, TerminalError> {
        let unreachable = |error: io::Error| TerminalError::CoreUnreachable(error.to_string());
        let stream = UnixStream::connect(socket).map_err(|error| match error.kind() {
            // Nobody listens: there is no socket, or only the file of one that has ended.
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => TerminalError::NoCore,
            _ => unreachable(error),
        })?;
        stream.set_write_timeout(Some(limit)).map_err(unreachable)?;
        let mut line = Self {
            reader: BufReader::new(stream),
            last_id: 0,
        };
        let hello = line
            .ask("hello", json!({ "generation": GENERATION }), limit)
            .map_err(|failure| match failure {
                // Nothing has been asked for yet, so there is nothing that may have been done.
                Failure::NoAnswer => TerminalError::CoreUnreachable("it does not answer".into()),
                Failure::Refused { message, .. } => TerminalError::Unintelligible(message),
                other => other.into(),
            })?;
        if hello["generation"].as_u64() != Some(GENERATION) {
            return Err(TerminalError::Unintelligible("another protocol".into()));
        }
        Ok(line)
    }

    pub(super) fn ask(
        &mut self,
        method: &str,
        params: Value,
        limit: Duration,
    ) -> Result<Value, Failure> {
        self.last_id += 1;
        let request = json!({
            "jsonrpc": "2.0", "id": self.last_id, "method": method, "params": params,
        });
        // One write, so that the core never sees half of a request that then counts as not sent.
        self.reader
            .get_mut()
            .write_all(format!("{request}\n").as_bytes())
            .map_err(Failure::NotSent)?;
        let raw = self
            .read_line(Instant::now() + limit)
            .map_err(|_| Failure::NoAnswer)?;
        let mut answer: Value = serde_json::from_str(&raw)
            .map_err(|_| Failure::Unintelligible(format!("no JSON after {method}")))?;
        if answer["id"].as_u64() != Some(self.last_id) {
            return Err(Failure::Unintelligible(format!(
                "an answer to something else than {method}"
            )));
        }
        if let Some(error) = answer.get("error") {
            let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
            return Err(Failure::Refused {
                kind: text(&error["data"]["kind"]),
                message: text(&error["message"]),
            });
        }
        match answer.get_mut("result") {
            Some(result) => Ok(result.take()),
            None => Err(Failure::Unintelligible(format!("no result for {method}"))),
        }
    }

    /// Reads one line by `deadline`. A core that sends a little at a time gets no longer for it.
    pub(super) fn read_line(&mut self, deadline: Instant) -> io::Result<String> {
        let mut line = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.reader.get_ref().set_read_timeout(Some(left))?;
            let got = match self.reader.fill_buf() {
                Ok([]) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(got) => got,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            };
            let end = got.iter().position(|byte| *byte == b'\n');
            let used = end.map_or(got.len(), |at| at + 1);
            line.extend_from_slice(&got[..used]);
            self.reader.consume(used);
            if end.is_some() {
                return String::from_utf8(line).map_err(|_| io::ErrorKind::InvalidData.into());
            }
        }
    }
}

fn or_default<'de, D, T>(from: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Option::<T>::deserialize(from).map(Option::unwrap_or_default)
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Terminal {
    pub(super) address: String,
    #[serde(default, deserialize_with = "or_default")]
    pub(super) labels: BTreeMap<String, String>,
    /// The program in it, for as long as that runs.
    #[serde(default)]
    pub(super) pid: Option<libc::pid_t>,
    #[serde(default)]
    state: String,
    #[serde(default)]
    created_ms: Option<u64>,
    #[serde(default)]
    status: Option<Status>,
    #[serde(default)]
    status_ms: Option<u64>,
    #[serde(flatten)]
    end: Ending,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(super) struct Status {
    #[serde(deserialize_with = "or_default")]
    state: String,
    kind: Option<String>,
    msg: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub(super) struct Ending {
    reason: Option<String>,
    exit_code: Option<i32>,
    pub(super) finished_ms: Option<u64>,
}

impl Status {
    pub(super) fn into_state(self) -> State {
        let line = self.msg.unwrap_or_default();
        match self.state.as_str() {
            "idle" => State::Idle,
            "working" => State::Working,
            "done" => State::Done,
            "error" => State::Error { line },
            "blocked" => State::Blocked {
                on: match self.kind.as_deref() {
                    Some("permission") => Wait::Permission,
                    Some("question") => Wait::Question,
                    Some("auth") => Wait::SignIn,
                    _ => Wait::Unsaid,
                },
                line,
            },
            _ => State::Unknown,
        }
    }
}

impl Ending {
    pub(super) fn how(&self) -> End {
        match (self.reason.as_deref(), self.exit_code) {
            (Some("exited"), Some(code)) => End::Exited(code),
            (Some("exited" | "killed" | "signaled"), _) => End::Killed,
            _ => End::Lost,
        }
    }
}

impl Terminal {
    pub(super) fn read(raw: Value) -> Result<Self, TerminalError> {
        serde_json::from_value(raw)
            .map_err(|_| TerminalError::Unintelligible("a terminal it cannot read".into()))
    }

    pub(super) fn has_ended(&self) -> bool {
        self.state == "finished"
    }

    pub(super) fn session(&self) -> Option<Session> {
        let id = SessionId::parse(self.labels.get(SESSION)?).ok()?;
        let (state, since_ms) = if self.has_ended() {
            (State::Gone(self.end.how()), self.end.finished_ms)
        } else {
            let said = self.status.clone().map(Status::into_state);
            (
                said.unwrap_or(State::Unknown),
                self.status_ms.or(self.created_ms),
            )
        };
        Some(Session {
            id,
            state,
            since_ms,
            pid: self.pid.filter(|_| !self.has_ended()),
        })
    }
}

/// The terminals on this machine that `owner` started. One that cannot be read is left out, so that it never hides the
/// others. The core also lists other machines' terminals, as `machine/t7`.
pub(super) fn ours(found: Vec<Value>, owner: &str) -> Vec<Terminal> {
    found
        .into_iter()
        .filter_map(|raw| Terminal::read(raw).ok())
        .filter(|t| !t.address.contains('/'))
        .filter(|t| t.labels.get(OWNER).map(String::as_str) == Some(owner))
        .collect()
}
