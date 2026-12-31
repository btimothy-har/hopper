//! Keeps agents' sessions alive in terminals, and says how they are doing.
//!
//! This is the only module that knows Herdr. It speaks to Herdr's core over its socket and never needs the Herdr app.
//! Only [`Window`] speaks to the app, and only for a person who is in it.
//! Callers name a session by the id that the server minted. A terminal's own address never leaves this module, because
//! the core numbers terminals from 1 again when it loses its state, and an old address would then reach a stranger.

mod attach;
mod feed;
mod keys;
#[cfg(test)]
mod standin;
#[cfg(test)]
mod tests;
mod wake;
mod window;
mod wire;

pub use attach::After;
pub use feed::{News, Watch};
pub use keys::KeysAsPressed;
pub use wake::{CORE_PROGRAM, can_start_core};
pub use window::{APP_PROGRAM, View, Window, has_pressed_enter, mark_trouble};

use crate::hold::MARK;

use crate::below::{Patience, Tree};
use crate::handover::{FROM, Handover};
use hopper_domain::SessionId;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use wire::{Failure, Line, Terminal};

const OWNER: &str = "hopper";
const SESSION: &str = "hopper.session";
/// What a session that has ended still shows. Until then it is the screen alone.
const LINES_AFTER_THE_END: usize = 200;

/// The terminals of one Hopper server.
#[derive(Debug, Clone)]
pub struct Terminals {
    socket: PathBuf,
    owner: String,
    launcher: Vec<String>,
    limits: Limits,
    /// What was noted of sessions that were told to end, until all of it is gone.
    left: Arc<Mutex<BTreeMap<SessionId, Tree>>>,
}

#[derive(Debug, Clone, Copy)]
struct Limits {
    answer: Duration,
    /// The core asks a program to stop, then insists, then kills it.
    ending: Duration,
    /// For what a program leaves behind, once it was told to end. An engine takes up to two seconds to clear up.
    leaving: Patience,
    /// How long a new terminal may take to ask for its environment. A busy machine is slow to start a program.
    asking: Duration,
    /// The core sends a sign of life every 15 seconds.
    silence: Duration,
    retry: Duration,
    longest_retry: Duration,
    /// How long a core may be away before it counts as not running. A restart takes a tenth of a second.
    away: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            answer: Duration::from_secs(10),
            ending: Duration::from_secs(30),
            leaving: Patience {
                by_itself: Duration::from_secs(3),
                asked: Duration::from_secs(1),
                killed: Duration::from_secs(5),
            },
            asking: Duration::from_secs(30),
            silence: Duration::from_secs(45),
            retry: Duration::from_millis(100),
            longest_retry: Duration::from_secs(5),
            away: Duration::from_secs(3),
        }
    }
}

/// What to run for one session. `env` is all of its environment, apart from what the terminal says about itself. The core
/// never gets it.
#[derive(Debug, Clone, Copy)]
pub struct Start<'a> {
    pub session: &'a SessionId,
    /// What a person reads in a list of terminals: up to 27 of `a-z`, `0-9` and `-`, starting with a letter.
    pub name: &'a str,
    pub program: &'a [String],
    pub cwd: &'a Path,
    pub env: &'a BTreeMap<String, String>,
    /// Noted on the command line of the program that holds the session, where [`Terminals::carries`] finds it again.
    pub mark: &'a str,
}

/// What the command line of a running session tells about its start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Carries {
    /// The name of the folder that its engine's files were unpacked into.
    pub files: Option<String>,
    /// [`Start::mark`]. A session of 0.4.1 or earlier has none.
    pub mark: Option<String>,
}

/// Reads them out of a whole command line. `unpacked` is the folder that holds the folders of the engines' files.
fn carried_in(line: &str, unpacked: &Path) -> Carries {
    let named = |rest: &str| {
        let name: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
        (name.len() == 16).then_some(name)
    };
    let after = |before: &str| line.split_once(before).and_then(|(_, rest)| named(rest));
    Carries {
        files: after(&format!("{}/", unpacked.display())),
        // Ours comes first, before anything the engine is given.
        mark: after(&format!(" {MARK}")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub state: State,
    /// When it got into this state, in milliseconds since 1970.
    pub since_ms: Option<u64>,
}

/// What an engine says it is doing. It never means more than that: `Done` is the end of a turn and not of the work, and
/// no state shows that a post was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// The engine has said nothing yet, or something this version does not know.
    Unknown,
    Idle,
    Working,
    Done,
    /// Waits for a person at its terminal. `line` is the engine's own text for what it wants.
    Blocked {
        on: Wait,
        line: String,
    },
    Error {
        line: String,
    },
    Gone(End),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Permission,
    Question,
    SignIn,
    Unsaid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The program ended by itself, with its exit code.
    Exited(i32),
    /// Somebody ended it, or a signal did.
    Killed,
    /// The core stopped, or the machine did.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Up,
    Down,
    Left,
    Right,
}

impl Key {
    fn name(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Escape => "esc",
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalError {
    /// No core runs. Nothing was sent.
    NoCore,
    /// There may be one, and it cannot be talked to. Nothing was sent.
    CoreUnreachable(String),
    /// The request was sent and no answer came, so it may have been carried out. Look before trying again.
    NoAnswer,
    NoSuchSession,
    AlreadyStarted,
    HasEnded,
    /// The program that puts a person's terminal on a session is not there.
    NoProgram,
    CannotStart(String),
    /// The core refused for a reason this version has no word for.
    Refused(String),
    /// Nobody can say that all below the program has ended.
    NotSeenToTheEnd(String),
    /// The core speaks in a way this version does not follow.
    Unintelligible(String),
}

impl fmt::Display for TerminalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCore => f.write_str(
                "Herdr's core does not run: start it with `herdr-core server start`",
            ),
            Self::CoreUnreachable(why) => write!(
                f,
                "Herdr's core cannot be reached ({why}): look at it with `herdr-core server status`"
            ),
            Self::NoAnswer => f.write_str(
                "Herdr's core did not answer in time and may still have done it: check before trying again",
            ),
            Self::NoSuchSession => f.write_str("that session has no terminal: start a new session"),
            Self::AlreadyStarted => {
                f.write_str("that session has been started already: start a new one instead")
            }
            Self::HasEnded => f.write_str("that session has ended: start a new session"),
            Self::NoProgram => f.write_str(
                "there is no `herdr-core` on your PATH: install Herdr's core, or add its folder",
            ),
            Self::CannotStart(why) => write!(f, "the program could not be started: {why}"),
            Self::Refused(why) => write!(f, "Herdr's core refused: {why}"),
            Self::NotSeenToTheEnd(why) => {
                write!(f, "it is not sure that all of it has ended: {why}. Restarting or closing it looks again")
            }
            Self::Unintelligible(what) => write!(
                f,
                "Herdr's core answered in a way this version does not know ({what}): update Hopper or Herdr"
            ),
        }
    }
}

impl std::error::Error for TerminalError {}

impl Terminals {
    /// `owner` tells the terminals of this server from another's, so it has to stay the same for as long as its data
    /// does. `launcher` is the program, with its first arguments, that calls [`crate::hold::hold`].
    pub fn new(socket: PathBuf, owner: &str, launcher: Vec<String>) -> Self {
        Self {
            socket,
            owner: owner.to_owned(),
            launcher,
            limits: Limits::default(),
            left: Arc::default(),
        }
    }

    /// Starts a session. A session starts once, also when two of these come together: the core allows one live terminal
    /// of a name, and only one that belongs to somebody else makes this one take a longer name.
    ///
    /// Comes back once the launcher has the environment. After an error there may be a terminal, without an engine in it.
    pub fn start(&self, start: &Start<'_>) -> Result<(), TerminalError> {
        let mut line = self.connect()?;
        if self.find(&mut line, start.session)?.is_some() {
            return Err(TerminalError::AlreadyStarted);
        }
        let mark = format!("{MARK}{}", start.mark);
        let argv: Vec<&String> = self
            .launcher
            .iter()
            .chain([&mark])
            .chain(start.program)
            .collect();
        let no_env = |what: &str, why: std::io::Error| {
            TerminalError::CannotStart(format!("{what} its environment: {why}"))
        };
        let handover = Handover::open().map_err(|e| no_env("nothing can hand over", e))?;
        let mut asked = json!({
            "argv": argv,
            "cwd": start.cwd,
            "env": { FROM: handover.socket() },
            "labels": self.labels(start.session),
            "name": start.name,
            "no_parent": true,
            "no_notify": true,
            "size": { "cols": 120, "rows": 40 },
        });
        let mut answer = line.ask("terminal.run", asked.clone(), self.limits.answer);
        if matches!(&answer, Err(failure) if failure.is("name_taken")) {
            if self.find(&mut line, start.session)?.is_some() {
                return Err(TerminalError::AlreadyStarted);
            }
            let id = start.session.as_str();
            asked["name"] = json!(format!("{}-{}", start.name, &id[id.len() - 4..]));
            answer = line.ask("terminal.run", asked, self.limits.answer);
        }
        match answer {
            Ok(_) => handover
                .give(start.env, self.limits.asking)
                .map_err(|e| no_env("its terminal did not get", e)),
            Err(Failure::Refused { kind, .. }) if kind == "name_taken" => {
                Err(TerminalError::AlreadyStarted)
            }
            Err(Failure::Refused { kind, message }) if kind == "spawn_failed" => {
                Err(TerminalError::CannotStart(message))
            }
            Err(other) => Err(other.into()),
        }
    }

    /// What runs of a session now, for [`Self::end_noted`]. Nothing when its program has ended.
    pub fn note(&self, session: &SessionId) -> Result<String, TerminalError> {
        let mut line = self.connect()?;
        let terminal = self.find(&mut line, session)?;
        let runs = terminal.filter(|terminal| !terminal.has_ended());
        let below = match runs.and_then(|terminal| terminal.pid) {
            Some(pid) => Tree::of(pid).map_err(TerminalError::NotSeenToTheEnd)?,
            None => Tree::default(),
        };
        Ok(below.to_text())
    }

    /// Ends a session as [`Self::end`] does, with what was noted of it before, also by a process that is gone. What it
    /// ends beside that descends from what was noted: it takes no look of its own at the program.
    pub fn end_noted(&self, session: &SessionId, noted: &str) -> Result<(), TerminalError> {
        let below = Tree::from_text(noted).map_err(TerminalError::NotSeenToTheEnd)?;
        self.left().entry(session.clone()).or_default().add(below);
        self.end_with(session, |_| {
            let mut below = self.left().get(session).cloned().unwrap_or_default();
            below.follow()?;
            Ok(below)
        })
    }

    /// Ends a session with all that runs below its program, and forgets its terminal. Ending one that is not there is
    /// fine, so this can be repeated.
    ///
    /// The core ends the program alone, and an engine starts commands that no signal to it reaches. What has let go of
    /// its parent and of its session before this looks is not found, and goes on. So does whoever calls this from below.
    pub fn end(&self, session: &SessionId) -> Result<(), TerminalError> {
        self.end_with(session, Tree::of)
    }

    fn end_with(
        &self,
        session: &SessionId,
        // Asked right before the program is ended.
        look: impl Fn(libc::pid_t) -> Result<Tree, String>,
    ) -> Result<(), TerminalError> {
        let mut line = self.connect()?;
        let terminal = self.find(&mut line, session)?;
        if let Some(terminal) = &terminal
            && !terminal.has_ended()
        {
            if let Some(pid) = terminal.pid {
                let below = look(pid).map_err(TerminalError::NotSeenToTheEnd)?;
                self.left().entry(session.clone()).or_default().add(below);
            }
            let asked = json!({ "terminal": terminal.address });
            match line.ask("terminal.kill", asked, self.limits.ending) {
                Ok(answer) if Terminal::read(answer.clone())?.has_ended() => {}
                Ok(_) => return Err(TerminalError::Refused("the program is still there".into())),
                // Somebody else ended it meanwhile.
                Err(failure) if failure.is("not_found") => {}
                Err(failure) => return Err(failure.into()),
            }
        }
        self.see_off(session)?;
        let Some(terminal) = terminal else {
            return Ok(());
        };
        let asked = json!({ "terminal": terminal.address });
        match line.ask("terminal.rm", asked, self.limits.answer) {
            Err(failure) if !failure.is("not_found") => Err(failure.into()),
            _ => Ok(()),
        }
    }

    /// Comes back once nothing is left of what was noted of a session, also by somebody else or at an earlier try.
    fn see_off(&self, session: &SessionId) -> Result<(), TerminalError> {
        let noted = self.left().get(session).cloned();
        let Some(mut below) = noted else {
            return Ok(());
        };
        let gone = below.end(self.limits.leaving);
        gone.map_err(TerminalError::NotSeenToTheEnd)?;
        self.left().remove(session);
        Ok(())
    }

    fn left(&self) -> MutexGuard<'_, BTreeMap<SessionId, Tree>> {
        self.left.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where the core listens.
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// What a session was started with. Nothing when it has no program that runs.
    pub fn carries(
        &self,
        session: &SessionId,
        unpacked: &Path,
    ) -> Result<Option<Carries>, TerminalError> {
        let mut line = self.connect()?;
        let terminal = self.find(&mut line, session)?;
        let runs = terminal.filter(|terminal| !terminal.has_ended());
        let command = runs
            .and_then(|terminal| terminal.pid)
            .and_then(crate::below::command_line);
        Ok(command.map(|command| carried_in(&command, unpacked)))
    }

    /// Every session this server started that still has a terminal, ended ones included.
    pub fn list(&self) -> Result<Vec<Session>, TerminalError> {
        let mut line = self.connect()?;
        let found = self.matching(&mut line, json!({ OWNER: self.owner }))?;
        Ok(found.iter().filter_map(Terminal::session).collect())
    }

    /// Reports every change from now on, and starts with everything there is. It connects again by itself.
    pub fn watch(&self) -> Watch {
        Watch::start(self.clone())
    }

    /// Presses a key. Escape stops the turn that is running: the state shows whether it did.
    pub fn press(&self, session: &SessionId, key: Key) -> Result<(), TerminalError> {
        let mut line = self.connect()?;
        let address = self.live(&mut line, session)?;
        let asked = json!({ "terminal": address, "keys": [key.name()] });
        line.ask("terminal.keys", asked, self.limits.answer)?;
        Ok(())
    }

    /// What the terminal shows, as plain text.
    pub fn screen(&self, session: &SessionId) -> Result<String, TerminalError> {
        let mut line = self.connect()?;
        let terminal = self
            .find(&mut line, session)?
            .ok_or(TerminalError::NoSuchSession)?;
        // Asking a live terminal for more than its screen makes the core turn the mouse wheel in it, and that moves
        // whatever the engine has open.
        let asked = json!({ "terminal": terminal.address, "lines": 0 });
        let answer = line.ask("terminal.read", asked, self.limits.answer)?;
        let text = answer["text"]
            .as_str()
            .ok_or_else(|| TerminalError::Unintelligible("a screen without text".into()))?;
        if !terminal.has_ended() {
            return Ok(text.to_owned());
        }
        let lines: Vec<&str> = text.lines().collect();
        Ok(lines[lines.len().saturating_sub(LINES_AFTER_THE_END)..].join("\n"))
    }

    fn connect(&self) -> Result<Line, TerminalError> {
        Line::open(&self.socket, self.limits.answer)
    }

    fn labels(&self, session: &SessionId) -> Value {
        json!({ OWNER: self.owner, SESSION: session.as_str() })
    }

    fn matching(&self, line: &mut Line, labels: Value) -> Result<Vec<Terminal>, TerminalError> {
        let asked = json!({ "all": true, "labels": labels });
        let mut answer = line.ask("terminal.list", asked, self.limits.answer)?;
        let Value::Array(found) = answer["terminals"].take() else {
            return Err(TerminalError::Unintelligible(
                "a list without terminals".into(),
            ));
        };
        Ok(wire::ours(found, &self.owner))
    }

    fn find(
        &self,
        line: &mut Line,
        session: &SessionId,
    ) -> Result<Option<Terminal>, TerminalError> {
        let found = self.matching(line, self.labels(session))?;
        Ok(found
            .into_iter()
            .find(|t| t.labels.get(SESSION).map(String::as_str) == Some(session.as_str())))
    }

    fn live(&self, line: &mut Line, session: &SessionId) -> Result<String, TerminalError> {
        match self.find(line, session)? {
            None => Err(TerminalError::NoSuchSession),
            Some(terminal) if terminal.has_ended() => Err(TerminalError::HasEnded),
            Some(terminal) => Ok(terminal.address),
        }
    }
}

/// Where the core of this user listens, worked out as the core does it. `var` reads an environment variable.
pub fn core_socket(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| var(name).filter(|value| !value.is_empty());
    if let Some(socket) = set("HC_SOCKET") {
        return Some(socket.into());
    }
    let session = set("HC_SESSION").unwrap_or_else(|| "default".into());
    let mut file = session.clone();
    file.push(".sock");
    if let Some(folder) = set("XDG_RUNTIME_DIR") {
        return Some(Path::new(&folder).join("herdr-core").join(file));
    }
    let state = set("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|home| Path::new(&home).join(".local/state")))?;
    Some(state.join("herdr-core").join(session).join(file))
}

#[cfg(test)]
mod carried_tests {
    use super::*;

    #[test]
    fn the_command_line_of_a_session_says_what_it_was_started_with() {
        let unpacked = Path::new("/home/a b/state/engines");
        let said = |line: &str| {
            let carries = carried_in(line, unpacked);
            (carries.files, carries.mark)
        };
        let (files, mark) = ("0123456789abcdef", "fedcba9876543210");
        let started = format!(
            "/bin/hopper hold --carries={mark} engine --plugin-dir /home/a b/state/engines/{files}/x/adapter"
        );
        assert_eq!(
            said(&started),
            (Some(files.to_owned()), Some(mark.to_owned()))
        );
        // As 0.4.1 starts it.
        let old = format!(
            "/bin/hopper hold engine --config /home/a b/state/engines/{files}/x/session.yml"
        );
        assert_eq!(said(&old), (Some(files.to_owned()), None));
        assert_eq!(
            said("sleep 60 /elsewhere/engines/0123456789abcdef/x"),
            (None, None)
        );
    }
}
