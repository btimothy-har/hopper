//! Real Claude Code in the built server, in real terminals that nobody is attached to.

use crate::support;
use hopper_claude_code::Recipe;
use hopper_fake_engine::contract;
use hopper_fake_engine::{Script, Step};
use hopper_rig::{AfterStop, Binary, Rig, server_tests};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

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
