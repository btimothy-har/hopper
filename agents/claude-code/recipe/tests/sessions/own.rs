//! What only Claude Code can get wrong. Everything that any engine has to do is in the contract.

use crate::support;
use crate::support::model::{BROKEN, Model, THE_LAST, is_judge, words};
use hopper_claude_code::Recipe;
use hopper_engine::wire::{self, Ending, Mark, Reference};
use hopper_engine::{Engine, EntryKind, ModelChoice, Models, Once, Position, Role};
use hopper_fake_engine::contract::{self, Rig, Run};
use hopper_fake_engine::real::{git, play, returned, try_git, until_git};
use hopper_fake_engine::stand_in::{Heard, RULES, StandIn};
use hopper_fake_engine::{RED, Script, Step};
use hopper_rig::is_running;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;
use std::time::{Duration, Instant};

fn call(tool: &str, arguments: Value) -> Step {
    Step::Call {
        tool: tool.to_owned(),
        arguments,
    }
}

fn shell(command: &str) -> Step {
    call(
        "Bash",
        json!({"command": command, "description": "Run a test"}),
    )
}

#[test]
fn the_rules_are_in_the_system_prompt_and_nothing_else_costs_a_request() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let (_run, end, _) = play(rig, &Script::say("Done."));
    assert_eq!(end.how, Ending::Finished);
    // A title or a guess at the next message would come right after the turn.
    std::thread::sleep(Duration::from_secs(2));
    let requests = model.requests();
    assert_eq!(requests.len(), 1, "{requests:#?}");
    let system = words(&json!({"content": requests[0]["system"]}));
    // In the place of Claude Code's own prompt, but for the line that says what it is, and the server's rules after it.
    let (before, ours) = system
        .split_once("You are the Foreman of this worksite")
        .expect("ours");
    assert!(
        before.len() < 200 && ours.trim_end().ends_with(RULES),
        "{system}"
    );
    let tools = requests[0]["tools"].as_array().expect("tools");
    let has = |name: &str| tools.iter().any(|tool| tool["name"] == name);
    assert!(has("Bash") && has("mcp__hopper__read_ticket"));
    for asks_or_wanders in ["AskUserQuestion", "EnterPlanMode", "EnterWorktree"] {
        assert!(!has(asks_or_wanders), "{asks_or_wanders}");
    }
}

/// What the model is shown. A tool that is still to be loaded is not.
fn tools(request: &Value) -> BTreeSet<&str> {
    let tools = request["tools"].as_array().expect("tools");
    let shown = tools.iter().filter(|tool| tool["defer_loading"] != true);
    shown.filter_map(|tool| tool["name"].as_str()).collect()
}

#[test]
fn a_role_without_rules_adds_nothing_to_the_system_prompt() {
    let Some((mut rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    rig.role = Role::Operator;
    let server = StandIn::start();
    server.has_no_rules();
    let mut run = rig.run(server, None);
    let post = run.server.post(&Script::say("Done.").words());
    assert_eq!(run.end_of(&post).how, Ending::Finished);
    let system = &model.requests()[0]["system"];
    let parts = system.as_array().expect("a system prompt");
    let said = words(&json!({"content": system}));
    assert!(!said.contains(RULES) && !said.contains("You are the Foreman"));
    assert!(
        said.len() > 1000,
        "Claude Code's own prompt is gone: {said}"
    );
    assert!(
        parts
            .iter()
            .all(|part| part["text"] != "null" && part["text"] != "")
    );
}

#[test]
fn an_agent_has_the_tools_it_works_with_and_no_others() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    play(rig, &Script::say("Done."));
    let requests = model.requests();
    let (ours, built_in): (BTreeSet<_>, _) = tools(&requests[0])
        .into_iter()
        .partition(|name| name.starts_with("mcp__hopper__"));
    assert!(ours.contains("mcp__hopper__read_ticket"), "{ours:?}");
    let expected = [
        "Agent",
        "Bash",
        "Edit",
        "Glob",
        "Grep",
        "NotebookEdit",
        "Read",
        "Skill",
        "TaskCreate",
        "TaskGet",
        "TaskList",
        "TaskStop",
        "TaskUpdate",
        "WebFetch",
        "WebSearch",
        "Write",
    ];
    assert_eq!(built_in, BTreeSet::from(expected));
}

#[test]
fn a_question_without_a_folder_gets_no_tool() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let answer = rig.engine.run_once(&Once {
        prompt: Script::say(r#"{"passed": true}"#).words(),
        schema: json!({"type": "object", "properties": {"passed": {"type": "boolean"}}}),
        cwd: None,
        limit: rig.patience,
        models: Models::default(),
    });
    assert_eq!(answer.answer, Ok(json!({"passed": true})));
    // The one that it answers with.
    let answers = BTreeSet::from(["StructuredOutput"]);
    let requests = model.requests();
    assert!(!requests.is_empty() && requests.iter().all(|one| tools(one) == answers));
}

#[test]
fn only_an_agent_can_leave_a_command_running() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let answer = rig.engine.run_once(&Once {
        prompt: Script::say(r#"{"passed": true}"#).words(),
        schema: json!({"type": "object", "properties": {"passed": {"type": "boolean"}}}),
        cwd: Some(rig.folder.join("work")),
        limit: rig.patience,
        models: Models::default(),
    });
    answer.answer.expect("an answer");
    let asked = model.requests().len();
    play(rig, &Script::say("Done."));
    let requests = model.requests();
    let can = |request: &Value| {
        let tools = request["tools"].as_array().expect("tools");
        let shell = tools.iter().find(|tool| tool["name"] == "Bash");
        !shell.expect("a shell")["input_schema"]["properties"]["run_in_background"].is_null()
    };
    assert_eq!([can(&requests[0]), can(&requests[asked])], [false, true]);
}

#[test]
fn the_persons_plugins_stay_out_and_the_repositorys_own_come_along() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    support::install_plugin(&rig, "zebra", "user");
    support::install_plugin(&rig, "okapi", "project");
    let settings = rig.folder.join("home/.claude/settings.json");
    let before = std::fs::read_to_string(&settings).expect("settings");
    let answer = rig.engine.run_once(&Once {
        prompt: Script::say(r#"{"passed": true}"#).words(),
        schema: json!({"type": "object", "properties": {"passed": {"type": "boolean"}}}),
        cwd: Some(rig.folder.join("work")),
        limit: rig.patience,
        models: Models::default(),
    });
    answer.answer.expect("an answer");
    let asked = model.requests().len();
    // It says which skills there are after the first call.
    let (_run, _, _) = play(rig, &Script::then_say([shell("true")], "Done."));
    let requests = model.requests();
    for request in &requests {
        assert!(!request.to_string().contains("zebra"), "{request:#}");
    }
    let session = &requests[asked];
    assert!(tools(session).contains("mcp__okapi__wave"), "{session:#}");
    let last = requests[requests.len() - 1].to_string();
    assert!(last.contains("okapi-skill"), "{last}");
    let after = std::fs::read_to_string(&settings).expect("settings");
    assert_eq!(before, after);
}

/// Claude Code brings plugins of its own, and does not list all of them. Their names start like this one's.
#[test]
fn no_tool_comes_from_a_plugin_that_claude_code_brings() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    support::install_plugin(&rig, "cc-plugin-okapi", "project");
    play(rig, &Script::say("Done."));
    let requests = model.requests();
    let tools = tools(&requests[0]);
    assert!(!tools.iter().any(|name| name.contains("wave")), "{tools:?}");
}

/// Claude Code takes nothing from a program after Escape until somebody has typed.
#[test]
fn a_post_that_comes_after_escape_waits_for_the_person_to_type() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    let mut run = rig.start();
    let long = Script::then_say([Step::Wait(60_000)], "Never said.");
    let long = run.server.post(&long.words());
    run.entries(|kind| matches!(kind, EntryKind::Called { .. }));
    run.terminal.press("\x1b");
    let end = run.end_of(&long);
    assert_eq!((end.how, end.answer), (Ending::Stopped, None));

    let next = run.server.post(&Script::say("Two.").words());
    std::thread::sleep(Duration::from_secs(3));
    let taken = Heard::Taken(next.clone());
    assert!(!run.server.heard().contains(&taken), "it went on by itself");
    run.types(&Script::say("As you say.").words());
    let end = run.end_of(&next);
    assert_eq!(end.answer.as_deref(), Some("As you say."));
    // From then on a post starts a turn again.
    let last = run.server.post(&Script::say("Three.").words());
    assert_eq!(run.end_of(&last).answer.as_deref(), Some("Three."));
}

#[test]
fn a_model_sees_an_image_that_came_with_a_post() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    // Outside the agent's folder, like the files that the server keeps.
    let image = rig.folder.join("red.png");
    std::fs::write(&image, RED).expect("an image");
    let read = call("Read", json!({"file_path": image}));
    let (_run, end, _) = play(rig, &Script::then_say([read], "Done."));
    assert_eq!(end.how, Ending::Finished);
    let shown = |request: &Value| {
        let messages = request["messages"].as_array().into_iter().flatten();
        let blocks = messages.flat_map(|m| m["content"].as_array().into_iter().flatten());
        let results = blocks.flat_map(|b| b["content"].as_array().into_iter().flatten());
        results.filter(|b| b["type"] == "image").count()
    };
    assert_eq!(model.requests().last().map(shown), Some(1));
}

#[test]
fn a_shell_command_cannot_see_the_key() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    let script = Script::then_say([shell("echo \"key=[$HOPPER_KEY]\"")], "Done.");
    let (_run, _, entries) = play(rig, &script);
    let results = returned(&entries);
    assert!(results[0].0.contains("key=[]"), "{results:?}");
}

#[test]
fn nothing_asks_and_what_the_person_forbade_stays_forbidden() {
    let settings = json!({
        "permissions": {"defaultMode": "default", "deny": ["Bash(touch forbidden*)"]},
    });
    let Some((rig, _model)) = support::set_up(&settings) else {
        return;
    };
    let steps = [shell("touch allowed"), shell("touch forbidden")];
    let (run, _, entries) = play(rig, &Script::then_say(steps, "Done."));
    let results = returned(&entries);
    assert_eq!((results[0].1, results[1].1), (false, true), "{results:?}");
    let work = run.rig.folder.join("work");
    let made = ["allowed", "forbidden"].map(|name| work.join(name).exists());
    assert_eq!(made, [true, false]);
}

#[test]
fn a_new_conversation_is_told_to_the_server() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    let (mut run, _, _) = play(rig, &Script::say("One."));
    let first = run.conversation();
    run.types("/clear");
    let second = run.until("another conversation", |heard| {
        heard.iter().find_map(|heard| match heard {
            Heard::Opened(opened) if opened.conversation != first => {
                Some(opened.conversation.clone())
            }
            _ => None,
        })
    });
    let post = run.server.post(&Script::say("Two.").words());
    assert_eq!(run.end_of(&post).answer.as_deref(), Some("Two."));
    let page = run
        .rig
        .engine
        .transcript(&second, Position::default())
        .expect("a page");
    let two = EntryKind::Said {
        text: "Two.".into(),
    };
    assert!(page.entries.iter().any(|entry| entry.kind == two));
}

/// As when a foreman gets a checkout of its own, and goes on with what it said in the person's folder.
#[test]
fn a_conversation_from_another_folder_goes_on_in_the_agents_own() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    let (mut run, ..) = play(rig, &Script::say("One."));
    let conversation = run.conversation();
    run.terminal.kill();
    let work = run.rig.folder.join("work");
    std::fs::create_dir(run.rig.folder.join("before")).expect("a folder");
    // It is kept in a folder that is named after where it began.
    let there = conversation.0.replace("-work/", "-before/");
    assert_ne!(there, conversation.0);
    let text = std::fs::read_to_string(&conversation.0).expect("a conversation");
    let text = text.replace(
        &work.display().to_string(),
        &run.rig.folder.join("before").display().to_string(),
    );
    std::fs::create_dir(Path::new(&there).parent().expect("a folder")).expect("a folder");
    std::fs::write(&there, text).expect("a file");
    std::fs::remove_file(&conversation.0).expect("a file");

    let Run { server, rig, .. } = run;
    let mut run = rig.run(server, Some(Reference(there)));
    let post = run
        .server
        .post(&Script::then_say([shell("pwd -P")], "Two.").words());
    assert_eq!(run.end_of(&post).answer.as_deref(), Some("Two."));
    let entries = run.entries(|kind| matches!(kind, EntryKind::Returned { .. }));
    let results = returned(&entries);
    let here = work.display().to_string();
    assert!(results[0].0.contains(&here), "{results:?}");
    let one = EntryKind::Said {
        text: "One.".into(),
    };
    assert!(entries.iter().any(|entry| entry.kind == one));
}

/// Starts an agent in a repository with one commit, and has it start a subagent that does these steps. The agent has
/// changed to another folder by then. An operator's checkout has only one of the two folders, as a worksite may want
/// it.
fn delegate(role: Role, isolated: bool, steps: &[Step]) -> Option<(Run, Model, Mark)> {
    let (rig, model) = support::set_up(&json!({}))?;
    delegate_in(rig, model, role, isolated, steps)
}

fn delegate_in(
    mut rig: Rig,
    model: Model,
    role: Role,
    isolated: bool,
    steps: &[Step],
) -> Option<(Run, Model, Mark)> {
    rig.role = role;
    let work = rig.folder.join("work");
    for (key, value) in [("user.name", "Them"), ("user.email", "them@example.com")] {
        git(&work, &["config", key, value]);
    }
    for name in ["here", "not-here"] {
        std::fs::create_dir(work.join(name)).expect("a folder");
        std::fs::write(work.join(name).join("a.txt"), "one").expect("a file");
    }
    git(&work, &["add", "here", "not-here"]);
    git(&work, &["commit", "-q", "-m", "Start"]);
    if role == Role::Operator {
        git(&work, &["sparse-checkout", "set", "--cone", "here"]);
    }
    let server = StandIn::start();
    let mut task = json!({
        "description": "A test",
        "prompt": Script::then_say(steps, "Changed it.").words(),
        "subagent_type": "general-purpose",
        // What the person set counts before it.
        "model": "haiku",
    });
    if isolated {
        task["isolation"] = json!("worktree");
    }
    let run = rig.run(server, None);
    let script = Script::then_say(
        [shell("mkdir -p sub && cd sub"), call("Agent", task)],
        "Done.",
    );
    let post = run.server.post(&script.words());
    Some((run, model, post))
}

/// A command that says which process it is, in a file of this name, and then goes on for long.
fn endless(pid: &Path) -> String {
    format!("echo $$ > '{}'; sleep 60; true", pid.display())
}

fn beside(command: &str) -> Step {
    let arguments =
        json!({"command": command, "description": "Run a test", "run_in_background": true});
    call("Bash", arguments)
}

/// Waits until something holds.
fn until(run: &Run, what: &str, holds: impl Fn() -> bool) {
    let patience = Instant::now() + run.rig.patience;
    while !holds() {
        assert!(Instant::now() < patience, "it never came: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn until_no_copy_is_left(run: &Run, what: &str, work: &Path) {
    let list = || try_git(work, &["worktree", "list"]);
    until_git(run.rig.patience, what, list, |said| {
        said.lines().count() == 1
    });
}

fn pid_in(run: &Run, file: &Path) -> u32 {
    let read = || std::fs::read_to_string(file).ok()?.trim().parse().ok();
    until(run, "a process id", || read().is_some());
    read().expect("a process id")
}

/// What the agent reads of the end of something that went on beside its turn, once it has.
fn told_of_an_end(run: &Run, model: &Model) -> String {
    let told = || {
        let mut requests = model.requests().into_iter();
        let found = requests.find(|request| request.to_string().contains("<task-notification>"));
        found.map(|request| words(&json!({"content": request["messages"]})))
    };
    until(run, "word of an end", || told().is_some());
    told().expect("word of an end")
}

/// The end of a turn that no post was read in.
fn end_without_a_post(run: &mut Run) -> Ending {
    run.until("a turn of its own", |heard| {
        heard.iter().find_map(|heard| match heard {
            Heard::TurnEnded(end) if end.posts.is_empty() => Some(end.how),
            _ => None,
        })
    })
}

#[test]
fn what_ends_after_the_turn_starts_the_next_one() {
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([Step::Wait(2000)], "Looked it up.").words(),
        "subagent_type": "general-purpose",
    });
    let command = beside("sleep 2; echo built");
    for role in [Role::Foreman, Role::Operator] {
        for (step, result) in [
            (call("Agent", task.clone()), "Looked it up."),
            (command.clone(), "completed (exit code 0)"),
        ] {
            let Some((mut rig, model)) = support::set_up(&json!({})) else {
                return;
            };
            rig.role = role;
            let (mut run, end, _) = play(rig, &Script::then_say([step], "Handed out."));
            assert_eq!(end.answer.as_deref(), Some("Handed out."));
            let known = model.requests().len();
            assert_eq!(end_without_a_post(&mut run), Ending::Finished);
            let requests = model.requests();
            assert!(requests.len() > known, "the turn was over before the end");
            let read = told_of_an_end(&run, &model);
            assert!(read.contains(result), "{role:?}: {read}");
        }
    }
}

#[test]
fn an_agent_ends_a_command_that_it_left_running() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    let pid = rig.folder.join("tmp/pid");
    let steps = [
        beside(&endless(&pid)),
        Step::Wait(1000),
        call("TaskStop", json!({"task_id": THE_LAST})),
    ];
    let (run, _, entries) = play(rig, &Script::then_say(steps, "Done."));
    let returned = returned(&entries);
    assert!(returned.iter().all(|(_, failed)| !failed), "{returned:?}");
    let pid = pid_in(&run, &pid);
    until(&run, "its end", || !is_running(pid));
}

/// Or the agent would count as working for good.
#[test]
fn a_command_that_never_ends_is_ended_and_the_agent_hears_of_it() {
    for by_subagent in [false, true] {
        let Some((rig, model)) = support::set_up(&json!({})) else {
            return;
        };
        // An hour is too long for a test.
        let adapter = rig
            .folder
            .join("files/claude-code/adapter/hooks/adapter.ts");
        let text = std::fs::read_to_string(&adapter).expect("the adapter");
        let short = text.replace("LONGEST = 3_600_000", "LONGEST = 2_000");
        assert_ne!(text, short);
        std::fs::write(&adapter, short).expect("a file");
        let work = rig.folder.join("work");
        git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
        let file = rig.folder.join("tmp/pid");
        let command = beside(&endless(&file));
        let step = if by_subagent {
            let steps = [Step::Write("a.txt".into()), command];
            let task = json!({
                "description": "A test",
                "prompt": Script::then_say(steps, "It runs.").words(),
                "subagent_type": "general-purpose",
                "isolation": "worktree",
            });
            call("Agent", task)
        } else {
            command
        };
        let (run, ..) = play(rig, &Script::then_say([step], "Handed out."));
        let pid = pid_in(&run, &file);
        until(&run, "its end", || !is_running(pid));
        let hears = |what: &str| {
            let requests = model.requests();
            requests.iter().any(|one| one.to_string().contains(what))
        };
        let words = if by_subagent {
            "A subagent and its command that you left in the background ran for an hour and were ended: "
        } else {
            "A command that you left in the background ran for an hour and was ended: "
        };
        until(&run, "word of it", || hears(words));
        assert!(hears(". Start it again if you still need it."));
        if by_subagent {
            assert!(hears("git merge --squash worktree-agent"));
            assert_eq!(git(&work, &["worktree", "list"]).lines().count(), 1);
        }
    }
}

/// The model and the effort of each request, without those that say the same as the one before.
fn worked_with(model: &Model) -> Vec<[String; 2]> {
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    // A newer model hears of its effort in the conversation.
    let effort = |request: &Value| {
        let messages = request["messages"].as_array().into_iter().flatten();
        let mut said = messages.map(|message| &message["output_config"]["effort"]);
        let said = said.rfind(|effort| effort.is_string());
        word(said.unwrap_or(&request["output_config"]["effort"]))
    };
    let requests = model.requests();
    let mut all: Vec<_> = requests
        .iter()
        .map(|request| [word(&request["model"]), effort(request)])
        .collect();
    all.dedup();
    all
}

fn choice(model: &str, effort: &str) -> ModelChoice {
    ModelChoice {
        model: Some(model.into()),
        effort: Some(effort.into()),
    }
}

#[test]
fn an_agent_and_its_subagents_work_with_what_is_set_for_them() {
    let own = ["claude-sonnet-5-6", "high"];
    let subagent = ["claude-opus-5-6", "low"];
    // What the person has for themselves.
    let settings = json!({"model": "claude-opus-5-6", "effortLevel": "medium"});
    let Some((mut rig, model)) = support::set_up(&settings) else {
        return;
    };
    rig.models = Models {
        own: choice(own[0], own[1]),
        subagents: choice(subagent[0], subagent[1]),
    };
    let answer = rig.engine.run_once(&Once {
        prompt: Script::say(r#"{"passed": true}"#).words(),
        schema: json!({"type": "object", "properties": {"passed": {"type": "boolean"}}}),
        cwd: Some(rig.folder.join("work")),
        limit: rig.patience,
        models: rig.models.clone(),
    });
    answer.answer.expect("an answer");
    assert_eq!(answer.used[0].model, own[0]);
    assert_eq!(worked_with(&model), [own]);
    let steps = [shell("true")];
    let done = delegate_in(rig, model, Role::Foreman, false, &steps);
    let (mut run, model, post) = done.expect("a run");
    run.end_of(&post);
    told_of_an_end(&run, &model);
    // The two work side by side.
    let worked = worked_with(&model);
    assert_eq!(worked[0], own);
    let both = [own, subagent].map(|one| one.map(str::to_owned));
    assert_eq!(BTreeSet::from_iter(worked), BTreeSet::from(both));
}

#[test]
fn an_agent_without_a_setting_works_with_what_the_person_has() {
    let theirs = ["claude-opus-5-6", "medium"];
    let settings = json!({"model": theirs[0], "effortLevel": theirs[1]});
    let Some((rig, model)) = support::set_up(&settings) else {
        return;
    };
    play(rig, &Script::say("Done."));
    assert_eq!(worked_with(&model), [theirs]);
}

/// The branches that subagents left, with what changed on them.
fn left(work: &Path) -> Vec<(String, String)> {
    let branches = git(work, &["branch", "--format=%(refname:short)"]);
    branches
        .lines()
        .filter(|branch| *branch != "main")
        .map(|branch| {
            let files = git(work, &["diff", "--name-status", "main", branch]);
            (branch.to_owned(), files)
        })
        .collect()
}

#[test]
fn what_a_subagent_changes_waits_on_a_branch_and_the_agent_is_told_to_merge_it() {
    for role in [Role::Foreman, Role::Operator] {
        let steps = [
            shell("echo new > done.txt; git add -A; git commit -qm Done"),
            Step::Wait(2000),
            // With Claude Code's own tool, and not committed.
            Step::Write("left.txt".into()),
        ];
        let Some((mut run, model, post)) = delegate(role, true, &steps) else {
            return;
        };
        run.end_of(&post);
        let work = run.rig.folder.join("work");
        // The agent's turn is over, and the subagent goes on in its copy.
        assert_eq!(git(&work, &["worktree", "list"]).lines().count(), 2);
        let read = told_of_an_end(&run, &model);
        let left = left(&work);
        assert_eq!(left.len(), 1, "{left:?}");
        let (branch, files) = &left[0];
        assert_eq!(files, "A\tdone.txt\nA\tleft.txt");
        assert_eq!(git(&work, &["log", "-1", "--format=%an", branch]), "Them");
        assert!(read.contains(&format!("git merge --squash {branch}")));
        // Nothing of it is in the agent's own folder, nor a copy that closing a Job would trip over.
        assert_eq!(git(&work, &["status", "--porcelain"]), "");
        assert!(!work.join("done.txt").exists());
        assert_eq!(git(&work, &["worktree", "list"]).lines().count(), 1);
    }
}

/// As on a new machine, where nobody has told git who they are.
#[test]
fn what_a_subagent_leaves_is_committed_also_where_git_knows_nobody() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let work = rig.folder.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([Step::Write("left.txt".into())], "Changed it.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let (run, ..) = play(rig, &Script::then_say([call("Agent", task)], "Done."));
    let read = told_of_an_end(&run, &model);
    let left = left(&work);
    assert!(
        matches!(&left[..], [(_, files)] if files == "A\tleft.txt"),
        "{left:?}: {read}"
    );
    let branch = &left[0].0;
    assert!(read.contains(&format!("git merge --squash {branch}")));
    let who = git(&work, &["log", "-1", "--format=%an <%ae>", branch]);
    assert_eq!(who, "Hopper <hopper@localhost>");
    assert_eq!(git(&work, &["worktree", "list"]).lines().count(), 1);
}

#[test]
fn a_subagent_that_changed_nothing_leaves_nothing() {
    let look = [shell("ls")];
    let Some((mut run, model, post)) = delegate(Role::Operator, true, &look) else {
        return;
    };
    run.end_of(&post);
    let read = told_of_an_end(&run, &model);
    let work = run.rig.folder.join("work");
    assert_eq!(left(&work), []);
    assert_eq!(git(&work, &["worktree", "list"]).lines().count(), 1);
    assert!(!read.contains("git merge --squash worktree"), "{read}");
}

/// What a subagent does with branches, what its agent does meanwhile, the branches that are there in the end, and the
/// one of them that the agent is told to merge. `*` stands for the name that a copy's own branch has.
#[test]
fn only_the_branch_of_a_copy_without_work_goes() {
    const COMMIT: &str = "echo new > done.txt; git add -A; git commit -qm Done";
    let own = format!("git checkout -qb feature; {COMMIT}");
    let pushed = format!("{COMMIT}; git push -q origin HEAD");
    let slow = format!("{COMMIT}; sleep 3");
    let went_on =
        format!("{COMMIT}; git checkout -qb feature; git commit -q --allow-empty -m Two; sleep 3");
    let elsewhere = format!("{own}; sleep 3");
    let went_back = format!("{COMMIT}; git checkout -q same");
    // The agent only looks at what the subagent committed, on its branch or on none.
    let look = "until git checkout -q \"$(git branch --list --format='%(refname:short)' 'worktree-*')\"; \
                do sleep 0.1; done";
    let detach = "until git show \"$(git branch --list --format='%(refname)' 'worktree-*'):done.txt\"; \
                  do sleep 0.1; done; \
                  git checkout -q --detach \"$(git branch --list --format='%(refname)' 'worktree-*')\"";
    // What the agent commits meanwhile the subagent fetches, and what the subagent commits its agent merges.
    let fetch = "until git merge --ff-only main | grep Fast; do sleep 0.1; done";
    let merge = "until git merge $(git branch --list --format='%(refname)' 'worktree-*') | \
                 grep Fast; do sleep 0.1; done";
    for (does, meanwhile, stay, told) in [
        (
            own.as_str(),
            "true",
            &["feature", "main", "theirs"][..],
            Some("feature"),
        ),
        (
            "git checkout -q theirs; ls",
            "true",
            &["main", "theirs"],
            Some("theirs"),
        ),
        (
            "git checkout -q same; ls",
            "true",
            &["main", "same", "theirs"],
            None,
        ),
        (&pushed, "true", &["main", "theirs", "*"], Some("*")),
        (
            "sleep 3",
            "git commit -q --amend -m Again",
            &["main", "theirs"],
            None,
        ),
        (
            fetch,
            "echo more > more.txt; git add -A; git commit -qm More",
            &["main", "theirs"],
            None,
        ),
        (&slow, merge, &["main", "theirs"], None),
        (
            &went_on,
            look,
            &["feature", "main", "theirs", "*"],
            Some("feature"),
        ),
        (
            &elsewhere,
            look,
            &["feature", "main", "theirs", "*"],
            Some("feature"),
        ),
        (&slow, detach, &["main", "theirs", "*"], Some("*")),
        (
            &went_back,
            "true",
            &["main", "same", "theirs", "*"],
            Some("*"),
        ),
    ] {
        let Some((rig, model)) = support::set_up(&json!({})) else {
            return;
        };
        let work = rig.folder.join("work");
        let remote = rig.folder.join("remote.git").display().to_string();
        for (key, value) in [("user.name", "Them"), ("user.email", "them@example.com")] {
            git(&work, &["config", key, value]);
        }
        git(&work, &["commit", "-q", "--allow-empty", "-m", "Theirs"]);
        git(&work, &["branch", "theirs"]);
        git(
            &work,
            &["commit", "-q", "--amend", "--allow-empty", "-m", "Start"],
        );
        if stay.contains(&"same") {
            git(&work, &["branch", "same"]);
        }
        git(&work, &["init", "-q", "--bare", &remote]);
        git(&work, &["remote", "add", "origin", &remote]);
        let task = json!({
            "description": "A test",
            "prompt": Script::then_say([shell(does)], "Did it.").words(),
            "subagent_type": "general-purpose",
            "isolation": "worktree",
        });
        let steps = [call("Agent", task), shell(meanwhile)];
        let (run, ..) = play(rig, &Script::then_say(steps, "Done."));
        let read = told_of_an_end(&run, &model);

        let every = ["for-each-ref", "--format=%(refname:short)", "refs/heads"];
        let branches = git(&work, &every);
        let own = branches
            .lines()
            .find(|name| name.starts_with("worktree-agent-"));
        let named = |name: &str| {
            if name == "*" {
                own.unwrap_or("none")
            } else {
                name
            }
            .to_owned()
        };
        let stay: Vec<_> = stay.iter().map(|name| named(name)).collect();
        assert_eq!(branches.lines().collect::<Vec<_>>(), stay, "{does}");
        let merge = told.map(|name| format!("git merge --squash {}", named(name)));
        let tells = |line: &str| read.contains(line);
        assert!(merge.as_deref().is_none_or(tells), "{does}: {read}");
        assert_eq!(
            tells("What it changed is"),
            merge.is_some(),
            "{does}: {read}"
        );
        assert_eq!(
            git(&work, &["worktree", "list"]).lines().count(),
            1,
            "{does}"
        );
    }
}

/// A person may have set that nothing runs beside a turn.
#[test]
fn a_subagent_that_its_agent_waits_for_leaves_a_branch_too() {
    let settings = json!({"env": {"CLAUDE_CODE_DISABLE_BACKGROUND_TASKS": "1"}});
    let Some((rig, model)) = support::set_up(&settings) else {
        return;
    };
    let steps = [Step::Write("left.txt".into())];
    let run = delegate_in(rig, model, Role::Operator, true, &steps);
    let (mut run, model, post) = run.expect("a run");
    run.end_of(&post);
    let work = run.rig.folder.join("work");
    let left = left(&work);
    assert_eq!(left.len(), 1, "{left:?}");
    let read = json!(model.requests()).to_string();
    assert!(!read.contains("<task-notification>"), "{read}");
    assert!(read.contains(&format!("git merge --squash {}", left[0].0)));
    assert_eq!(git(&work, &["worktree", "list"]).lines().count(), 1);
}

#[test]
fn a_subagent_without_a_copy_changes_files_where_it_is() {
    for role in [Role::Foreman, Role::Operator] {
        let write = [Step::Write("a.txt".into())];
        let Some((mut run, model, post)) = delegate(role, false, &write) else {
            return;
        };
        run.end_of(&post);
        told_of_an_end(&run, &model);
        let written = run.rig.folder.join("work/sub/a.txt");
        assert!(written.exists(), "{}", json!(model.requests()));
    }
}

#[test]
fn a_stopped_turn_leaves_nothing_running_and_keeps_what_a_subagent_did() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    let work = rig.folder.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let [its, own] = ["its", "own"].map(|name| rig.folder.join("tmp").join(name));
    let half = format!("echo half > half.txt; {}", endless(&its));
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([shell(&half)], "Never said.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let steps = [
        beside(&endless(&own)),
        call("Agent", task),
        Step::Wait(60_000),
    ];
    let mut run = rig.start();
    let post = run
        .server
        .post(&Script::then_say(steps, "Never said.").words());
    let pids = [&its, &own].map(|file| pid_in(&run, file));
    std::thread::sleep(Duration::from_millis(500));
    run.terminal.press("\x1b");
    assert_eq!(run.end_of(&post).how, Ending::Stopped);
    for pid in pids {
        until(&run, "the end of all it started", || !is_running(pid));
    }
    // A Job does not close while a copy is inside it.
    until_no_copy_is_left(&run, "the end of the copy", &work);
    let left = left(&work);
    assert!(
        matches!(&left[..], [(_, files)] if files == "A\thalf.txt"),
        "{left:?}"
    );
    assert_eq!(git(&work, &["status", "--porcelain"]), "");
}

/// Claude Code tells of what Escape ended. That names a folder that is gone, and would start a turn that nobody wants.
#[test]
fn after_escape_the_agent_reads_with_its_next_turn_where_the_work_of_its_subagent_is() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let work = rig.folder.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let [its, own] = ["its", "own"].map(|name| rig.folder.join("tmp").join(name));
    let half = format!("echo half > half.txt; {}", endless(&its));
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([shell(&half)], "Never said.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let steps = [
        beside(&endless(&own)),
        call("Agent", task),
        Step::Wait(60_000),
    ];
    let mut run = rig.start();
    let post = run
        .server
        .post(&Script::then_say(steps, "Never said.").words());
    pid_in(&run, &its);
    pid_in(&run, &own);
    std::thread::sleep(Duration::from_millis(500));
    let before = model.requests().len();
    run.terminal.press("\x1b");
    assert_eq!(run.end_of(&post).how, Ending::Stopped);
    until_no_copy_is_left(&run, "the end of the copy", &work);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(
        model.requests().len(),
        before,
        "a turn that nobody asked for"
    );

    run.types(&Script::say("As you say.").words());
    // Claude Code asks for a title too, without what was said before.
    let next = || {
        let mut requests = model.requests().into_iter().skip(before);
        requests.find(|request| request.to_string().contains("half.txt"))
    };
    until(&run, "a turn", || next().is_some());
    let read = words(&json!({"content": next().expect("a turn")["messages"]}));
    let left = left(&work);
    let [(branch, files)] = &left[..] else {
        panic!("{left:?}");
    };
    assert_eq!(files, "A\thalf.txt");
    assert!(!read.contains("<worktree>"), "{read}");
    let once = format!("git merge --squash {branch}");
    assert_eq!(read.matches(&once).count(), 1, "{read}");
}

/// Claude Code then tells nothing of the ones that Escape ended. The one before them left two branches, and its report
/// named both. The innermost one had finished, and its report went to the one that had started it.
#[test]
fn after_escape_the_agent_reads_of_a_subagent_that_it_waited_for() {
    let settings = json!({"env": {"CLAUDE_CODE_DISABLE_BACKGROUND_TASKS": "1"}});
    let Some((rig, model)) = support::set_up(&settings) else {
        return;
    };
    let work = rig.folder.join("work");
    for (key, value) in [("user.name", "Them"), ("user.email", "them@example.com")] {
        git(&work, &["config", key, value]);
    }
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let its = rig.folder.join("tmp").join("its");
    let task = |steps: &[Step]| {
        let task = json!({
            "description": "A test",
            "prompt": Script::then_say(steps, "Did it.").words(),
            "subagent_type": "general-purpose",
            "isolation": "worktree",
        });
        call("Agent", task)
    };
    let commit = "git add -A; git commit -qm Done";
    let two = format!(
        "echo a > a.txt; {commit}; git checkout -qb feature main; echo b > b.txt; {commit}"
    );
    let inner = task(&[shell("echo in > in.txt")]);
    let half = [shell("echo half > half.txt"), inner, shell(&endless(&its))];
    let steps = [task(&[shell(&two)]), task(&half)];
    let mut run = rig.start();
    let post = run
        .server
        .post(&Script::then_say(steps, "Never said.").words());
    pid_in(&run, &its);
    std::thread::sleep(Duration::from_millis(500));
    let before = model.requests().len();
    run.terminal.press("\x1b");
    assert_eq!(run.end_of(&post).how, Ending::Stopped);
    until_no_copy_is_left(&run, "the end of the copies", &work);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(
        model.requests().len(),
        before,
        "a turn that nobody asked for"
    );

    run.types(&Script::say("As you say.").words());
    let next = || {
        let mut requests = model.requests().into_iter().skip(before);
        requests.find(|request| request.to_string().contains("half.txt"))
    };
    until(&run, "a turn", || next().is_some());
    let read = next().expect("a turn").to_string();
    let merges = |file: &str| {
        let has_it = |(_, files): &&(String, String)| files.ends_with(file);
        let left = left(&work);
        let (branch, _) = left.iter().find(has_it).expect("its branch");
        read.matches(&format!("git merge --squash {branch}"))
            .count()
    };
    let told = ["a.txt", "b.txt", "half.txt"].map(merges);
    assert_eq!(told, [1, 1, 1], "{read}");
    assert_eq!(
        read.matches("when your turn was stopped").count(),
        1,
        "{read}"
    );
}

/// The subagent has reported by then, but its agent never reads that report.
#[test]
fn after_escape_the_agent_reads_of_a_copy_whose_saving_was_cut_off() {
    let settings = json!({"env": {"CLAUDE_CODE_DISABLE_BACKGROUND_TASKS": "1"}});
    let Some((rig, model)) = support::set_up(&settings) else {
        return;
    };
    let work = rig.folder.join("work");
    std::fs::write(work.join(".gitattributes"), "*.slow filter=slow\n").expect("the attributes");
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "-q", "-m", "Start"]);
    let saving = rig.folder.join("tmp").join("saving");
    let slow = format!("echo $$ > '{}'; sleep 6; cat", saving.display());
    git(&work, &["config", "filter.slow.clean", &slow]);
    let steps = [shell("echo half > half.slow")];
    let run = delegate_in(rig, model, Role::Operator, true, &steps);
    let (mut run, model, post) = run.expect("a run");
    pid_in(&run, &saving);
    let before = model.requests().len();
    run.terminal.press("\x1b");
    assert_eq!(run.end_of(&post).how, Ending::Stopped);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(
        model.requests().len(),
        before,
        "a turn that nobody asked for"
    );

    run.types(&Script::say("As you say.").words());
    let next = || {
        let mut requests = model.requests().into_iter().skip(before);
        requests.find(|request| request.to_string().contains("half.slow"))
    };
    until(&run, "a turn", || next().is_some());
    let read = next().expect("a turn").to_string();
    let copies = git(&work, &["worktree", "list", "--porcelain"]);
    let copy = copies
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .nth(1);
    let copy = copy.expect("its copy");
    assert!(Path::new(copy).join("half.slow").exists(), "{copy}");
    assert_eq!(
        read.matches(&format!("is only in {copy}")).count(),
        1,
        "{read}"
    );
}

/// A Foreman then works in the worksite itself, and may go into a repository below it. Its subagent's copy stays there.
#[test]
fn after_escape_an_agent_outside_git_reads_of_the_copy_of_its_subagent() {
    let settings = json!({"env": {"CLAUDE_CODE_DISABLE_BACKGROUND_TASKS": "1"}});
    let Some((mut rig, model)) = support::set_up(&settings) else {
        return;
    };
    rig.role = Role::Foreman;
    let work = rig.folder.join("work");
    std::fs::remove_dir_all(work.join(".git")).expect("a folder outside git");
    let below = work.join("below");
    std::fs::create_dir(&below).expect("a folder");
    git(&below, &["init", "-q"]);
    let them = ["-c", "user.name=Them", "-c", "user.email=them@example.com"];
    let start = ["commit", "-q", "--allow-empty", "-m", "Start"];
    git(&below, &[&them[..], &start[..]].concat());
    let known_to = rig.folder.join("home/.claude.json");
    let known = std::fs::read_to_string(&known_to).expect("what it knows");
    let mut known: Value = serde_json::from_str(&known).expect("JSON");
    known["projects"][below.display().to_string()] = json!({"hasTrustDialogAccepted": true});
    std::fs::write(known_to, known.to_string()).expect("a file");
    let its = rig.folder.join("tmp").join("its");
    let half = format!("echo half > half.txt; {}", endless(&its));
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([shell(&half)], "Did it.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let mut run = rig.start();
    let steps = [shell("cd below"), call("Agent", task)];
    let post = run
        .server
        .post(&Script::then_say(steps, "Never said.").words());
    pid_in(&run, &its);
    let before = model.requests().len();
    run.terminal.press("\x1b");
    assert_eq!(run.end_of(&post).how, Ending::Stopped);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(
        model.requests().len(),
        before,
        "a turn that nobody asked for"
    );

    run.types(&Script::say("As you say.").words());
    let next = || {
        let mut requests = model.requests().into_iter().skip(before);
        requests.find(|request| request.to_string().contains("half.txt"))
    };
    until(&run, "a turn", || next().is_some());
    let read = next().expect("a turn").to_string();
    let copies = git(&below, &["worktree", "list", "--porcelain"]);
    let copy = copies
        .lines()
        .filter_map(|line| line.strip_prefix("worktree "))
        .nth(1);
    let copy = copy.expect("its copy");
    assert_eq!(
        read.matches(&format!("is only in {copy}")).count(),
        1,
        "{read}"
    );
}

/// Whatever the person set for their own commits may refuse this one, or leave a part of the work out.
#[test]
fn what_a_subagent_left_is_committed_whatever_is_set_for_commits() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let work = rig.folder.join("work");
    for name in ["here", "not-here"] {
        std::fs::create_dir(work.join(name)).expect("a folder");
        std::fs::write(work.join(name).join("a.txt"), "one").expect("a file");
    }
    git(&work, &["add", "here", "not-here"]);
    git(&work, &["commit", "-q", "-m", "Start"]);
    git(&work, &["sparse-checkout", "set", "--cone", "here"]);
    git(&work, &["config", "commit.gpgsign", "true"]);
    git(&work, &["config", "gpg.program", "false"]);
    let hook = work.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().expect("a folder")).expect("the hooks");
    std::fs::write(&hook, "#!/bin/sh\nexit 1\n").expect("a hook");
    let all = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&hook, all).expect("one that runs");
    let new = "echo new > here/new.txt; mkdir -p not-here; echo new > not-here/new.txt";
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([shell(new)], "Did it.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let (run, ..) = play(rig, &Script::then_say([call("Agent", task)], "Done."));
    told_of_an_end(&run, &model);
    let files: Vec<_> = left(&work).into_iter().map(|(_, files)| files).collect();
    assert_eq!(files, ["A\there/new.txt\nA\tnot-here/new.txt"]);
    assert_eq!(git(&work, &["worktree", "list"]).lines().count(), 1);
}

/// The copy of a subagent's own subagent lies inside the other's. Git is made slow at saving the inner one, so that the
/// outer one is always tried before that is done.
#[test]
fn a_stopped_turn_puts_a_copy_inside_another_away_first() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    let work = rig.folder.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let hook = work.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().expect("a folder")).expect("the hooks");
    let slow = "#!/bin/sh\ncase \"$PWD\" in */worktrees/*/worktrees/*) sleep 2;; esac\n";
    std::fs::write(&hook, slow).expect("a hook");
    let all = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&hook, all).expect("one that runs");

    let inner = rig.folder.join("tmp").join("inner");
    let task = |steps: &[Step]| {
        let task = json!({
            "description": "A test",
            "prompt": Script::then_say(steps, "Never said.").words(),
            "subagent_type": "general-purpose",
            "isolation": "worktree",
        });
        call("Agent", task)
    };
    let within = task(&[shell(&format!("echo in > in.txt; {}", endless(&inner)))]);
    let outer = task(&[shell("echo out > out.txt"), within, Step::Wait(60_000)]);
    let mut run = rig.start();
    let steps = Script::then_say([outer, Step::Wait(60_000)], "Never said.");
    let post = run.server.post(&steps.words());
    pid_in(&run, &inner);
    std::thread::sleep(Duration::from_millis(500));
    run.terminal.press("\x1b");
    assert_eq!(run.end_of(&post).how, Ending::Stopped);

    until_no_copy_is_left(&run, "the end of both copies", &work);
    let mut files: Vec<_> = left(&work).into_iter().map(|(_, files)| files).collect();
    files.sort();
    assert_eq!(files, ["A\tin.txt", "A\tout.txt"]);
}

#[test]
fn a_person_who_is_signed_out_is_told_before_a_session_starts() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    rig.engine.installed().expect("signed in");
    let program = support::program()
        .expect("Claude Code")
        .display()
        .to_string();
    let env = rig.env.iter().map(|(name, value)| {
        let text = |part: &OsString| part.to_str().expect("text").to_owned();
        (text(name), text(value))
    });
    let env = env.filter(|(name, _)| name != "ANTHROPIC_AUTH_TOKEN");
    let signed_out = Recipe::new(program, env.collect());
    let why = signed_out.installed().expect_err("signed out").to_string();
    assert!(why.contains("claude auth login"), "{why}");
}

#[test]
fn the_models_are_listed_without_asking_one() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let listed = rig.engine.models().expect("a list");
    assert!(!listed.is_empty());
    let efforts = rig.engine.can().efforts;
    for one in &listed {
        assert!(one.name != "default" && !one.label.is_empty(), "{one:?}");
        let mut words = one.efforts.iter();
        assert!(
            words.all(|word| efforts.contains(&word.as_str())),
            "{one:?}"
        );
    }
    assert!(listed.iter().any(|one| !one.efforts.is_empty()));
    assert_eq!(model.requests().len(), 0);
}

fn write(path: &Path, content: &str) -> Step {
    call(
        "Write",
        json!({"file_path": path.display().to_string(), "content": content}),
    )
}

const DROPPED: &str = "fn main() {\n    let _ = save();\n}\n";

/// The requests of an agent, or of the hook, and how often each has these words in it.
fn with(requests: &[Value], judge: bool, needle: &str) -> Vec<usize> {
    let of_kind = requests.iter().filter(|request| is_judge(request) == judge);
    of_kind
        .map(|request| {
            words(&json!({"content": request["messages"]}))
                .matches(needle)
                .count()
        })
        .collect()
}

#[test]
fn an_edit_against_a_code_rule_stands_and_the_agent_is_told() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let work = rig.folder.join("work");
    let path = |name: &str| work.join(name).display().to_string();
    let edit = json!({"file_path": path("a.rs"), "old_string": "save", "new_string": "keep"});
    let steps = [
        write(&work.join("a.rs"), DROPPED),
        call("Edit", edit),
        write(&work.join("b.tsx"), "const a = 1;\n"),
        write(&work.join("c.md"), "let _ = no code\n"),
    ];
    let (_run, end, _) = play(rig, &Script::then_say(steps, "Done."));
    // A broken rule ends no turn, and all four files are as the agent wrote them.
    assert_eq!(end.how, Ending::Finished);
    assert_eq!(end.answer.as_deref(), Some("Done."));
    let requests = model.requests();
    let judged: Vec<&Value> = requests
        .iter()
        .filter(|request| is_judge(request))
        .collect();
    assert_eq!(judged.len(), 3, "one for each edit of code: {judged:#?}");
    for request in &judged {
        let name = request["model"].as_str().expect("a model");
        assert!(name.contains("haiku"), "{name}");
    }
    let asks = |at: usize, rule: &str| words(&judged[at]["messages"][0]).contains(rule);
    assert!(asks(0, "- rs-lossy-cast:") && !asks(0, "- ts-no-empty-catch:"));
    assert!(asks(2, "- ts-no-empty-catch:") && !asks(2, "- rs-lossy-cast:"));
    // After the first edit, after the second, and no more after the others.
    assert_eq!(with(&requests, false, BROKEN), [0, 1, 2, 2, 2]);
    // Only what was found, without the rules that were asked about.
    assert_eq!(with(&requests, false, "- rs-lossy-cast:"), [0; 5]);
}

#[test]
fn a_subagent_is_told_of_its_own_edits() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let work = rig.folder.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let step = call("Write", json!({"file_path": "a.rs", "content": DROPPED}));
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([step], "Changed it.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let (run, end, _) = play(rig, &Script::then_say([call("Agent", task)], "Done."));
    assert_eq!(end.how, Ending::Finished);
    told_of_an_end(&run, &model);
    // The subagent alone, once it has written.
    let told = with(&model.requests(), false, BROKEN);
    assert_eq!(told.iter().sum::<usize>(), 1, "{told:?}");
}

#[test]
fn only_a_foreman_has_the_skill_for_merging() {
    for (role, has_it) in [(Role::Foreman, true), (Role::Operator, false)] {
        let Some((mut rig, model)) = support::set_up(&json!({})) else {
            return;
        };
        rig.role = role;
        let load = call("Skill", json!({"skill": "hopper-foreman:merging"}));
        let (_run, _, entries) = play(rig, &Script::then_say([load], "Done."));
        assert_eq!(returned(&entries)[0].1, !has_it, "{role:?}: {entries:?}");
        let requests = model.requests();
        let last = requests[requests.len() - 1].to_string();
        assert_eq!(last.contains("# Merging"), has_it, "{role:?}: {last}");
        assert_eq!(
            last.contains("- hopper-foreman:merging"),
            has_it,
            "{role:?}: {last}"
        );
        for name in [
            "writing-tests",
            "pull-request",
            "publishing",
            "browser-checks",
        ] {
            assert!(
                last.contains(&format!("- hopper:{name}")),
                "{role:?}, {name}: {last}"
            );
        }
    }
}

#[test]
fn an_agent_looks_up_the_skills() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let driving = rig
        .folder
        .join("files/claude-code/adapter/skills/browser-checks/driving.md");
    let load = |name: &str| call("Skill", json!({"skill": format!("hopper:{name}")}));
    let steps = [
        load("writing-tests"),
        load("pull-request"),
        load("walkthrough"),
        load("browser-checks"),
        call("Read", json!({"file_path": driving})),
    ];
    let (_run, _, entries) = play(rig, &Script::then_say(steps, "Done."));
    let returned = returned(&entries);
    assert!(returned.iter().all(|(_, failed)| !failed), "{returned:?}");
    let requests = model.requests();
    let last = requests[requests.len() - 1].to_string();
    for title in [
        "Writing tests",
        "Pull requests",
        "Walkthroughs",
        "Working the browser",
    ] {
        assert!(last.contains(&format!("# {title}")), "{title}: {last}");
    }
    // Where the skill's other file is.
    assert!(last.contains("adapter/skills/browser-checks"), "{last}");
}

#[test]
fn the_devils_advocate_only_reads_and_works_with_what_is_set_for_subagents() {
    let own = ["claude-sonnet-5-6", "high"];
    let subagent = ["claude-opus-5-6", "low"];
    for (subagents, expected) in [
        (choice(subagent[0], subagent[1]), subagent),
        (ModelChoice::default(), own),
    ] {
        let Some((mut rig, model)) = support::set_up(&json!({})) else {
            return;
        };
        rig.models = Models {
            own: choice(own[0], own[1]),
            subagents,
        };
        let task = json!({
            "description": "A test",
            "prompt": Script::say("Fragile.").words(),
            "subagent_type": "hopper:devils-advocate",
        });
        let (_run, _, entries) = play(rig, &Script::then_say([call("Agent", task)], "Done."));
        let requests = model.requests();
        let its = requests.iter().find(|request| {
            words(&json!({"content": request["system"]})).contains("Argue the strongest reasonable")
        });
        let its = its.unwrap_or_else(|| panic!("{:?}", returned(&entries)));
        assert_eq!(tools(its), BTreeSet::from(["Glob", "Grep", "Read"]));
        let worked = worked_with(&model);
        assert!(worked.iter().any(|one| *one == expected), "{worked:?}");
    }
}

#[test]
fn a_post_wakes_an_agent_whose_turn_failed() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let mut run = rig.start();
    model.refuse(Some(400));
    let post = run.server.post(&Script::say("Done.").words());
    assert_eq!(run.end_of(&post).how, Ending::Failed);
    model.refuse(None);
    let post = run.server.post(&Script::say("Done again.").words());
    let end = run.end_of(&post);
    assert_eq!(end.how, Ending::Finished);
    assert_eq!(end.answer.as_deref(), Some("Done again."));
}

/// The server posts nothing that is said here, so a turn over news that needs nothing may end with nothing. Claude Code
/// asks for words once more, and then takes the silence.
#[test]
fn a_turn_may_end_without_a_word() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let mut run = rig.start();
    let post = run.server.post(&Script::say("").words());
    let end = run.end_of(&post);
    assert_eq!((end.how, end.answer), (Ending::Finished, None));
    assert_eq!(model.requests().len(), 2);
    let next = run.server.post(&Script::say("Done.").words());
    assert_eq!(run.end_of(&next).answer.as_deref(), Some("Done."));
}

#[test]
fn a_question_says_what_was_done_for_it_also_when_it_is_stopped() {
    let Some((rig, _model)) = support::set_up(&json!({})) else {
        return;
    };
    hopper_fake_engine::contract::a_question_says_what_was_done_for_it(&rig, shell);
    let home = rig.folder.join("home/.claude/projects");
    let kept = std::fs::read_dir(home).map_or(0, Iterator::count);
    assert_eq!(
        kept, 0,
        "nothing of it stays with the person's own conversations"
    );
}

/// Claude Code keeps the system prompt that a conversation began with, so late rules have to come another way.
#[test]
fn an_operator_works_before_the_server_has_answered_and_gets_its_rules_late() {
    let Some((mut rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    rig.role = Role::Operator;
    let work = rig.folder.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let task = json!({
        "description": "A test",
        "prompt": Script::then_say([Step::Write(rig.folder.join("sub.txt"))], "Tried.").words(),
        "subagent_type": "general-purpose",
        "isolation": "worktree",
    });
    let has_asked = || !model.requests().is_empty();
    let subagent = call("Agent", task);
    let (_run, wrote) =
        contract::writes_while_the_server_is_away(rig, has_asked, subagent, "sub.txt");
    assert_eq!(wrote, [true; 3], "inside, outside, by a subagent");
    let requests = model.requests();
    let each = requests.iter().filter(|request| !is_judge(request));
    let each = each.map(|request| request["messages"].to_string().matches(RULES).count());
    assert_eq!(each.max(), Some(1));
}

/// Puts a moment that is over in no time where a test can meet it: the session runs the adapter with this in the place of
/// that.
fn change_adapter(rig: &Rig, that: &str, this: &str) {
    let path = rig
        .folder
        .join("files/claude-code/adapter/hooks/adapter.ts");
    let adapter = std::fs::read_to_string(&path).expect("the adapter");
    assert_eq!(adapter.matches(that).count(), 1, "the adapter has: {that}");
    std::fs::write(path, adapter.replace(that, this)).expect("a file");
}

/// Has the adapter register each tool a second after the server has answered.
fn slow_registering(rig: &Rig) {
    let register = "$.tool.register({ name, description";
    let slowed = format!("pause($, 1000).then(() => {register}");
    change_adapter(rig, register, &slowed);
    change_adapter(rig, "isDeferred: false });", "isDeferred: false }));");
}

/// When a line is typed after a late answer.
#[derive(Clone, Copy, PartialEq)]
enum Line {
    OnceRegistered,
    WhileRegistering,
}

/// Starts Claude Code while the server is away, for longer than it waits, and types this. The server is back this long
/// after the model was asked, with a post, or first with a line that is typed once it has answered. For each of these
/// that came, whether the first request that has it has Hopper's tools.
fn reads_with_our_tools(typed: &Script, after: Duration, line: Option<Line>) -> Option<Vec<bool>> {
    let (mut rig, model) = support::set_up(&json!({}))?;
    if line == Some(Line::WhileRegistering) {
        slow_registering(&rig);
    }
    rig.patience = Duration::from_secs(90);
    let server = StandIn::start();
    server.set_down(true);
    let mut run = rig.run(server, None);
    assert!(run.server.until_missed(wire::SESSION, run.rig.patience));
    run.terminal.press(&typed.words());
    // Claude Code drops an Enter until it has stopped waiting for the server.
    let end = Instant::now() + run.rig.patience;
    while model.requests().is_empty() {
        assert!(Instant::now() < end, "Claude Code waits for ever");
        std::thread::sleep(Duration::from_secs(1));
        run.terminal.press("\r");
    }
    std::thread::sleep(after);
    run.server.set_down(false);
    // The request for a title has the words too, and no tools at all.
    let first_with = |words: &str| {
        let reads = |request: &Value| {
            !tools(request).is_empty() && request["messages"].to_string().contains(words)
        };
        model.requests().into_iter().find(reads)
    };
    if let Some(when) = line {
        until(&run, "the late answer", || !run.server.heard().is_empty());
        if when == Line::OnceRegistered {
            std::thread::sleep(Duration::from_secs(2));
        }
        run.types(&Script::say("Line two.").words());
        until(&run, "a turn of the line", || {
            first_with("Line two.").is_some()
        });
    }
    let post = run.server.post(&Script::say("Read it.").words());
    assert_eq!(run.end_of(&post).answer.as_deref(), Some("Read it."));
    let read = line.map(|_| "Line two.").into_iter().chain(["Read it."]);
    let has = |words| has_our_tools(&first_with(words).expect("a request with it"));
    Some(read.map(has).collect())
}

fn has_our_tools(request: &Value) -> bool {
    has_tool(request, "mcp__hopper__read_ticket")
}

/// A tool that Claude Code adds during a turn is listed as one still to be loaded, and a message loads it.
fn has_tool(request: &Value, name: &str) -> bool {
    let messages = request["messages"].as_array().into_iter().flatten();
    let mut blocks = messages.flat_map(|one| one["content"].as_array().into_iter().flatten());
    let is_added =
        |block: &Value| block["type"] == "tool_addition" && block["tool"]["name"] == name;
    tools(request).contains(name) || blocks.any(is_added)
}

#[test]
fn a_post_that_starts_a_turn_after_a_late_answer_is_read_with_the_tools() {
    let typed = Script::say("Typed.");
    if let Some(has) = reads_with_our_tools(&typed, Duration::from_secs(3), None) {
        assert_eq!(has, [true]);
    }
}

#[test]
fn a_line_typed_after_a_late_answer_and_the_post_after_it_are_read_with_the_tools() {
    let typed = Script::say("Typed.");
    if let Some(has) =
        reads_with_our_tools(&typed, Duration::from_secs(3), Some(Line::OnceRegistered))
    {
        assert_eq!(has, [true; 2], "the line, the post");
    }
}

#[test]
fn a_line_typed_while_tools_are_registered_after_a_late_answer_is_read_with_them() {
    let typed = Script::say("Typed.");
    let line = Some(Line::WhileRegistering);
    if let Some(has) = reads_with_our_tools(&typed, Duration::from_secs(3), line) {
        assert_eq!(has, [true; 2], "the line, the post");
    }
}

#[test]
fn a_post_that_joins_the_turn_of_a_late_answer_is_read_with_the_tools() {
    let typed = Script::then_say([Step::Wait(8000)], "Typed.");
    if let Some(has) = reads_with_our_tools(&typed, Duration::from_secs(1), None) {
        assert_eq!(has, [true]);
    }
}

/// A turn takes this step again and again while a late answer comes and the tools are registered. Whether each request
/// after that has Hopper's tools.
fn has_while_registering(step: Step, prepare: impl Fn(&Rig)) -> Option<Vec<bool>> {
    let (mut rig, model) = support::set_up(&json!({}))?;
    prepare(&rig);
    slow_registering(&rig);
    rig.patience = Duration::from_secs(90);
    let server = StandIn::start();
    server.set_down(true);
    let mut run = rig.run(server, None);
    assert!(run.server.until_missed(wire::SESSION, run.rig.patience));
    // The first lasts until the server is about to be back. The others are short and many: the adapter may take three
    // seconds to ask again, and several have to fall into the registering.
    let back = run.rig.folder.join("back");
    let mut steps = vec![step; 400];
    steps.insert(0, Step::Until(back.clone()));
    run.terminal
        .press(&Script::then_say(steps, "Typed.").words());
    let asked = || {
        let requests = model.requests().into_iter();
        requests
            .filter(|one| !tools(one).is_empty())
            .collect::<Vec<_>>()
    };
    let end = Instant::now() + run.rig.patience;
    while asked().is_empty() {
        assert!(Instant::now() < end, "Claude Code waits for ever");
        std::thread::sleep(Duration::from_secs(1));
        run.terminal.press("\r");
    }
    std::fs::write(back, "").expect("a file");
    run.server.set_down(false);
    until(&run, "the late answer", || !run.server.heard().is_empty());
    // Those on their way had their list before the answer came. The registering goes on for most of a second after this.
    std::thread::sleep(Duration::from_millis(300));
    let before = asked().len();
    until(&run, "more steps", || asked().len() >= before + 3);
    Some(asked()[before..].iter().map(has_our_tools).collect())
}

#[test]
fn a_turn_that_runs_while_tools_are_registered_asks_nothing_without_them() {
    if let Some(has) = has_while_registering(Step::Wait(100), |_| {}) {
        assert!(has.iter().all(|has| *has), "{has:?}");
    }
}

#[test]
fn a_call_of_a_tool_that_is_not_there_yet_waits_for_the_tools() {
    if let Some(has) = has_while_registering(call("no_such_tool", json!({})), |_| {}) {
        assert!(has.iter().all(|has| *has), "{has:?}");
    }
}

#[test]
fn a_subagent_that_starts_while_tools_are_registered_asks_nothing_without_them() {
    let step = Step::Delegate {
        tool: "read_ticket".to_owned(),
        arguments: json!({"number": 9}),
    };
    // One that was called just before the answer then starts in the middle of the registering.
    let slow_start = |rig: &Rig| {
        let spawn = r#"on("agent.spawn", async (_, event, next) => {"#;
        let slowed = r#"on("agent.spawn", async ($, event, next) => { await pause($, 500);"#;
        change_adapter(rig, spawn, slowed);
    };
    if let Some(has) = has_while_registering(step, slow_start) {
        assert!(has.iter().all(|has| *has), "{has:?}");
    }
}

/// A conversation begins without one of Hopper's tools, as an older version would have it, and goes on once the program
/// is ended. Then a line is typed, or a post comes. The tools that the first request after that lacks.
fn lacks_after_going_on(typed: bool, prepare: impl Fn(&Rig)) -> Option<Vec<String>> {
    let (rig, model) = support::set_up(&json!({}))?;
    prepare(&rig);
    let server = StandIn::start();
    server.lacks(&["read_ticket"]);
    let mut run = rig.run(server, None);
    let first = run.server.post(&Script::say("One.").words());
    run.end_of(&first);
    let conversation = run.conversation();
    run.entries(|kind| matches!(kind, EntryKind::Said { .. }));
    run.terminal.kill();
    assert!(!has_tool(&model.requests()[0], "mcp__hopper__read_ticket"));
    run.server.lacks(&[]);
    let asked = model.requests().len();

    let Run { server, rig, .. } = run;
    let mut run = rig.run(server, Some(conversation));
    if typed {
        until(&run, "the session that goes on", || {
            let heard = run.server.heard();
            let opened = heard.iter().filter(|one| matches!(one, Heard::Opened(_)));
            opened.count() == 2
        });
        std::thread::sleep(Duration::from_secs(2));
        run.types(&Script::say("Two.").words());
    } else {
        run.server.post(&Script::say("Two.").words());
    }
    Some(lacked_by_two(&run, &model, asked))
}

/// The tools that the first request with "Two." in it lacks, of those after so many.
fn lacked_by_two(run: &Run, model: &Model, asked: usize) -> Vec<String> {
    // The request for a title has the words too, and no tools at all.
    let turn = || {
        let reads = |request: &Value| {
            !tools(request).is_empty() && request["messages"].to_string().contains("Two.")
        };
        model.requests().into_iter().skip(asked).find(reads)
    };
    until(run, "a turn with the words", || turn().is_some());
    let request = &turn().expect("its request");
    let ours = hopper_engine::tools::of(Role::Foreman).into_iter();
    let lacked = ours.filter(|tool| !has_tool(request, &format!("mcp__hopper__{}", tool.name)));
    lacked.map(|tool| tool.name).collect()
}

/// The server has a new tool, and somebody types `/clear`. A line is typed, or a post comes, while the tools are being
/// registered. The tools that its request lacks.
fn lacks_after_clear(typed: bool) -> Option<Vec<String>> {
    let (rig, model) = support::set_up(&json!({}))?;
    slow_registering(&rig);
    let server = StandIn::start();
    server.lacks(&["read_ticket"]);
    let mut run = rig.run(server, None);
    let first = run.server.post(&Script::say("One.").words());
    run.end_of(&first);
    run.server.lacks(&[]);
    let asked = model.requests().len();
    run.types("/clear");
    until(&run, "the new conversation", || {
        let heard = run.server.heard();
        let opened = heard.iter().filter(|one| matches!(one, Heard::Opened(_)));
        opened.count() == 2
    });
    let words = Script::say("Two.").words();
    if typed {
        run.types(&words);
    } else {
        run.server.post(&words);
    }
    Some(lacked_by_two(&run, &model, asked))
}

#[test]
fn a_post_right_after_clear_is_read_with_the_tools_that_came_since() {
    if let Some(lacked) = lacks_after_clear(false) {
        assert_eq!(lacked, Vec::<String>::new());
    }
}

#[test]
fn a_line_typed_right_after_clear_is_read_with_the_tools_that_came_since() {
    if let Some(lacked) = lacks_after_clear(true) {
        assert_eq!(lacked, Vec::<String>::new());
    }
}

#[test]
fn a_line_typed_in_a_conversation_that_goes_on_is_read_with_the_tools_that_came_since() {
    if let Some(lacked) = lacks_after_going_on(true, |_| {}) {
        assert_eq!(lacked, Vec::<String>::new());
    }
}

#[test]
fn a_post_in_a_conversation_that_goes_on_is_read_with_the_tools_that_came_since() {
    if let Some(lacked) = lacks_after_going_on(false, |_| {}) {
        assert_eq!(lacked, Vec::<String>::new());
    }
}

/// Claude Code waits for none of the adapter's calls to ask again, so those of a turn's start can come too late for it.
#[test]
fn a_tool_that_was_held_back_is_read_also_when_the_turn_asks_for_it_too_late() {
    let ask = r#"if (heldBack.size > 0) $.ui.invalidate("tool.offer");"#;
    let late = r#"if (heldBack.size > 0) pause($, 500).then(() => $.ui.invalidate("tool.offer"));"#;
    if let Some(lacked) = lacks_after_going_on(false, |rig| change_adapter(rig, ask, late)) {
        assert_eq!(lacked, Vec::<String>::new());
    }
}

/// Claude Code asks the adapter for the prompt again, and sends the copy that it stored instead. Another version may not.
#[test]
fn a_restart_keeps_the_old_prompt_until_the_conversation_is_summed_up() {
    let Some((rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    let (mut run, ..) = play(rig, &Script::say("One."));
    let conversation = run.conversation();
    run.terminal.kill();
    let prompt = run.rig.folder.join("files/claude-code/foreman-prompt.md");
    std::fs::write(prompt, "You are the Foreman, as a newer version has it.").expect("a file");
    let Run { server, rig, .. } = run;
    let mut run = rig.run(server, Some(conversation));
    let system_of = |words: &str| {
        let requests = model.requests();
        let turn = requests.iter().find(|request| {
            !tools(request).is_empty() && request["messages"].to_string().contains(words)
        });
        turn.expect("its request")["system"].to_string()
    };

    let post = run.server.post(&Script::say("Two.").words());
    run.end_of(&post);
    let restarted = system_of("Two.");
    run.types("/compact");
    run.until("a summary", |heard| {
        heard.contains(&Heard::Compacted).then_some(())
    });
    let post = run.server.post(&Script::say("Three.").words());
    run.end_of(&post);
    let summed_up = system_of("Three.");

    assert!(!restarted.contains("a newer version"), "{restarted}");
    assert!(summed_up.contains("a newer version"), "{summed_up}");
}

#[test]
fn what_a_subagent_left_is_saved_at_a_start_before_the_server_has_answered() {
    let Some((mut rig, model)) = support::set_up(&json!({})) else {
        return;
    };
    rig.role = Role::Operator;
    let work = rig.folder.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let copy = work.join(".claude/worktrees/agent-a1");
    let at = copy.display().to_string();
    git(
        &work,
        &["worktree", "add", "-q", "-b", "worktree-agent-a1", &at],
    );
    std::fs::write(copy.join("half.txt"), "half").expect("a file");
    let server = StandIn::start();
    server.set_down(true);
    let mut run = rig.run(server, None);
    until(&run, "the end of the copy", || !copy.exists());
    assert!(run.server.heard().is_empty(), "the server has answered");
    let saved = ("worktree-agent-a1".to_owned(), "A\thalf.txt".to_owned());
    assert_eq!(left(&work), [saved]);

    run.server.set_down(false);
    let post = run.server.post(&Script::say("Read it.").words());
    run.end_of(&post);
    let read = model
        .requests()
        .into_iter()
        .find(|request| !is_judge(request));
    let read = read.expect("a turn").to_string();
    let merge = "git merge --squash worktree-agent-a1";
    assert_eq!(read.matches(merge).count(), 1, "{read}");
}
