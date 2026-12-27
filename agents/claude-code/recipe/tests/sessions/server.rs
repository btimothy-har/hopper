//! Real Claude Code in the built server, in real terminals that nobody is attached to.

use crate::support;
use crate::support::model::THE_LAST;
use hopper_claude_code::Recipe;
use hopper_fake_engine::contract;
use hopper_fake_engine::{Script, Step};
use hopper_rig::{
    AfterStop, Agent, Binary, Rig, Server, gone, is_running, programs_in, server_tests, until,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// With Claude Code's own folder.
fn rig() -> Option<(Rig, Arc<contract::Rig>)> {
    let (own, _) = support::set_up(&json!({}))?;
    let text = |value: &std::ffi::OsStr| value.to_str().expect("text").to_owned();
    let env: Vec<_> = own.env.iter().map(|(k, v)| (text(k), text(v))).collect();
    // A server that the system keeps running knows only what a login shell and the person's files say.
    let model = env
        .iter()
        .filter(|(name, _)| name.starts_with("ANTHROPIC_"));
    let model: BTreeMap<_, _> = model.cloned().collect();
    let settings = own.folder.join("home/.claude/settings.json");
    std::fs::write(settings, json!({ "env": model }).to_string()).expect("settings");
    let own = Arc::new(own);
    let rig = Rig::new(Binary::AsItShips, Recipe::NAME, &env, own.clone())?;
    // On a Mac it keeps the machine awake with a helper that it starts and ends by itself.
    let rig = rig.comes_and_goes(&["caffeinate"]);
    // The person trusts their repository and the test's folder. Nothing says so for the copies of a repository.
    let file = own.folder.join("home/.claude.json");
    let known = std::fs::read_to_string(&file).expect("what it knows");
    let mut known: Value = serde_json::from_str(&known).expect("JSON");
    for folder in [&rig.repository, &rig.folder] {
        known["projects"][folder.display().to_string()] = json!({"hasTrustDialogAccepted": true});
    }
    std::fs::write(file, known.to_string()).expect("a file");
    Some((rig, own))
}

server_tests!(rig, AfterStop::WaitsForTyping);

fn shell(command: &str) -> Step {
    Step::Call {
        tool: "Bash".to_owned(),
        arguments: json!({"command": command, "description": "A test"}),
    }
}

const COMMIT: &str = "echo new > new.txt; git add new.txt; \
     git -c user.name=t -c user.email=t@example.com commit -qm New";

#[test]
fn a_closed_job_leaves_what_its_subagent_did_on_a_branch_and_no_copy() {
    let Some((rig, _own)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let folder = job.folder();
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([shell(COMMIT)], "Changed it.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let delegate = Step::Call {
        tool: "Agent".to_owned(),
        arguments: task,
    };
    job.tell(&Script::then_say(
        [shell("git branch by-hand"), delegate],
        "handed out",
    ));
    job.said_once("handed out");
    // The server clears away what is written down here, once nobody has used it for long. An older git writes nothing.
    let state = folder.ancestors().nth(3).expect("the server's own folder");
    let record = std::fs::read_to_string(state.join("touched.log")).unwrap_or_default();
    if record.contains("\"by-hand\"") {
        assert!(record.contains("\"worktree-agent-"), "{record}");
    }
    let theirs = rig.repository.join(".claude");
    assert!(
        !theirs.exists(),
        "a copy was made in the person's own folder"
    );
    let closed = job.act("/close");
    assert_eq!(closed["state"], "closed", "{closed}");
    assert!(!folder.exists());

    let git = |args: &[&str]| rig.git(&rig.repository, args);
    let worktrees = git(&["worktree", "list"]);
    assert!(
        !worktrees.contains(&folder.display().to_string()),
        "{worktrees}"
    );
    let branches = git(&["branch", "--format=%(refname:short)"]);
    let has_it = |branch: &&str| git(&["ls-tree", "--name-only", branch]).contains("new.txt");
    assert_eq!(branches.lines().filter(has_it).count(), 1, "{branches}");
}

/// A command that goes on for this long, and says in a file which process it is.
fn lasting(seconds: u32, pid: &Path) -> String {
    format!("echo $$ > '{}'; sleep {seconds}; true", pid.display())
}

fn beside(command: &str) -> Step {
    let arguments = json!({"command": command, "description": "A test", "run_in_background": true});
    Step::Call {
        tool: "Bash".to_owned(),
        arguments,
    }
}

fn subagent(command: &str) -> Step {
    let arguments = json!({
        "description": "A test",
        "prompt": Script::then_say([shell(command)], "Did it.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    Step::Call {
        tool: "Agent".to_owned(),
        arguments,
    }
}

fn pid_in(file: &Path) -> u32 {
    until("a process id", || {
        std::fs::read_to_string(file).ok()?.trim().parse().ok()
    })
}

#[test]
fn an_agent_works_until_what_it_left_running_has_ended_and_a_closed_job_leaves_nothing() {
    let Some((rig, _own)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let file = |name: &str| rig.folder.join(name);
    let says = |words: &str| {
        let entries = job.transcript();
        entries.iter().any(|entry| entry["text"] == words)
    };

    for (name, step) in [
        ("command", beside(&lasting(4, &file("command")))),
        ("subagent", subagent(&lasting(4, &file("subagent")))),
    ] {
        job.tell(&Script::then_say([step], name));
        let pid = pid_in(&file(name));
        until("the end of the turn", || says(name).then_some(()));
        let since = Instant::now();
        job.reaches(&["idle", "done"]);
        assert!(!is_running(pid), "{name}: at rest while it ran");
        assert!(since.elapsed() > Duration::from_secs(1), "{name}");
    }

    let both = [
        beside(&lasting(300, &file("own"))),
        subagent(&lasting(300, &file("its"))),
    ];
    job.tell(&Script::then_say(both, "left both"));
    let pids = ["own", "its"].map(|name| pid_in(&file(name)));
    until("the end of the turn", || says("left both").then_some(()));
    assert!(pids.iter().all(|pid| is_running(*pid)));
    let closed = job.act("/close");
    assert_eq!(closed["state"], "closed", "{closed}");
    assert!(!pids.iter().any(|pid| is_running(*pid)));
}

/// The person's Stop during a turn and between turns, each with a command and a subagent beside it.
#[test]
fn a_stopped_agent_leaves_nothing_running_and_goes_on_in_its_conversation() {
    let Some((rig, _own)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    job.answers("before");
    let says = |words: &str| {
        let entries = job.transcript();
        entries.iter().any(|entry| entry["text"] == words)
    };

    for during in [true, false] {
        let file = |name: &str| rig.folder.join(format!("{name}-{during}"));
        let mut names = vec!["command", "subagent"];
        let mut steps = vec![
            beside(&lasting(300, &file("command"))),
            subagent(&lasting(300, &file("subagent"))),
        ];
        if during {
            names.push("turn");
            // It ends for no polite signal, and neither do its children.
            let deaf = format!("trap '' HUP TERM; {}", lasting(300, &file("turn")));
            steps.push(shell(&deaf));
        }
        let last = format!("the turn is over {during}");
        job.tell(&Script::then_say(steps, &last));
        let mut pids: Vec<_> = names.iter().map(|name| pid_in(&file(name))).collect();
        if !during {
            until("the end of the turn", || says(&last).then_some(()));
        }
        let stay = rig.that_stay(&job.folder());
        assert!(!stay.is_empty(), "no program of the agent");
        assert!(gone(&stay).is_empty(), "{:?} of {stay:?}", gone(&stay));
        assert!(pids.iter().all(|pid| is_running(*pid)), "{pids:?}");
        // After the Stop one that only passes through has to be gone too.
        pids.extend(programs_in(&job.folder()));

        assert_eq!(job.act("/stop")["state"], "stopped");
        let left: Vec<_> = pids.iter().filter(|pid| is_running(**pid)).collect();
        assert!(left.is_empty(), "{left:?} of {pids:?}");

        let after = format!("after the stop {during}");
        let waits = job.tell(&Script::say(&after));
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(job.now()["state"], "stopped");
        job.progress(waits, "posted");
        job.act("/restart");
        job.progress(waits, "taken");
        job.said_once(&after);
        assert!(says("before"), "the same conversation");
    }
}

fn ours(tool: &str, arguments: Value) -> Step {
    Step::Call {
        tool: tool.to_owned(),
        arguments,
    }
}

/// Files a ticket and puts it into the queue.
fn ticket(server: &Server, rig: &Rig) -> i64 {
    let worksite = rig.repository.display().to_string();
    let wanted = json!({"worksite": worksite, "title": "T", "body": "Do it.", "key": "1"});
    let filed = server.post("/api/v1/tickets", &wanted);
    let number = filed["number"].as_i64().expect("a number");
    let site = worksite.replace('/', "%2F");
    let act = format!("/api/v1/tickets/{number}/act?worksite={site}");
    server.post(&act, &json!({"action": "promote"}));
    number
}

/// What each call of `end_step` came to, and whether it was refused.
fn step_ends(job: &Agent<'_>) -> Vec<(String, bool)> {
    let entries = job.transcript();
    let calls = entries
        .iter()
        .filter(|entry| entry["tool"] == "mcp__hopper__end_step");
    let returned = calls.filter_map(|call| {
        let mut all = entries.iter();
        all.find(|entry| entry["kind"] == "returned" && entry["call"] == call["call"])
    });
    returned
        .map(|entry| {
            let text = entry["text"].as_str().unwrap_or_default().to_owned();
            (text, entry["failed"] == true)
        })
        .collect()
}

#[test]
fn a_step_does_not_end_while_something_still_runs() {
    let Some((rig, _own)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let number = ticket(&server, &rig);
    let holds = json!([{"number": 1, "result": "holds", "how": "seen"}]);
    let passes = json!({"criteria": holds, "goals": holds, "breaks": [], "fixes": []});
    let criterion = Script::say(&passes.to_string()).words();
    let step = json!({"kind": "build", "goal": "Build it", "criteria": [criterion]});
    let blueprint = json!({"goals": ["It works"], "tickets": [number], "steps": [step]});
    let end = || ours("end_step", json!({"step": 1, "result": "Built it"}));
    let steps = [
        ours(
            "act_on_ticket",
            json!({"number": number, "action": "claim"}),
        ),
        ours("file_blueprint", blueprint),
        subagent(&lasting(6, &rig.folder.join("its"))),
        beside(&lasting(300, &rig.folder.join("own"))),
        end(),
        ours("TaskStop", json!({"task_id": THE_LAST})),
        end(),
    ];
    job.tell(&Script::then_say(steps, "waits"));
    until("the end of the turn", || {
        (step_ends(&job).len() == 2).then_some(())
    });
    job.reaches(&["idle", "done"]);
    let ends = step_ends(&job);
    let ids = |text: &str| {
        let list = text.split_once("background: ").map(|(_, rest)| rest);
        let list = list.and_then(|rest| rest.split_once(". ")).expect("a list");
        list.0.split(", ").count()
    };
    assert!(ends[0].1 && ends[1].1, "{ends:?}");
    assert_eq!((ids(&ends[0].0), ids(&ends[1].0)), (2, 1), "{ends:?}");
    assert!(ends[1].0.contains("Then end the step again"), "{ends:?}");

    job.tell(&Script::then_say([end()], "handed over"));
    until("a third try", || (step_ends(&job).len() == 3).then_some(()));
    let last = &step_ends(&job)[2];
    assert!(!last.1 && last.0.contains("passed its check"), "{last:?}");

    // One that forgets the number is not taken for a session from before there was one.
    let forgets = ours("end_step", json!({"result": "Built it"}));
    job.tell(&Script::then_say([forgets], "forgot"));
    until("a fourth try", || {
        (step_ends(&job).len() == 4).then_some(())
    });
    let last = &step_ends(&job)[3];
    assert!(
        last.1 && last.0.contains("missing field `step`"),
        "{last:?}"
    );
}
