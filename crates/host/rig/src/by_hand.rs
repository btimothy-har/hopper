use crate::{Agent, PATIENCE, Rig, kill, programs_in, until, until_or};
use hopper_engine::Command;
use hopper_fake_engine::Script;
use hopper_fake_engine::terminal::Terminal;
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const READY: &[&str] = &["idle", "done"];

/// Runs a command as a person does, in a terminal of theirs. That one belongs to no core, and names another one.
///
/// It ends with the test, however that ends, since the terminal closes then.
fn types(rig: &Rig, folder: &Path, args: &[&str]) -> Terminal {
    runs(rig, folder, &rig.program.display().to_string(), args)
}

fn runs(rig: &Rig, folder: &Path, program: &str, args: &[&str]) -> Terminal {
    let command = Command {
        program: program.to_owned(),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        env: Vec::new(),
    };
    let path = format!("{}:{}", Gate::folder(rig).display(), rig.env.vars()["PATH"]);
    let name = rig.folder.file_name().expect("a name").to_string_lossy();
    let env = rig.env.clone();
    let env = env.with(&[("HC_SESSION", &format!("{name}-another")), ("PATH", &path)]);
    let env = env
        .vars()
        .iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
    Terminal::run(&command, folder, env)
}

/// Stands before the core's program for a person's commands, and holds an `attach` back for as long as the gate is shut.
const GATE: &str = r#"#!/bin/sh
here=$(dirname "$0")
if [ "$1" = attach ] && [ -e "$here/shut" ]; then
    : >"$here/held"
    while [ -e "$here/shut" ]; do sleep 0.05; done
fi
PATH=${PATH#*:} exec "$(basename "$0")" "$@"
"#;

/// Brings about the time in which a person's terminal is on no agent's, which is short unless the machine is slow.
struct Gate(PathBuf);

impl Gate {
    fn folder(rig: &Rig) -> PathBuf {
        rig.folder.join("gate")
    }

    /// Made before the first command of a person, whose `PATH` names it.
    fn new(rig: &Rig) -> Self {
        let folder = Self::folder(rig);
        std::fs::create_dir_all(&folder).expect("a folder");
        let program = folder.join(hopper_host::terminals::CORE_PROGRAM);
        std::fs::write(&program, GATE).expect("a file");
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(program, mode).expect("a mode");
        Self(folder)
    }

    fn shut(&self) {
        std::fs::write(self.0.join("shut"), "").expect("a file");
    }

    /// Waits until an `attach` is held back. The one before it is gone by then.
    fn holds(&self) {
        until("an attach that is held back", || {
            self.0.join("held").exists().then_some(())
        });
    }

    fn open(&self) {
        std::fs::remove_file(self.0.join("shut")).expect("it was shut");
    }
}

fn shows(terminal: &mut Terminal, words: &str) {
    until(&format!("{words:?}"), || {
        let output = terminal.output();
        if output.contains(words) {
            return Some(());
        }
        assert!(
            terminal.is_running(),
            "it ended without {words:?}:\n{output}"
        );
        None
    });
}

/// The last that a terminal showed, with what draws the screen spelled out.
fn last_of(terminal: &Terminal) -> String {
    let shown = terminal.output();
    let from = shown.char_indices().rev().nth(1500);
    format!("{:?}", &shown[from.map_or(0, |(at, _)| at)..])
}

/// Waits for the command to end, and answers with what its terminal shows.
fn ends(terminal: &mut Terminal) -> String {
    let end = Instant::now() + PATIENCE;
    while terminal.is_running() {
        let shown = last_of(terminal);
        assert!(Instant::now() < end, "it goes on: {shown}");
        std::thread::sleep(Duration::from_millis(50));
    }
    // The last of it may still be on its way.
    std::thread::sleep(Duration::from_millis(200));
    terminal.output()
}

/// Has the agent say something by typing, and waits until it did.
fn has_it_say(terminal: &mut Terminal, agent: &Agent<'_>, words: &str) {
    types_line(terminal, agent, words);
    says(terminal, agent, words);
}

/// Types a line and Enter as soon as the agent takes them, also when this terminal is not on it yet.
///
/// An engine may say that it is idle a moment before it takes an Enter. One that has answered a post takes it.
fn types_line(terminal: &mut Terminal, agent: &Agent<'_>, words: &str) {
    agent.reaches(READY);
    agent.answers(&format!("ready for {words}"));
    until("a terminal that hands on keys as they are pressed", || {
        terminal.is_raw().then_some(())
    });
    terminal.press(&format!("{}\r", Script::say(words).words()));
}

fn says(terminal: &Terminal, agent: &Agent<'_>, words: &str) {
    let look = || {
        let said = |entry: &serde_json::Value| entry["kind"] == "said" && entry["text"] == words;
        agent.transcript().iter().any(said).then_some(())
    };
    until_or(&format!("the agent says {words:?}"), look, || {
        format!(
            "the person's terminal: {}\nthe agent: {}",
            last_of(terminal),
            agent.explain()
        )
    });
}

/// A person works from a terminal, and never needs the browser: the Foreman of the repository they are in, an Operator,
/// a restart in between, an agent that ended, and a folder outside git.
pub fn by_hand(rig: &Rig) {
    let server = rig.serve();
    let gate = Gate::new(rig);
    let inside = rig.repository.join("deep/inside");
    std::fs::create_dir_all(&inside).expect("a folder");
    let agents = || {
        let all = server.get("/api/v1/agents");
        all["agents"].as_array().expect("a list").clone()
    };

    // Nothing is open yet, and this is somewhere inside the repository.
    let mut terminal = types(rig, &inside, &["open"]);
    let id = until("the floor", || {
        Some(agents().first()?["person"]["agent_id"].as_str()?.to_owned())
    });
    let floor = server.agent(&id);
    assert_eq!(
        floor.now()["worksite"],
        rig.repository.display().to_string()
    );
    has_it_say(&mut terminal, &floor, "typed one");

    // A restart brings the person along, with what they type before their terminal is on the agent's new one.
    gate.shut();
    floor.act("/restart");
    gate.holds();
    types_line(&mut terminal, &floor, "typed two");
    gate.open();
    says(&terminal, &floor, "typed two");

    // Leaving leaves the agent as it is, and coming back is the same command.
    let own = rig.floor_folder().expect("a checkout");
    let working = rig.lasting_programs(&own);
    terminal.press("\x1c");
    let said = ends(&mut terminal);
    assert!(
        said.contains("goes on. `hopper open` brings you back"),
        "{said}"
    );
    assert_eq!(rig.lasting_programs(&own).staying, working.staying);
    let mut terminal = types(rig, &rig.repository, &["open"]);
    has_it_say(&mut terminal, &floor, "typed three");

    // Its program is killed, and Hopper starts it again. This terminal goes on with it, in the same conversation.
    kill(&working.all);
    until("another program", || {
        let now = programs_in(&own);
        (!now.is_empty() && !now.iter().any(|pid| working.all.contains(pid))).then_some(())
    });
    has_it_say(&mut terminal, &floor, "typed four");
    let all = floor.transcript();
    assert!(
        all.iter().any(|entry| entry["text"] == "typed one"),
        "{all:#?}"
    );
    terminal.press("\x1c");
    ends(&mut terminal);

    let job = server.open_job(&rig.repository, "fix it");
    let mut terminal = types(rig, &rig.folder, &["open", "fix it"]);
    has_it_say(&mut terminal, &job, "typed to an operator");
    // Nobody but a Foreman or the person starts an Operator again, which is said.
    kill(&programs_in(&job.folder()));
    let said = ends(&mut terminal);
    assert!(
        said.contains("`hopper open 'fix it'` starts it again"),
        "{said}"
    );
    let mut terminal = types(rig, &rig.folder, &["open", "fix it"]);
    until("it starts again", || {
        (job.now()["state"] != "ended").then_some(())
    });
    has_it_say(&mut terminal, &job, "typed to it again");
    terminal.press("\x1c");
    let said = ends(&mut terminal);
    assert!(
        said.contains("`hopper open 'fix it'` brings you back"),
        "{said}"
    );
    let said = ends(&mut types(rig, &rig.folder, &["open", "gone"]));
    assert!(said.contains("`hopper jobs` lists them"), "{said}");
    let said = ends(&mut types(rig, &rig.folder, &["jobs"]));
    let line = said.lines().find(|line| line.starts_with("fix it"));
    assert!(line.is_some_and(|line| line.contains("at rest")), "{said}");

    // The names are to be read, also in a list of the core's own.
    let listed = rig.command("herdr-core").args(["ls", "--json"]).output();
    let listed = String::from_utf8(listed.expect("run the core").stdout).expect("text");
    for name in ["foreman-repository", "job-fix-it"] {
        assert!(listed.contains(&format!("\"{name}\"")), "{listed}");
    }

    // No repository. The one with this code is around everything but the temporary folder.
    let plain = rig.folder.join("notes");
    std::fs::create_dir_all(&plain).expect("a folder");
    let mut terminal = types(rig, &plain, &["open"]);
    let id = until("the other floor", || {
        let all = agents();
        let other = all
            .iter()
            .find(|a| a["worksite"] == plain.display().to_string())?;
        Some(other["person"]["agent_id"].as_str()?.to_owned())
    });
    has_it_say(&mut terminal, &server.agent(&id), "typed outside git");
    shows(&mut terminal, "typed outside git");
}

/// Runs a command as a shell does, and says whether the terminal's mode is as it was before. macOS notes `pendin` there by
/// itself, until the next key is read.
const LOOKS_AFTER: &str = r#"trap : INT
mode() { stty -a | sed 's/-*pendin//'; }
before=$(mode)
"$0" "$@"
if [ "$(mode)" = "$before" ]; then echo "mode kept"; else echo "mode changed"; mode; fi"#;

/// Whoever stops waiting for an agent's terminal with Ctrl+C, or leaves the agent, has their own terminal as it was.
pub fn leaves_the_mode(rig: &Rig) {
    let server = rig.serve();
    let gate = Gate::new(rig);
    let program = rig.program.display().to_string();
    let opens = || {
        let args = ["-c", LOOKS_AFTER, &program, "open"];
        runs(rig, &rig.repository, "/bin/sh", &args)
    };

    gate.shut();
    let mut terminal = opens();
    gate.holds();
    assert!(terminal.is_raw(), "keys would not stay as they are pressed");
    terminal.interrupt();
    let said = ends(&mut terminal);
    assert!(said.contains("mode kept"), "{said}");
    gate.open();

    let mut terminal = opens();
    let all = server.get("/api/v1/agents");
    let id = all["agents"][0]["person"]["agent_id"].as_str();
    has_it_say(&mut terminal, &server.agent(id.expect("a floor")), "typed");
    terminal.press("\x1c");
    let said = ends(&mut terminal);
    assert!(said.contains("brings you back"), "{said}");
    assert!(said.contains("mode kept"), "{said}");
}

/// A person with two terminals: one that is on the Foreman, and one that the gate holds back before its `attach`. They
/// last as long as what this answers with.
#[cfg(test)]
pub(crate) fn a_person_at_two_terminals(rig: &Rig, server: &crate::Server) -> [Terminal; 2] {
    let gate = Gate::new(rig);
    let mut attached = types(rig, &rig.repository, &["open"]);
    let id = until("the floor", || {
        let all = server.get("/api/v1/agents");
        Some(all["agents"][0]["person"]["agent_id"].as_str()?.to_owned())
    });
    has_it_say(&mut attached, &server.agent(&id), "typed");
    gate.shut();
    let held = types(rig, &rig.repository, &["open"]);
    gate.holds();
    [attached, held]
}

/// Stands in for Herdr's app. Every terminal has a tab in one workspace, and what it is told ends up in a file.
const APP: &str = r#"#!/bin/sh
here=$(dirname "$0")
if [ "$1" = ls ]; then cat "$here/shown.json"; else echo "$2 $3" >>"$here/told"; echo '{"ok":true}'; fi
"#;

/// In a workspace of Herdr's app, the Foreman gets a tab with its Operators listed below it. The list follows the
/// Jobs, and closing the tab ends no agent.
pub fn in_a_workspace(rig: &Rig) {
    let server = rig.serve();
    let bin = rig.folder.join("app");
    std::fs::create_dir_all(&bin).expect("a folder");
    let tab = |n: i32| {
        let terminal = json!({ "terminal": format!("t{n}") });
        json!({ "id": format!("tab{n}"), "terminals": [terminal] })
    };
    let tabs: Vec<Value> = (1..60).map(tab).collect();
    let shown = json!({ "spaces": [{ "id": "work", "machine": null, "tabs": tabs }] });
    std::fs::write(bin.join("shown.json"), shown.to_string()).expect("a file");
    std::fs::write(bin.join("herdr-app"), APP).expect("a file");
    let mode = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(bin.join("herdr-app"), mode).expect("a mode");
    let core = |args: &[&str]| {
        let path = format!("{}:{}", bin.display(), rig.env.vars()["PATH"]);
        let mut command = rig.command("herdr-core");
        let out = command.args(args).env("PATH", path).output();
        let out = out.expect("run the core");
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).expect("text")
    };
    let live = || {
        let all: Value = serde_json::from_str(&core(&["ls", "--json"])).expect("JSON");
        all["terminals"].as_array().expect("a list").clone()
    };
    // The one view of a Foreman, and the names below it.
    let views = || {
        let all = live();
        let mut tops = all.iter().filter(|t| {
            let name = t["name"].as_str().unwrap_or_default();
            name.starts_with("view-") && t["parent"].is_null()
        });
        let top = tops.next()?["address"].as_str()?.to_owned();
        assert!(tops.next().is_none(), "{all:#?}");
        let below = all.iter().filter(|t| t["parent"] == top.as_str());
        let mut names: Vec<String> = below
            .map(|t| t["name"].as_str().expect("a name").to_owned())
            .collect();
        names.sort_unstable();
        Some((top, names))
    };
    let lists = |names: &[&str]| {
        until_or(
            &format!("a list of {names:?}"),
            || {
                views()
                    .filter(|(_, found)| found == names)
                    .map(|(top, _)| top)
            },
            || format!("{:#?}", live()),
        )
    };
    let told = || std::fs::read_to_string(bin.join("told")).unwrap_or_default();

    let folder = rig.repository.display().to_string();
    let mut person = vec!["run", "--bg", "--no-parent", "--name", "person"];
    person.extend(["--cwd", &folder, "--", "/bin/sh"]);
    core(&person);
    let open = format!(
        "PATH='{}':$PATH '{}' open",
        bin.display(),
        rig.program.display()
    );
    let opens = || {
        let before = told().matches("pane.focus").count();
        core(&["send", "person", &open]);
        until("the tab is shown", || {
            (told().matches("pane.focus").count() > before).then_some(())
        });
    };

    opens();
    let first = lists(&[]);
    assert!(
        told().contains(&format!("{{\"terminal\":\"{first}\"}}")),
        "{}",
        told()
    );
    let all = server.get("/api/v1/agents");
    let id = all["agents"][0]["person"]["agent_id"].as_str();
    let floor = server.agent(id.expect("a foreman"));
    floor.reaches(READY);
    let swift = server.open_job(&rig.repository, "swift");
    let tern = server.open_job(&rig.repository, "Red tern");
    lists(&["red-tern", "swift"]);
    // The same tab again, and no second one.
    opens();
    assert_eq!(lists(&["red-tern", "swift"]), first);

    // The Foreman's new terminal, and the end of an Operator, leave the list as it is.
    floor.act("/restart");
    floor.reaches(READY);
    swift.reaches(READY);
    kill(&programs_in(&swift.folder()));
    until("the operator has ended", || {
        (swift.now()["state"] == "ended").then_some(())
    });
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(lists(&["red-tern", "swift"]), first);
    assert_eq!(
        swift.now()["state"],
        "ended",
        "a view starts no operator by itself"
    );
    let looks = |name: &str| {
        let all = live();
        let view = all.iter().find(|t| t["name"] == name).expect("a view");
        view["status"].as_str().unwrap_or_default().to_owned()
    };
    assert_eq!(looks("swift"), "error");
    // Enter in its view does.
    core(&["keys", "swift", "enter"]);
    until("the operator is back", || {
        (swift.now()["state"] != "ended").then_some(())
    });
    until("its view shows that", || {
        (looks("swift") == "idle").then_some(())
    });
    tern.act("/close");
    assert_eq!(lists(&["swift"]), first);

    // A closed tab ends the views and nothing else, and the next one shows the same.
    // The core says that it is gone, which is as it should be.
    let _ = rig.command("herdr-core").args(["kill", &first]).output();
    until("the views are gone", || views().is_none().then_some(()));
    floor.reaches(READY);
    swift.reaches(READY);
    opens();
    assert_ne!(lists(&["swift"]), first);
}

/// A person's terminal on a job, which hands on keys as they are pressed.
pub(crate) fn opens(rig: &Rig, job: &str) -> Terminal {
    Gate::new(rig);
    let terminal = types(rig, &rig.repository, &["open", job]);
    until("a terminal that hands on keys as they are pressed", || {
        terminal.is_raw().then_some(())
    });
    terminal
}
