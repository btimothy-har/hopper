//! Shows agents in the workspace of the Herdr app that a person is in.
//!
//! What is shown there is a view: a terminal of its own that is attached to the agent's. Herdr ends a terminal when its
//! tab is closed, and says once and for all which terminal it belongs below. An agent has to outlive a tab, and the
//! Foreman's terminal changes with every restart. A view may end at any time, and the next one is as good.

use super::wire::{Line, Terminal};
use super::{Limits, TerminalError};
use crate::run::{CommandRunner, RunOptions};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// The program that asks the app, looked for on the person's `PATH`.
pub const APP_PROGRAM: &str = "herdr-app";
/// Whose view it is, as `owner` of [`Terminals`](super::Terminals), and of which agent.
const OWNER: &str = "hopper.viewer";
const VIEW: &str = "hopper.view";
/// The app gives a terminal with this label a tab in that workspace.
const SPACE: &str = "herdr.space";
const APPEARING: Duration = Duration::from_secs(10);

/// One view of an agent, and the program that shows it.
#[derive(Debug, Clone, Copy)]
pub struct View<'a> {
    /// The agent's id. There is one view of an agent on its own, and one below its Foreman's.
    pub of: &'a str,
    /// As [`Start::name`](super::Start::name).
    pub name: &'a str,
    pub program: &'a [String],
    pub cwd: &'a Path,
    pub env: &'a BTreeMap<String, String>,
}

/// The terminal of Herdr's that this process runs in.
#[derive(Debug, Clone)]
pub struct Window {
    socket: PathBuf,
    terminal: String,
    owner: String,
    limits: Limits,
}

impl Window {
    /// `None` in any other terminal. `var` reads an environment variable.
    pub fn around(owner: &str, var: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        let set = |name: &str| var(name).filter(|value| !value.is_empty());
        Some(Self {
            socket: set("HC_TERMINAL_SOCKET")?.into(),
            terminal: set("HC_TERMINAL_ID")?.into_string().ok()?,
            owner: owner.to_owned(),
            limits: Limits::default(),
        })
    }

    /// Gives the person's workspace a tab with this view, or shows the one that is open already, in whichever workspace
    /// that is. `false` when no workspace of the app shows this terminal, for example because the app does not run.
    pub fn show(
        &self,
        runner: &dyn CommandRunner,
        view: &View<'_>,
        title: &str,
    ) -> Result<bool, TerminalError> {
        let Some(space) = self.space(runner) else {
            return Ok(false);
        };
        let mut line = self.connect()?;
        let open = |line: &mut Line| -> Result<Option<String>, TerminalError> {
            let all = self.views(line)?;
            let mut own = all
                .into_iter()
                .filter(|(of, below, _)| of == view.of && !below);
            Ok(own.next().map(|(_, _, address)| address))
        };
        let (address, is_new) = match open(&mut line)? {
            Some(address) => (address, false),
            None => match self.run(&mut line, view, &json!({ "no_parent": true }), Some(&space)) {
                Ok(address) => (address, true),
                // Somebody else was faster.
                Err(why) => (open(&mut line)?.ok_or(why)?, false),
            },
        };
        // The app hears of a terminal a moment after it is there.
        let end = Instant::now() + APPEARING;
        let tab = loop {
            let shown = listed(runner).and_then(|all| tab_of(&all, &address).map(|(_, tab)| tab));
            match shown {
                Some(tab) => break tab,
                None if Instant::now() < end => thread::sleep(Duration::from_millis(100)),
                None => {
                    return Err(TerminalError::Refused(
                        "its app does not show the new tab".to_owned(),
                    ));
                }
            }
        };
        if is_new {
            // How the tab looks is no reason to fail.
            let _ = tell(runner, "tab.rename", &json!({ "id": tab, "name": title }));
            let _ = tell(runner, "tab.move", &json!({ "id": tab, "index": 1 }));
        }
        tell(runner, "pane.focus", &json!({ "terminal": address })).map(|()| true)
    }

    /// Makes sure that each of these has a view listed below this terminal. They end with it.
    pub fn nest(&self, views: &[View<'_>]) -> Result<(), TerminalError> {
        let mut line = self.connect()?;
        let open = self.views(&mut line)?;
        for view in views {
            let is_open = |(of, below, _): &(String, bool, String)| of == view.of && *below;
            if !open.iter().any(is_open) {
                self.run(&mut line, view, &json!({ "parent": self.terminal }), None)?;
            }
        }
        Ok(())
    }

    fn connect(&self) -> Result<Line, TerminalError> {
        Line::open(&self.socket, self.limits.answer)
    }

    /// The open views: of which agent, whether it is below another one, and its address.
    fn views(&self, line: &mut Line) -> Result<Vec<(String, bool, String)>, TerminalError> {
        let asked = json!({ "labels": { OWNER: self.owner } });
        let mut answer = line.ask("terminal.list", asked, self.limits.answer)?;
        let Value::Array(found) = answer["terminals"].take() else {
            return Err(TerminalError::Unintelligible(
                "a list without terminals".into(),
            ));
        };
        let view = |raw: Value| {
            let below = raw["parent"].is_string();
            let mut terminal = Terminal::read(raw).ok()?;
            if terminal.has_ended() || terminal.labels.get(OWNER) != Some(&self.owner) {
                return None;
            }
            Some((terminal.labels.remove(VIEW)?, below, terminal.address))
        };
        Ok(found.into_iter().filter_map(view).collect())
    }

    fn run(
        &self,
        line: &mut Line,
        view: &View<'_>,
        place: &Value,
        space: Option<&str>,
    ) -> Result<String, TerminalError> {
        let mut asked = json!({
            "argv": view.program,
            "cwd": view.cwd,
            "env": view.env,
            "labels": { OWNER: self.owner, VIEW: view.of },
            "name": view.name,
            "no_notify": true,
            // One that has ended leaves nothing behind.
            "rm": true,
            "size": { "cols": 120, "rows": 40 },
        });
        for (key, value) in place.as_object().into_iter().flatten() {
            asked[key] = value.clone();
        }
        if let Some(space) = space {
            asked["labels"][SPACE] = json!(space);
        }
        let mut answer = line.ask("terminal.run", asked.clone(), self.limits.answer);
        if matches!(&answer, Err(failure) if failure.is("name_taken")) {
            let id = view.of;
            asked["name"] = json!(format!(
                "{}-{}",
                view.name,
                &id[id.len().saturating_sub(4)..]
            ));
            answer = line.ask("terminal.run", asked, self.limits.answer);
        }
        Ok(Terminal::read(answer?)?.address)
    }

    /// The workspace that shows this terminal.
    fn space(&self, runner: &dyn CommandRunner) -> Option<String> {
        tab_of(&listed(runner)?, &self.terminal).map(|(space, _)| space)
    }
}

/// Marks the view that this program runs in as one that needs a look, or takes that back. Without this it goes on showing
/// what its agent did last.
pub fn mark_trouble(is_there: bool) {
    let clear = "\x1b]7501;clear\x07";
    let trouble = if is_there {
        "\x1b]7501;state=error:app=hopper\x07"
    } else {
        ""
    };
    print!("{clear}{trouble}");
    let _ = std::io::stdout().flush();
}

/// Whether somebody presses Enter at this terminal within this time. Other keys are passed over.
#[allow(unsafe_code)]
pub fn has_pressed_enter(within: Duration) -> bool {
    let mut wanted = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: libc::POLLIN,
        revents: 0,
    };
    let limit = libc::c_int::try_from(within.as_millis()).unwrap_or(libc::c_int::MAX);
    // SAFETY: one live `pollfd` is passed with a count of one, and poll keeps no pointer to it.
    if unsafe { libc::poll(&raw mut wanted, 1, limit) } < 1 {
        return false;
    }
    // A terminal hands over a whole line at a time.
    match std::io::stdin().read_line(&mut String::new()) {
        Ok(1..) => true,
        // It is closed, and answers at once from now on.
        _ => {
            thread::sleep(within);
            false
        }
    }
}

/// Everything that the app shows. `None` when it does not run or is not there.
fn listed(runner: &dyn CommandRunner) -> Option<Value> {
    let out = runner.run(APP_PROGRAM, &["ls"], RunOptions::default());
    (out.code == 0)
        .then(|| serde_json::from_str(&out.stdout).ok())
        .flatten()
}

/// The workspace on this machine and the tab that a terminal is in.
fn tab_of(all: &Value, terminal: &str) -> Option<(String, String)> {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    list(&all["spaces"])
        .iter()
        .filter(|space| space["machine"].is_null())
        .find_map(|space| {
            let tabs = list(&space["tabs"]);
            let tab = tabs.iter().find(|tab| {
                list(&tab["terminals"])
                    .iter()
                    .any(|shown| shown["terminal"] == terminal)
            })?;
            Some((space["id"].as_str()?.into(), tab["id"].as_str()?.into()))
        })
}

fn tell(runner: &dyn CommandRunner, what: &str, args: &Value) -> Result<(), TerminalError> {
    let out = runner.run(
        APP_PROGRAM,
        &["do", what, &args.to_string()],
        RunOptions::default(),
    );
    if out.code == 0 {
        return Ok(());
    }
    let why = if out.stderr.trim().is_empty() {
        out.stdout
    } else {
        out.stderr
    };
    Err(TerminalError::Refused(why.trim().to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_is_found_in_its_workspace_and_not_on_another_machine() {
        let space = |id: &str, machine: Value, terminal: &str| {
            json!({ "id": id, "machine": machine, "tabs": [
                { "id": "other", "terminals": [] },
                { "id": format!("{id}-tab"), "terminals": [{ "terminal": terminal }] },
            ]})
        };
        let all = json!({ "spaces": [
            space("far", json!("vps"), "t2"),
            space("one", Value::Null, "t1"),
            space("two", Value::Null, "t2"),
        ]});
        assert_eq!(tab_of(&all, "t2"), Some(("two".into(), "two-tab".into())));
        assert_eq!(tab_of(&all, "t3"), None);
        assert_eq!(tab_of(&json!({ "error": "no window" }), "t1"), None);
    }

    #[test]
    fn any_other_terminal_is_no_window() {
        let var = |name: &str| (name == "HC_TERMINAL_ID").then(|| "t1".into());
        assert!(Window::around("me", var).is_none());
    }
}
