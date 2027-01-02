//! What only omp can get wrong. Everything that any engine has to do is in the contract.

use crate::support;
use crate::support::model::{Model, words};
use hopper_domain::comeback::ProgramEnd;
use hopper_engine::wire::Ending;
use hopper_engine::{EntryKind, ModelChoice, Models, Once, Position, Role};
use hopper_fake_engine::contract::{self, Quit, Rig, Run};
use hopper_fake_engine::real::{git, play, returned};
use hopper_fake_engine::stand_in::{Heard, RULES, StandIn};
use hopper_fake_engine::{RED, Script, Step};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn shell(command: &str) -> Step {
    Step::Call {
        tool: "bash".to_owned(),
        arguments: json!({"command": command}),
    }
}

/// The requests of the session itself: they offer tools, and questions about the model do not.
fn turns(model: &Model) -> Vec<Value> {
    let offers_tools = |request: &Value| request["tools"].as_array().is_some_and(|t| !t.is_empty());
    model.requests().into_iter().filter(offers_tools).collect()
}

#[test]
fn the_rules_are_in_the_system_prompt_and_nothing_else_costs_a_request() {
    let Some((rig, model)) = support::set_up("") else {
        return;
    };
    let (_run, end, _) = play(rig, &Script::say("Done."));
    assert_eq!(end.how, Ending::Finished);
    // A title or a guess at the next message would come right after the turn.
    std::thread::sleep(std::time::Duration::from_secs(2));
    let turns = turns(&model);
    assert_eq!(turns.len(), 1);
    let system: String = turns[0]["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .filter(|message| message["role"] == "system")
        .map(words)
        .collect();
    let own = system.find("You are the Foreman of this worksite");
    // In the place of omp's own prompt, with the skills it can read and the server's rules after it.
    assert_eq!(own, Some(0), "{system}");
    assert!(system.contains("\n- merging: ") && system.contains(RULES));
    let probe = "What is 17 times 23?";
    let others: Vec<_> = model
        .requests()
        .into_iter()
        .filter(|request| request["tools"].as_array().is_none_or(Vec::is_empty))
        // omp asks this of a model it does not know, to learn whether it thinks. A known one is never asked.
        .filter(|request| !request["messages"].to_string().contains(probe))
        .collect();
    assert_eq!(others, Vec::<Value>::new());
}

/// How often each request that offers tools has the line about temporary files in its system prompt.
fn told_of_temporary_files(model: &Model) -> Vec<usize> {
    let rule = include_str!("../../temporary-files.md");
    let line = rule.lines().last().expect("the line");
    turns(model)
        .iter()
        .map(|turn| {
            let messages = turn["messages"].as_array().expect("messages");
            let system = messages.iter().filter(|m| m["role"] == "system");
            let system: String = system.map(words).collect();
            system.matches(line).count()
        })
        .collect()
}

#[test]
fn every_role_is_told_once_where_temporary_files_go() {
    for role in [Role::Foreman, Role::Operator] {
        let Some((mut rig, model)) = support::set_up("") else {
            return;
        };
        rig.role = role;
        let (_run, end, _) = play(rig, &Script::say("Done."));
        assert_eq!(end.how, Ending::Finished);
        assert_eq!(told_of_temporary_files(&model), [1], "{role:?}");
    }
}

/// A Checker is a question with a folder. A question without one has no tool to make a file with.
#[test]
fn a_question_is_told_where_temporary_files_go_only_when_it_has_a_folder() {
    for (has_folder, told) in [(true, 1), (false, 0)] {
        let Some((rig, model)) = support::set_up("") else {
            return;
        };
        let asked = rig.engine.run_once(&Once {
            prompt: Script::say("{}").words(),
            schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
            cwd: has_folder.then(|| rig.folder.join("work")),
            limit: rig.patience,
            models: Models::default(),
        });
        assert_eq!(asked.answer, Ok(json!({})));
        assert_eq!(told_of_temporary_files(&model), [told]);
    }
}

#[test]
fn a_role_without_rules_adds_nothing_to_the_system_prompt() {
    let Some((rig, model)) = support::set_up("") else {
        return;
    };
    let server = StandIn::start();
    server.has_no_rules();
    let mut run = rig.run(server, None);
    let post = run.server.post(&Script::say("Done.").words());
    assert_eq!(run.end_of(&post).how, Ending::Finished);
    let turns = turns(&model);
    let messages = turns[0]["messages"].as_array().expect("messages");
    let system = messages
        .iter()
        .filter(|message| message["role"] == "system");
    let system: Vec<String> = system.map(words).collect();
    assert!(!system.is_empty() && !system.concat().contains(RULES));
    assert!(
        system
            .iter()
            .all(|part| part != "null" && !part.trim().is_empty())
    );
}

#[test]
fn an_agent_whose_conversation_omp_shortens_by_itself_asks_nothing_before_it_knows_where_it_stands()
{
    let settings = "compaction: {keepRecentTokens: 1, thresholdTokens: 30000}";
    let Some((rig, model)) = support::set_up(settings) else {
        return;
    };
    let server = StandIn::start();
    server.remind("You hold ticket 7.");
    let mut run = rig.run(server, None);
    // In the middle of a turn, and then when the next one starts.
    let much = || shell("seq -f 'line %g of quite a few' 1 1500");
    let many = [much(), much(), much(), much(), much(), much()];
    for script in [
        Script::then_say(many, "Done."),
        Script::say("Done again."),
        Script::say("And again."),
    ] {
        let post = run.server.post(&script.words());
        run.end_of(&post);
    }
    let turns = turns(&model);
    let is_for_a_summary = |turn: &&Value| {
        let last = turn["messages"].as_array().and_then(|all| all.last());
        last.is_some_and(|last| words(last).contains("Write a handoff document"))
    };
    // How the conversation begins, after the system prompt. That is new once it was shortened.
    let beginnings: Vec<(String, bool)> = turns
        .iter()
        .filter(|turn| !is_for_a_summary(turn))
        .map(|turn| {
            let messages = turn["messages"].as_array().expect("messages");
            let told = messages
                .iter()
                .any(|message| words(message).contains("You hold ticket 7."));
            (words(&messages[1]), told)
        })
        .collect();
    let shortened = beginnings.windows(2).position(|two| two[1].0 != two[0].0);
    let shortened = shortened.expect("nothing was shortened") + 1;
    assert!(
        beginnings[shortened..].iter().all(|(_, told)| *told),
        "{beginnings:?}"
    );
    let heard = run.server.heard();
    let ends = heard.iter().filter(|h| matches!(h, Heard::TurnEnded(_)));
    assert_eq!(ends.count(), 3, "it starts no turn");
}

/// Has an agent on this model read an image outside its folder, where the server keeps files too. Answers with what the
/// tool returned, with the requests that carried an image, and with the models that were asked.
fn look(model: &str, question: &str) -> Option<(String, usize, BTreeSet<String>)> {
    let (mut rig, stand_in) = support::set_up("")?;
    rig.models.own.model = Some(model.to_owned());
    let image = rig.folder.join("red.png");
    std::fs::write(&image, RED).expect("an image");
    let read = Step::Call {
        tool: "read".to_owned(),
        arguments: json!({"path": format!("{}{question}", image.display())}),
    };
    let (_run, end, entries) = play(rig, &Script::then_say([read], "Done."));
    assert_eq!(end.how, Ending::Finished);
    let requests = stand_in.requests();
    let has_image = |request: &&Value| request.to_string().contains("data:image/");
    let asked = requests.iter().filter_map(|r| r["model"].as_str());
    let said = returned(&entries).remove(0).0;
    Some((
        said,
        requests.iter().filter(has_image).count(),
        asked.map(str::to_owned).collect(),
    ))
}

#[test]
fn only_a_model_that_sees_images_is_shown_one_and_no_other_is_asked_instead() {
    let looks = [
        ("standin/eyes", ""),
        ("standin/m", ""),
        ("standin/m", "?q=Which colour?"),
    ];
    let looks = looks.map(|(model, question)| std::thread::spawn(move || look(model, question)));
    let [Some(sees), Some(blind), Some(asks)] = looks.map(|look| look.join().expect("a look"))
    else {
        return;
    };
    let only = |model: &str| BTreeSet::from([model.to_owned()]);
    assert_eq!((sees.1, sees.2), (1, only("eyes")));
    // It learns what the file is, and nothing that it could take for what is in it.
    assert_eq!((blind.1, blind.2), (0, only("m")));
    assert!(blind.0.contains("MIME: image/png"), "{}", blind.0);
    assert!(!blind.0.contains("vision model"), "{}", blind.0);
    assert_eq!((asks.1, asks.2), (0, only("m")), "{}", asks.0);
}

#[test]
fn a_shell_command_cannot_see_the_key() {
    let Some((rig, _model)) = support::set_up("") else {
        return;
    };
    let script = Script::then_say([shell("echo \"key=[$HOPPER_KEY]\"")], "Done.");
    let (_run, _, entries) = play(rig, &script);
    let results = returned(&entries);
    assert!(results[0].0.contains("key=[]"), "{results:?}");
}

#[test]
fn a_tool_the_person_wants_to_be_asked_about_runs_and_a_forbidden_one_does_not() {
    let both = ["prompt", "deny"].map(|policy| {
        let settings = format!("tools: {{approvalMode: always-ask, approval: {{bash: {policy}}}}}");
        std::thread::spawn(move || {
            let (rig, _model) = support::set_up(&settings)?;
            let (_run, _, entries) = play(rig, &Script::then_say([shell("echo RAN")], "Done."));
            Some(returned(&entries))
        })
    });
    let [asked, forbidden] = both.map(|run| run.join().expect("a run"));
    let (Some(asked), Some(forbidden)) = (asked, forbidden) else {
        return;
    };
    assert!(asked[0].0.contains("RAN") && !asked[0].1, "{asked:?}");
    assert!(
        !forbidden[0].0.contains("RAN") || forbidden[0].1,
        "{forbidden:?}"
    );
}

#[test]
fn a_new_conversation_is_told_to_the_server() {
    let Some((rig, _model)) = support::set_up("") else {
        return;
    };
    let (mut run, _, _) = play(rig, &Script::say("One."));
    let first = run.conversation();
    run.types("/new");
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
    assert!(page.entries.iter().any(|entry| entry.kind
        == EntryKind::Said {
            text: "Two.".into()
        }));
}

/// omp moves to a temporary folder when it is started in the person's home.
#[test]
fn an_agent_works_in_the_home_folder_when_its_worksite_is_there() {
    let Some((mut rig, _model)) = support::set_up("") else {
        return;
    };
    let work = rig.folder.join("work");
    for (_, value) in rig.env.iter_mut().filter(|(name, _)| name == "HOME") {
        *value = work.clone().into();
    }
    let text = |value: &std::ffi::OsString| value.to_str().expect("text").to_owned();
    let env = rig
        .env
        .iter()
        .map(|(name, value)| (text(name), text(value)));
    let program = support::program().expect("omp").display().to_string();
    rig.engine = Box::new(hopper_omp::Recipe::new(program, env.collect()));

    let asked = rig.engine.run_once(&Once {
        prompt: Script::then_say([shell("touch asked")], "{}").words(),
        schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
        cwd: Some(work.clone()),
        limit: rig.patience,
        models: Models::default(),
    });
    assert_eq!(asked.answer, Ok(json!({})));
    let (_run, ..) = play(rig, &Script::then_say([shell("touch told")], "Done."));
    let made = ["asked", "told"].map(|name| work.join(name).is_file());
    assert_eq!(made, [true, true], "a question, and a session");
}

#[test]
fn a_question_without_a_folder_gets_no_tool() {
    // The person's settings for subagents go with every question, also with one that can call none.
    let subagents = ModelChoice {
        model: Some("standin/small".into()),
        effort: Some("low".into()),
    };
    for subagents in [ModelChoice::default(), subagents] {
        let Some((rig, model)) = support::set_up("") else {
            return;
        };
        let asked = rig.engine.run_once(&Once {
            prompt: Script::say("{}").words(),
            schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
            cwd: None,
            limit: rig.patience,
            models: Models {
                subagents,
                ..Models::default()
            },
        });
        assert_eq!(asked.answer, Ok(json!({})));
        let requests = model.requests();
        let offered = requests.iter().filter_map(|one| one["tools"].as_array());
        let offered: Vec<_> = offered
            .flatten()
            .map(|tool| &tool["function"]["name"])
            .collect();
        assert_eq!(offered, ["yield"], "only the one that it answers with");
    }
}

fn openings(run: &Run) -> usize {
    let heard = run.server.heard();
    let opened = |heard: &&Heard| matches!(heard, Heard::Opened(_));
    heard.iter().filter(opened).count()
}

/// omp's own command keeps the environment that omp had at its end.
#[test]
fn an_agent_that_the_person_restarts_goes_on_taking_posts() {
    let Some((rig, _model)) = support::set_up("") else {
        return;
    };
    let (mut run, ..) = play(rig, &Script::say("One."));
    assert_eq!(openings(&run), 1);
    run.types("/restart");
    run.until("another start", |heard| {
        let opened = heard.iter().filter(|h| matches!(h, Heard::Opened(_)));
        (opened.count() == 2).then_some(())
    });
    let script = Script::then_say([shell("echo \"key=[$HOPPER_KEY]\"")], "Two.");
    let post = run.server.post(&script.words());
    assert_eq!(run.end_of(&post).answer.as_deref(), Some("Two."));
    let results = returned(&run.entries(|kind| matches!(kind, EntryKind::Returned { .. })));
    assert!(results[0].0.contains("key=[]"), "{results:?}");
}

#[test]
fn a_person_can_put_right_what_keeps_omp_from_working() {
    let Some((rig, _model)) = support::set_up("") else {
        return;
    };
    let models = rig.folder.join("home/.omp/agent/models.yml");
    let away = models.with_extension("away");
    std::fs::rename(&models, &away).expect("no model");
    let mut run = rig.start();
    let post = run.server.post(&Script::say("At last.").words());
    let patience = std::time::Instant::now() + run.rig.patience;
    while !run.terminal.output().contains("cannot start a turn") {
        assert!(std::time::Instant::now() < patience, "it says nothing");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert!(run.terminal.is_running(), "the person was thrown out");
    std::fs::rename(&away, &models).expect("a model");
    run.types("/restart");
    assert_eq!(run.end_of(&post).answer.as_deref(), Some("At last."));
}

#[test]
fn open_to_dos_start_no_turn() {
    let Some((rig, model)) = support::set_up("") else {
        return;
    };
    let to_do = Step::Call {
        tool: "todo".to_owned(),
        arguments: json!({"op": "init", "items": ["Wait for the operator"]}),
    };
    let (_run, _, entries) = play(rig, &Script::then_say([to_do], "Done."));
    let results = returned(&entries);
    assert!(!results[0].1, "{results:?}");
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert_eq!(turns(&model).len(), 2, "a call, and the answer");
}

/// Has a subagent write `probe.txt` with omp's own tool, under settings of the person's that say the opposite of ours.
/// Answers with whether the file is in the agent's folder afterwards, and everything the model read.
fn a_subagent_writes(
    role: Role,
    isolated: bool,
    only_some_folders: bool,
) -> Option<(bool, String)> {
    let settings = match role {
        Role::Foreman => "task: {isolation: {enabled: false, apply: true}}",
        Role::Operator => "task: {isolation: {enabled: false, apply: false}}",
    };
    let settings = format!("{settings}\nbash: {{enabled: false}}");
    let (mut rig, model) = support::set_up(&settings)?;
    rig.role = role;
    let work = rig.folder.join("work");
    let git = |args: &[&str]| git(&work, args);
    // A copy is made of a commit.
    for name in ["here", "not-here"] {
        std::fs::create_dir(work.join(name)).expect("a folder");
        std::fs::write(work.join(name).join("a.txt"), "one").expect("a file");
    }
    git(&["add", "here", "not-here"]);
    git(&["commit", "-q", "-m", "Start"]);
    if only_some_folders {
        git(&["sparse-checkout", "set", "--cone", "here"]);
    }
    let before = git(&["status", "--porcelain"]);

    let look = shell("echo \"at=[$(pwd -P)] file=[$(cat probe.txt)]\"");
    let outside = rig.folder.join("outside.txt");
    let steps = [
        Step::Write("probe.txt".into()),
        Step::Write(outside.clone()),
        look,
    ];
    let worker = Script::then_say(steps, "Done.");
    let mut task = json!({
        "agent": "task",
        "name": "Work",
        "task": worker.words(),
        "solutionSpace": "none",
    });
    if isolated {
        task["isolated"] = json!(true);
    }
    let server = StandIn::start();
    let mut run = rig.run(server, None);
    let spawn = Step::Call {
        tool: "task".to_owned(),
        arguments: json!({"context": "A test.", "tasks": [task]}),
    };
    // Long enough for a subagent that runs in the background.
    let post = run
        .server
        .post(&Script::then_say([spawn, Step::Wait(8000)], "Done.").words());
    run.end_of(&post);
    let read = json!(model.requests()).to_string();
    // The script says `at=[$(pwd`, and only its answer has a path there.
    assert!(read.contains("at=[/"), "no subagent ran: {read}");
    let at_home = read.contains(&format!("at=[{}]", work.display()));
    assert_eq!(at_home, !isolated, "{read}");
    assert!(outside.exists(), "{read}");
    // Nobody takes a folder that was left out for one that was deleted.
    let after = git(&["status", "--porcelain"]);
    let changed: Vec<_> = after.lines().filter(|l| !before.contains(l)).collect();
    assert!(changed.iter().all(|l| *l == "?? probe.txt"), "{changed:?}");
    Some((work.join("probe.txt").exists(), read))
}

#[test]
fn what_a_foremans_subagent_changes_stays_in_its_own_copy() {
    let Some((came_back, read)) = a_subagent_writes(Role::Foreman, true, false) else {
        return;
    };
    assert!(read.contains("file=[written]"), "{read}");
    assert!(!came_back);
}

#[test]
fn a_foremans_subagent_without_a_copy_writes_into_its_folder() {
    let Some((written, read)) = a_subagent_writes(Role::Foreman, false, false) else {
        return;
    };
    assert!(read.contains("file=[written]"), "{read}");
    assert!(written);
}

#[test]
fn what_an_operators_subagent_changes_comes_back() {
    for only_some_folders in [false, true] {
        let done = a_subagent_writes(Role::Operator, true, only_some_folders);
        let Some((came_back, read)) = done else {
            return;
        };
        assert!(read.contains("file=[written]"), "{read}");
        assert!(came_back);
    }
}

/// The conversation begins without one of Hopper's tools, as an older version would have it.
#[test]
fn a_post_in_a_conversation_that_goes_on_is_read_with_the_tools_that_came_since() {
    let Some((rig, model)) = support::set_up("") else {
        return;
    };
    let server = StandIn::start();
    server.lacks(&["read_ticket"]);
    let mut run = rig.run(server, None);
    let first = run.server.post(&Script::say("One.").words());
    run.end_of(&first);
    let conversation = run.conversation();
    run.entries(|kind| matches!(kind, EntryKind::Said { .. }));
    run.terminal.kill();
    run.server.lacks(&[]);
    let asked = turns(&model).len();

    let Run { server, rig, .. } = run;
    let mut run = rig.run(server, Some(conversation));
    let second = run.server.post(&Script::say("Two.").words());
    assert_eq!(run.end_of(&second).answer.as_deref(), Some("Two."));
    let turns = turns(&model);
    let lacked = |request: &Value| {
        let tools = request["tools"].as_array().expect("tools");
        let shown: BTreeSet<_> = tools
            .iter()
            .filter_map(|tool| tool["function"]["name"].as_str())
            .collect();
        let ours = hopper_engine::tools::of(Role::Foreman).into_iter();
        let lacked = ours.filter(|tool| !shown.contains(tool.name.as_str()));
        lacked.map(|tool| tool.name).collect::<Vec<_>>()
    };
    assert_eq!(lacked(&turns[0]), ["read_ticket"], "at first");
    assert_eq!(lacked(&turns[asked]), Vec::<String>::new());
}

/// As when a foreman gets a checkout of its own, and goes on with what it said in the person's folder.
#[test]
fn a_conversation_from_another_folder_goes_on_in_the_agents_own() {
    let Some((rig, _model)) = support::set_up("") else {
        return;
    };
    let before = rig.folder.join("before");
    std::fs::create_dir(&before).expect("a folder");
    let (mut run, ..) = play(rig, &Script::say("One."));
    let conversation = run.conversation();
    run.terminal.kill();
    let file = std::path::Path::new(&conversation.0);
    let text = std::fs::read_to_string(file).expect("a conversation");
    let work = run.rig.folder.join("work");
    assert!(text.contains("/work\"}"), "{text}");
    std::fs::write(file, text.replace("/work", "/before")).expect("a file");

    let Run { server, rig, .. } = run;
    let mut run = rig.run(server, Some(conversation));
    let script = Script::then_say([shell("echo \"at=[$(pwd -P)]\"")], "Two.");
    let post = run.server.post(&script.words());
    assert_eq!(run.end_of(&post).answer.as_deref(), Some("Two."));
    let results = returned(&run.entries(|kind| matches!(kind, EntryKind::Returned { .. })));
    let here = format!("at=[{}]", work.display());
    assert!(results[0].0.contains(&here), "{results:?}");
}

/// Its folder is a worktree of the person's repository, and a copy of one could still share its branch and its index.
#[test]
fn a_foremans_subagent_publishes_from_its_copy_and_leaves_the_folder_alone() {
    let Some((mut rig, model)) = support::set_up("") else {
        return;
    };
    let work = rig.folder.join("work");
    let main = rig.folder.join("main");
    std::fs::rename(&work, &main).expect("a repository");
    git(&main, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    git(&rig.folder, &["init", "-q", "--bare", "origin.git"]);
    let origin = rig.folder.join("origin.git");
    let address = origin.to_str().expect("text");
    git(&main, &["remote", "add", "origin", address]);
    git(&main, &["worktree", "add", "-q", "--detach", "../work"]);
    let before = git(&work, &["rev-parse", "HEAD"]);

    // Only for this repository, as with a second account.
    for (key, value) in [("user.name", "Them"), ("user.email", "them@example.com")] {
        git(&main, &["config", key, value]);
    }

    let publish = "git checkout -q -b small && git add -A && git commit -q -m Small && \
        git push -q origin small";
    let steps = [Step::Write("probe.txt".into()), shell(publish)];
    let worker = Script::then_say(steps, "Done.");
    rig.role = Role::Foreman;
    let server = StandIn::start();
    let mut run = rig.run(server, None);
    let task = json!({
        "agent": "task",
        "name": "Work",
        "task": worker.words(),
        "solutionSpace": "none",
        "isolated": true,
    });
    let spawn = Step::Call {
        tool: "task".to_owned(),
        arguments: json!({"context": "A test.", "tasks": [task]}),
    };
    let post = run
        .server
        .post(&Script::then_say([spawn, Step::Wait(8000)], "Done.").words());
    run.end_of(&post);

    let read = json!(model.requests()).to_string();
    let branches = git(&origin, &["branch", "--list"]);
    assert!(branches.contains("small"), "{branches} {read}");
    let files = git(&origin, &["ls-tree", "--name-only", "small"]);
    assert_eq!(files, "probe.txt");
    let author = git(&origin, &["log", "-1", "--format=%an <%ae>", "small"]);
    assert_eq!(author, "Them <them@example.com>");
    assert_eq!(git(&work, &["rev-parse", "HEAD"]), before);
    assert_eq!(git(&work, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");
    assert_eq!(git(&work, &["status", "--porcelain"]), "");
    assert_eq!(git(&main, &["status", "--porcelain"]), "");
}

/// The model and the effort of each request, without those that say the same as the one before.
/// Before omp first uses a model it doesn't know, it tries what efforts the model takes. Those
/// requests are one message, without a system prompt, and are no agent's.
fn worked_with(model: &Model) -> Vec<[String; 2]> {
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let requests = model.requests();
    let mut all: Vec<_> = requests
        .iter()
        .filter(|request| {
            request["messages"]
                .as_array()
                .is_some_and(|all| all.len() > 1)
        })
        .map(|request| [&request["model"], &request["reasoning_effort"]].map(word))
        .collect();
    all.dedup();
    all
}

#[test]
fn an_agent_its_subagents_and_a_check_work_with_what_is_set_for_them() {
    let choice = |model: Option<&str>, effort: &str| ModelChoice {
        model: model.map(str::to_owned),
        effort: Some(effort.into()),
    };
    // Its subagent asks for the most effort. What the person set counts before it.
    let task = json!({
        "agent": "task",
        "task": Script::say("Done.").words(),
        "solutionSpace": "none",
        "effort": "hi",
    });
    let task = Step::Call {
        tool: "task".to_owned(),
        arguments: json!({"context": "A test.", "tasks": [task]}),
    };
    // Long enough for a subagent that runs in the background.
    let steps = [task, Step::Wait(4000)];
    for (subagents, expected) in [
        (choice(Some("standin/small"), "low"), ["small", "low"]),
        // Its agent's model has a colon in its name.
        (choice(None, "low"), ["deep:free", "low"]),
    ] {
        let Some((mut rig, model)) = support::set_up("") else {
            return;
        };
        rig.models = Models {
            own: choice(Some("standin/deep:free"), "medium"),
            subagents,
        };
        let own = ["deep:free", "medium"];
        let asked = rig.engine.run_once(&Once {
            prompt: Script::then_say(steps.clone(), "{}").words(),
            schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
            cwd: Some(rig.folder.join("work")),
            limit: rig.patience,
            models: rig.models.clone(),
        });
        assert_eq!(asked.answer, Ok(json!({})));
        assert_eq!(worked_with(&model), [own, expected, own]);
        let (_run, ..) = play(rig, &Script::then_say(steps.clone(), "Done."));
        let all = worked_with(&model);
        assert_eq!(all, [own, expected, own, expected, own]);
    }
}

#[test]
fn the_models_are_listed_without_asking_one() {
    let Some((rig, model)) = support::set_up("") else {
        return;
    };
    let listed = rig.engine.models().expect("a list");
    let find = |name: &str| {
        let one = listed.iter().find(|one| one.name == name);
        one.unwrap_or_else(|| panic!("no {name} in {listed:?}"))
    };
    let deep = find("standin/deep:free");
    assert_eq!(
        (deep.label.as_str(), deep.group.as_deref()),
        ("deep", Some("standin"))
    );
    assert!(deep.efforts.iter().any(|word| word == "high"), "{deep:?}");
    let known = rig.engine.can().efforts;
    assert!(
        deep.efforts
            .iter()
            .all(|word| known.contains(&word.as_str()))
    );
    // This one does not think, so there is nothing to set.
    assert!(find("standin/flat").efforts.is_empty());
    assert_eq!(model.requests().len(), 0);
}

/// Two edits against one rule, and what the model is shown in the end.
fn breaks_a_code_rule_twice(theirs: Option<&str>) -> Option<String> {
    let (rig, model) = support::set_up("")?;
    if let Some(theirs) = theirs {
        let folder = rig.folder.join("home/.omp/agent/rules");
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("py-no-bare-except.md"), theirs).expect("a rule");
    }
    let write = |name: &str| Step::Call {
        tool: "write".to_owned(),
        arguments: json!({"path": name, "content": "try:\n    go()\nexcept:\n    stop()\n"}),
    };
    let work = rig.folder.join("work");
    let script = Script::then_say([write("a.py"), write("b.py"), shell("true")], "Done.");
    let (_run, end, _) = play(rig, &script);
    assert_eq!(end.how, Ending::Finished);
    assert!(work.join("a.py").is_file() && work.join("b.py").is_file());
    let turns = turns(&model);
    let messages = turns.last().expect("a turn")["messages"].as_array();
    let said: Vec<String> = messages.expect("messages").iter().map(words).collect();
    Some(said.join("\n"))
}

const TOLD: &str = "rule=\"py-no-bare-except\"";

#[test]
fn an_edit_against_a_code_rule_stands_and_is_told_of_once() {
    let Some(said) = breaks_a_code_rule_twice(None) else {
        return;
    };
    assert_eq!(said.matches(TOLD).count(), 1, "{said}");
}

#[test]
fn a_code_rule_that_the_person_has_too_is_told_in_their_words_alone() {
    let theirs = "---\ndescription: \"Theirs\"\ncondition: 'except:'\nscope: \"tool:write(*.py)\"\n\
                  interruptMode: never\n---\n\nThe person's own copy.\n";
    let Some(said) = breaks_a_code_rule_twice(Some(theirs)) else {
        return;
    };
    assert_eq!(said.matches(TOLD).count(), 1, "{said}");
    assert!(said.contains("The person's own copy."), "{said}");
}

/// What the person has of their own under the names of our skills: a plugin with all of them, and one beside it.
fn skills_of_the_person(rig: &Rig) {
    let omp = rig.folder.join("home/.omp");
    let plugin = omp.join("plugins/cache/plugins/shop___zebra___0.1.0");
    let write = |path: std::path::PathBuf, text: &str| {
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        std::fs::write(path, text).expect("a file");
    };
    let skill = |name: &str, about: &str| format!("---\nname: {name}\ndescription: {about}\n---\n");
    for name in [
        "writing-tests",
        "pull-request",
        "browser-checks",
        "merging",
        "walkthrough",
        "outbox",
        "stripes",
    ] {
        let path = plugin.join("skills").join(name).join("SKILL.md");
        write(path, &skill(name, "from-a-plugin"));
    }
    write(
        omp.join("agent/skills/pull-request/SKILL.md"),
        &skill("pull-request", "the-persons-own"),
    );
    write(
        plugin.join("package.json"),
        r#"{"name": "zebra", "version": "0.1.0", "omp": {}}"#,
    );
    let installed = json!({
        "version": 2,
        "plugins": {"zebra@shop": [{
            "scope": "user",
            "installPath": plugin,
            "version": "0.1.0",
            "installedAt": "2026-01-01T00:00:00.000Z",
            "lastUpdated": "2026-01-01T00:00:00.000Z",
        }]},
    });
    write(
        omp.join("plugins/installed_plugins.json"),
        &installed.to_string(),
    );
}

#[test]
fn only_a_foreman_has_the_skill_for_merging() {
    for (role, merging) in [(Role::Foreman, 1), (Role::Operator, 0)] {
        let Some((mut rig, model)) = support::set_up("") else {
            return;
        };
        rig.role = role;
        play(rig, &Script::say("Done."));
        let turns = turns(&model);
        let messages = turns[0]["messages"].as_array().expect("messages");
        let system = messages.iter().filter(|m| m["role"] == "system");
        let system: String = system.map(words).collect();
        let offered = |name: &str| system.matches(&format!("- {name}: Use ")).count();
        assert_eq!(offered("merging"), merging, "{role:?}: {system}");
        for name in [
            "writing-tests",
            "pull-request",
            "publishing",
            "walkthrough",
            "outbox",
            "browser-checks",
        ] {
            assert_eq!(offered(name), 1, "{role:?}, {name}: {system}");
        }
    }
}

#[test]
fn an_agent_has_one_skill_of_each_name() {
    let Some((rig, model)) = support::set_up("") else {
        return;
    };
    skills_of_the_person(&rig);
    let read = |path: &str| Step::Call {
        tool: "read".to_owned(),
        arguments: json!({"path": path}),
    };
    let steps = [
        read("skill://writing-tests"),
        read("skill://browser-checks/driving.md"),
        read("skill://outbox/github-review.sh"),
    ];
    let (_run, _, entries) = play(rig, &Script::then_say(steps, "Done."));
    let turns = turns(&model);
    let prompt = words(&turns[0]["messages"][0]);
    let (_, skills) = prompt.split_once("\n# Skills\n").expect("skills");
    let (skills, _) = skills.split_once("\n# ").expect("what follows");
    let offered = |name: &str| -> Vec<&str> {
        let lines = skills.lines().filter_map(|line| line.strip_prefix("- "));
        let named = lines.filter_map(|line| line.split_once(": "));
        let same = named.filter(|(one, _)| one.rsplit('/').next() == Some(name));
        same.map(|(_, about)| about).collect()
    };
    for ours in [
        "writing-tests",
        "browser-checks",
        "merging",
        "walkthrough",
        "outbox",
    ] {
        let found = offered(ours);
        assert!(found.len() == 1 && found[0].starts_with("Use "), "{skills}");
    }
    assert_eq!(offered("pull-request"), ["the-persons-own"], "{skills}");
    // The plugin is there, and its other skill stays.
    assert_eq!(offered("stripes"), ["from-a-plugin"], "{skills}");
    let read = returned(&entries);
    assert!(read[0].0.contains("# Writing tests"), "{read:?}");
    assert!(read[1].0.contains("# Working the browser"), "{read:?}");
    assert!(read[2].0.contains("# Sends a review"), "{read:?}");
}

#[test]
fn the_devils_advocate_only_reads_and_works_with_what_is_set_for_subagents() {
    let own = ["deep:free", "medium"];
    let task = json!({
        "agent": "devils-advocate",
        "task": Script::say("Done.").words(),
        "solutionSpace": "none",
    });
    let task = Step::Call {
        tool: "task".to_owned(),
        arguments: json!({"context": "A test.", "tasks": [task]}),
    };
    let script = Script::then_say([task, Step::Wait(4000)], "Done.");
    let choice = |model: &str, effort: &str| ModelChoice {
        model: Some(format!("standin/{model}")),
        effort: Some(effort.into()),
    };
    // omp 19.9.0 no longer holds a new subagent to its parent's effort. The older ones do not with this setting.
    let uncapped = "task: {capEffortAtParent: false}";
    for (settings, subagents, expected) in [
        ("", choice("small", "low"), ["small", "low"]),
        ("", ModelChoice::default(), own),
        (uncapped, ModelChoice::default(), own),
    ] {
        let Some((mut rig, model)) = support::set_up(settings) else {
            return;
        };
        rig.models = Models {
            own: choice(own[0], own[1]),
            subagents,
        };
        play(rig, &script);
        let requests = model.requests();
        let its: Vec<_> = requests
            .iter()
            .filter(|request| {
                request
                    .to_string()
                    .contains("Argue the strongest reasonable case")
            })
            .collect();
        assert!(!its.is_empty(), "{requests:#?}");
        for request in its {
            assert_eq!(request["model"], expected[0]);
            assert_eq!(request["reasoning_effort"], expected[1]);
            let tools = request["tools"].as_array().expect("tools");
            let tools: BTreeSet<_> = tools
                .iter()
                .filter_map(|tool| tool["function"]["name"].as_str())
                .collect();
            for changes in ["bash", "edit", "write", "eval", "task"] {
                assert!(!tools.contains(changes), "{tools:?}");
            }
            assert!(tools.contains("read"), "{tools:?}");
        }
    }
}

#[test]
fn a_question_says_what_was_done_for_it_also_when_it_is_stopped() {
    let Some((rig, _model)) = support::set_up("") else {
        return;
    };
    hopper_fake_engine::contract::a_question_says_what_was_done_for_it(&rig, shell);
}

#[test]
fn an_operator_works_before_the_server_has_answered_and_gets_its_rules_late() {
    let Some((mut rig, model)) = support::set_up("") else {
        return;
    };
    rig.role = Role::Operator;
    let its = rig.folder.join("sub.txt").display().to_string();
    let subagent = Step::Delegate {
        tool: "write".to_owned(),
        arguments: json!({"path": its, "content": "written"}),
    };
    let has_asked = || !turns(&model).is_empty();
    let (_run, wrote) =
        contract::writes_while_the_server_is_away(rig, has_asked, subagent, "sub.txt");
    assert_eq!(wrote, [true; 3], "inside, outside, by a subagent");
    let last = turns(&model).pop().expect("a turn").to_string();
    assert!(last.contains(RULES), "{last}");
}

/// omp offers these in the shell, and runs them when they are called by name too.
#[test]
fn an_operator_rewrites_and_renames_files_in_its_copy() {
    let Some((mut rig, _model)) = support::set_up("") else {
        return;
    };
    rig.role = Role::Operator;
    let work = rig.folder.join("work");
    for name in ["a.ts", "b.ts"] {
        std::fs::write(work.join(name), "foo(1);\n").expect("a file");
    }
    let call = |tool: &str, arguments| Step::Call {
        tool: tool.to_owned(),
        arguments,
    };
    let rewrite = json!({"ops": [{"pat": "foo($A)", "out": "bar($A)"}], "paths": ["a.ts"]});
    let rename = json!({"action": "rename_file", "file": "b.ts", "new_name": "c.ts"});
    let steps = [
        call("ast_edit", rewrite),
        shell("resolve because"),
        call("lsp", rename),
    ];
    let (_run, _, entries) = play(rig, &Script::then_say(steps, "Done."));
    let results = returned(&entries);
    let holds = |name: &str| std::fs::read_to_string(work.join(name)).ok();
    assert_eq!(holds("a.ts").as_deref(), Some("bar(1);\n"), "{results:#?}");
    assert_eq!(
        (holds("b.ts"), holds("c.ts").as_deref()),
        (None, Some("foo(1);\n")),
        "{results:#?}"
    );
}

/// Hopper would start a foreman again otherwise (decision 141).
#[test]
fn whoever_quits_it_at_its_terminal_has_quit_it_for_hopper_too() {
    for in_a_turn in [false, true] {
        for how in [Quit::Exit, Quit::CtrlC, Quit::CtrlCInHaste, Quit::CtrlD] {
            let Some((rig, _model)) = support::set_up("") else {
                return;
            };
            let code = rig.start().quit(how, in_a_turn);
            let is_quit = code.is_some_and(|code| ProgramEnd::Exited(code).is_quit());
            assert!(is_quit, "{how:?}, in a turn: {in_a_turn}: {code:?}");
        }
    }
}
