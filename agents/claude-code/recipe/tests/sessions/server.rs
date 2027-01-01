//! Real Claude Code in the built server, in real terminals that nobody is attached to.

use crate::support;
use crate::support::model::{Model, THE_LAST};
use hopper_claude_code::Recipe;
use hopper_fake_engine::{Script, Step};
use hopper_rig::{
    AfterStop, Agent, Binary, Rig, Server, gone, is_running, programs_in, server_tests, until,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// With the model that all of its agents ask.
fn rig() -> Option<(Rig, Model)> {
    let (own, model) = support::set_up(&json!({}))?;
    let text = |value: &std::ffi::OsStr| value.to_str().expect("text").to_owned();
    let env: Vec<_> = own.env.iter().map(|(k, v)| (text(k), text(v))).collect();
    // A server that the system keeps running knows only what a login shell and the person's files say.
    let asks = env
        .iter()
        .filter(|(name, _)| name.starts_with("ANTHROPIC_"));
    let asks: BTreeMap<_, _> = asks.cloned().collect();
    let settings = own.folder.join("home/.claude/settings.json");
    std::fs::write(settings, json!({ "env": asks }).to_string()).expect("settings");
    let known_to = own.folder.join("home/.claude.json");
    let rig = Rig::new(Binary::AsItShips, Recipe::NAME, &env, Arc::new(own))?;
    // On a Mac it keeps the machine awake with a helper that it starts and ends by itself.
    let rig = rig.comes_and_goes(&["caffeinate"]);
    // The person trusts their repository, also where a test renames it to, and the test's folder. Nothing says so for
    // the copies of a repository.
    let known = std::fs::read_to_string(&known_to).expect("what it knows");
    let mut known: Value = serde_json::from_str(&known).expect("JSON");
    let renamed = rig.folder.join("renamed");
    for folder in [&rig.repository, &renamed, &rig.folder] {
        known["projects"][folder.display().to_string()] = json!({"hasTrustDialogAccepted": true});
    }
    std::fs::write(known_to, known.to_string()).expect("a file");
    Some((rig, model))
}

server_tests!(rig, AfterStop::WaitsForTyping);

#[test]
fn a_new_hopper_with_nothing_chosen_runs_on_claude_code() {
    let Some((rig, model)) = rig() else {
        return;
    };
    let rig = rig.choosing_no_engine();
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(&["idle", "done"]);
    assert!(model.requests().is_empty(), "nobody has asked it anything");
    floor.answers("from the floor");
    // Only Claude Code was told where this model is.
    assert!(!model.requests().is_empty());
    let saved = server.get("/api/v1/settings");
    let all = json!({"foreman": Recipe::NAME, "operator": Recipe::NAME, "checker": Recipe::NAME});
    assert_eq!(saved["engines"], all);
    let worksite = rig.repository.display().to_string();
    assert_eq!(saved["worksite_engines"][worksite], all);
}

fn shell(command: &str) -> Step {
    Step::Call {
        tool: "Bash".to_owned(),
        arguments: json!({"command": command, "description": "A test"}),
    }
}

const COMMIT: &str = "echo new > new.txt; git add new.txt; \
     git -c user.name=t -c user.email=t@example.com commit -qm New";

/// Claude Code trusts a repository by its path. So it asks the person again after a new one, and Hopper does not answer
/// for them.
#[test]
fn a_foreman_goes_on_once_the_person_trusts_the_repository_in_its_new_place() {
    let Some((rig, _model)) = rig() else {
        return;
    };
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(&["idle", "done"]);
    floor.answers("before");
    let new = rig.folder.join("elsewhere");
    std::fs::rename(&rig.repository, &new).expect("renamed");
    let wanted = json!({"worksite": rig.repository, "folder": new});
    server.post("/api/v1/worksites/folder", &wanted);
    let asks = until("the question", || {
        let now = floor.now();
        (now["state"] == "blocked").then_some(now)
    });
    assert_eq!(asks["on"], "permission", "{asks}");
    assert!(floor.screen().contains("Trust this repository?"));
    let press = |key: &str| {
        let answer = server.ask("POST", &floor.path("/keys"), Some(&json!({"key": key})));
        assert_eq!(answer.status, 204, "{}", answer.body);
    };
    // It shows the question a moment before it hears a key.
    until("the other answer", || {
        let is_chosen = floor.screen().contains("❯ Yes");
        if !is_chosen {
            press("up");
            std::thread::sleep(Duration::from_millis(300));
        }
        is_chosen.then_some(())
    });
    press("enter");
    floor.reaches(&["idle", "done"]);
    floor.answers("after");
    floor.said_once("before");
}

#[test]
fn a_closed_job_leaves_what_its_subagent_did_on_a_branch_and_no_copy() {
    let Some((rig, _model)) = rig() else {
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
    subagent_that([shell(command)])
}

fn subagent_that(steps: impl Into<Vec<Step>>) -> Step {
    let arguments = json!({
        "description": "A test",
        "prompt": Script::then_say(steps, "Did it.").words(),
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
    let Some((rig, _model)) = rig() else {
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
    let Some((rig, _model)) = rig() else {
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

/// The copies of subagents in a Job's folder.
fn copies(job: &Agent<'_>) -> Vec<PathBuf> {
    copies_in(&job.folder())
}

fn copies_in(folder: &Path) -> Vec<PathBuf> {
    let folder = folder.join(".claude/worktrees");
    let inside = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let paths = inside.map(|entry| entry.path());
    paths.filter(|path| path.is_dir()).collect()
}

/// The file that keeps git from committing in a copy.
fn lock_of(rig: &Rig, copy: &Path) -> PathBuf {
    let own = rig.git(copy, &["rev-parse", "--absolute-git-dir"]);
    Path::new(own.trim()).join("index.lock")
}

/// The branch that a copy is on, which has the copy's name.
fn branch_of(copy: &Path) -> String {
    let name = copy.file_name().and_then(|name| name.to_str());
    format!("worktree-{}", name.expect("a name"))
}

/// Restarts a Job, sees that it does nothing by itself, and answers with what it reads together with its next post.
fn read_after_a_restart(job: &Agent<'_>, model: &Model, words: &str) -> String {
    let folder = job.folder().display().to_string();
    // Its Foreman asks the same model.
    let asked = || {
        let all = model
            .requests()
            .into_iter()
            .map(|request| request.to_string());
        all.filter(|request| request.contains(&folder))
            .collect::<Vec<_>>()
    };
    let before = asked().len();
    job.act("/restart");
    job.reaches(&["idle", "done"]);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(asked().len(), before, "a turn that nobody asked for");
    job.answers(words);
    asked()[before..].concat()
}

#[test]
fn what_a_subagent_had_not_committed_when_its_agent_was_ended_waits_on_a_branch() {
    let Some((rig, model)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);

    for (case, in_a_turn, is_stopped) in [
        ("stopped in a turn", true, true),
        ("stopped between turns", false, true),
        ("restarted in a turn", true, false),
    ] {
        let file = |name: &str| rig.folder.join(format!("{name} {case}"));
        let half = format!("echo half > half.txt; {}", lasting(300, &file("its")));
        let mut steps = vec![subagent(&half)];
        if in_a_turn {
            steps.push(shell(&lasting(300, &file("own"))));
        }
        let last = format!("handed out, {case}");
        job.tell(&Script::then_say(steps, &last));
        pid_in(&file("its"));
        if in_a_turn {
            pid_in(&file("own"));
        } else {
            let says = |entry: &Value| entry["text"] == last;
            until("the end of the turn", || {
                job.transcript().iter().any(says).then_some(())
            });
        }
        let copies_then = copies(&job);
        let [copy] = &copies_then[..] else {
            panic!("{case}: {copies_then:?}");
        };
        if is_stopped {
            job.act("/stop");
        }
        let read = read_after_a_restart(&job, &model, &format!("back again, {case}"));

        let branch = branch_of(copy);
        assert!(
            read.contains(&format!("git merge --squash {branch}")),
            "{case}"
        );
        let git = |args: &[&str]| rig.git(&rig.repository, args);
        assert_eq!(
            git(&["show", &format!("{branch}:half.txt")]).trim(),
            "half",
            "{case}"
        );
        assert_eq!(copies(&job), Vec::<PathBuf>::new(), "{case}");
    }
}

#[test]
fn only_a_copy_whose_work_cannot_be_committed_stays_and_the_agent_is_told_where() {
    let Some((rig, model)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let [idle, busy] = ["idle", "busy"].map(|name| rig.folder.join(name));
    let half = format!("echo half > half.txt; {}", lasting(300, &busy));
    let steps = [subagent(&lasting(300, &idle)), subagent(&half)];
    job.tell(&Script::then_say(steps, "handed out"));
    pid_in(&idle);
    pid_in(&busy);
    job.act("/stop");
    let (changed, unchanged): (Vec<_>, Vec<_>) = copies(&job)
        .into_iter()
        .partition(|copy| copy.join("half.txt").exists());
    let ([changed], [unchanged]) = (&changed[..], &unchanged[..]) else {
        panic!("{changed:?} {unchanged:?}");
    };
    // As a git that was killed in the middle of a commit leaves it.
    std::fs::write(lock_of(&rig, changed), "").expect("a lock");

    let read = read_after_a_restart(&job, &model, "back again");
    assert!(read.contains(&format!("What it changed is only in {}", changed.display())));
    assert_eq!(copies(&job), std::slice::from_ref(changed));
    assert!(changed.join("half.txt").exists());
    let id = unchanged
        .file_name()
        .and_then(|name| name.to_str())
        .expect("a name");
    let id = id.trim_start_matches("agent-");
    assert!(!read.contains(&format!("Your subagent {id}")));
    let branches = rig.git(&rig.repository, &["branch", "--format=%(refname:short)"]);
    assert!(!branches.contains(&branch_of(unchanged)), "{branches}");
}

/// No start follows a Close, so the server saves it.
#[test]
fn what_a_subagent_had_not_committed_when_its_job_was_closed_waits_on_a_branch() {
    let Some((rig, _model)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    for (name, stops_first) in [("avocet", false), ("bittern", true)] {
        let job = server.open_job(&rig.repository, name);
        job.reaches(&["idle", "done"]);
        let folder = job.folder();
        let file = rig.folder.join(name);
        let half = format!("echo half > {name}.txt; {}", lasting(300, &file));
        let steps = [subagent(&half), Step::Wait(300_000)];
        job.tell(&Script::then_say(steps, "Never said."));
        pid_in(&file);
        let branch = branch_of(&copies(&job)[0]);
        if stops_first {
            job.act("/stop");
        }
        let closed = job.act("/close");
        assert_eq!(closed["state"], "closed", "{closed}");
        assert!(!folder.exists(), "{closed}");
        let saved = rig.git(&rig.repository, &["show", &format!("{branch}:{name}.txt")]);
        assert_eq!(saved.trim(), "half");
        let words = format!("; what a subagent had not finished is on the branch {branch}");
        assert!(closed.to_string().contains(&words), "{closed}");
    }
}

#[test]
fn a_closed_job_keeps_only_the_copy_that_cannot_be_saved() {
    let Some((rig, _model)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let [half, idle] = ["half", "idle"].map(|name| rig.folder.join(name));
    let steps = [
        subagent(&format!("echo half > half.txt; {}", lasting(300, &half))),
        subagent(&lasting(300, &idle)),
        Step::Wait(300_000),
    ];
    job.tell(&Script::then_say(steps, "Never said."));
    pid_in(&half);
    pid_in(&idle);
    job.act("/stop");
    let there = copies(&job);
    let (with_work, idle): (Vec<_>, Vec<_>) = there
        .iter()
        .partition(|copy| copy.join("half.txt").exists());
    let ([with_work], [idle]) = (&with_work[..], &idle[..]) else {
        panic!("{there:?}");
    };
    std::fs::write(lock_of(&rig, with_work), "").expect("a lock");

    let closed = job.act("/close");

    assert_eq!(closed["state"], "closed", "{closed}");
    let at = format!("at {}, and could not be saved", with_work.display());
    assert!(closed.to_string().contains(&at), "{closed}");
    assert!(!closed.to_string().contains("not finished"), "{closed}");
    assert!(with_work.join("half.txt").exists());
    assert!(!idle.exists());
}

/// Its copy lies inside the copy of the one that started it. The agent has rewritten the commit that both began at.
#[test]
fn what_a_subagent_of_a_subagent_had_not_committed_is_kept_too() {
    let Some((rig, model)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let [inner, amended] = ["inner", "amended"].map(|name| rig.folder.join(name));
    let half = format!("echo half > half.txt; {}", lasting(300, &inner));
    let outer = subagent_that([subagent(&half), Step::Wait(300_000)]);
    let amend = format!(
        "{COMMIT}; while [ ! -s '{}' ]; do sleep 0.1; done; \
         git -c user.name=t -c user.email=t@example.com commit -q --amend -m Again; {}",
        inner.display(),
        lasting(300, &amended)
    );
    job.tell(&Script::then_say([outer, shell(&amend)], "Never said."));
    pid_in(&inner);
    pid_in(&amended);
    job.act("/stop");
    let [outer] = &copies(&job)[..] else {
        panic!("{:?}", copies(&job));
    };
    let there = copies_in(outer);
    let [within] = &there[..] else {
        panic!("{there:?}");
    };
    // While this one cannot be put away, the one around it has to stay as well.
    let lock = lock_of(&rig, within);
    std::fs::write(&lock, "").expect("a lock");
    let read = read_after_a_restart(&job, &model, "locked");
    assert!(read.contains(&format!("What it changed is only in {}", within.display())));
    assert!(within.join("half.txt").exists());

    std::fs::remove_file(lock).expect("the lock");
    let read = read_after_a_restart(&job, &model, "back again");

    let branches = rig.git(&rig.repository, &["branch", "--format=%(refname:short)"]);
    let left: Vec<_> = branches
        .lines()
        .filter(|name| name.starts_with("worktree-"))
        .collect();
    let [branch] = left[..] else {
        panic!("{branches}: {read}");
    };
    assert_ne!(branch, branch_of(outer));
    let half = rig.git(&rig.repository, &["show", &format!("{branch}:half.txt")]);
    assert_eq!(half.trim(), "half");
    assert!(read.contains(&format!("git merge --squash {branch}")));
    assert_eq!(copies(&job), Vec::<PathBuf>::new());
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
    let Some((rig, _model)) = rig() else {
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
