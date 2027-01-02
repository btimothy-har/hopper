//! Blueprints on the built server: an operator's calls, checks in a real repository, and the person's answers.

use crate::machine::{Answer, Home, Server, open, send, until};
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::{AgentId, Caller, FloorId, JobId, SessionId, TokenId, WorksiteKey};
use hopper_store::{CopyRecord, NewToken, Store};
use serde_json::{Value, json};
use std::net::TcpStream;
use std::path::Path;
use std::process::Command;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn git(folder: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.net"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("run git");
    assert!(done.status.success(), "{args:?}: {done:?}");
}

/// A checker's part, as a criterion that the fake engine follows when it is asked to check.
fn plays(answer: &str) -> String {
    format!("PLAY {}", json!({"say": answer}))
}

struct Job {
    home: Home,
    server: Server,
    calls: std::cell::Cell<u32>,
}

impl Job {
    /// A foreman and an operator that holds ticket 1, in a repository with something to check.
    fn new() -> Self {
        let home = Home::with_agents();
        let folder = home.path("repo");
        std::fs::create_dir(&folder).expect("a folder");
        git(&folder, &["init", "-q", "-b", "main"]);
        git(&folder, &["commit", "-q", "--allow-empty", "-m", "first"]);
        git(&folder, &["switch", "-q", "-c", "job/one"]);
        std::fs::write(folder.join("sum.txt"), "2 + 2 = 5\n").expect("a file");
        let server = home.serve();
        let key = folder.display().to_string();
        server.post("/api/v1/worksites", &json!({"key": key}));
        let ticket = json!({"worksite": key, "title": "Work", "body": "Do it."});
        server.post("/api/v1/tickets", &ticket);
        let worksite = WorksiteKey::parse(&key).expect("a worksite");
        let store = Store::open(&home.path("state/hopper.db")).expect("open");
        let (floor, job) = (FloorId::mint(1), JobId::mint(1));
        let agents = [AgentId::mint(1), AgentId::mint(2)];
        store
            .record_floor(&floor, &worksite, &agents[0], 1)
            .expect("a floor");
        store
            .record_job(&job, &floor, "swift", &agents[1], 1)
            .expect("a job");
        let copy = CopyRecord {
            path: key.clone(),
            branch: "job/one".into(),
            base: "refs/heads/main".into(),
            subfolder: None,
        };
        store.keep_copy(&job, &copy, None, 1).expect("a copy");
        for (n, agent) in (1..).zip(&agents) {
            let token = NewToken {
                id: TokenId::mint(n),
                secret: ["foreman", "operator"][n as usize - 1],
            };
            let started = store.start_session(&SessionId::mint(n), agent, "fake", &token, 60);
            started.expect("a session");
        }
        let job = Self {
            home,
            server,
            calls: 0.into(),
        };
        job.good(
            "foreman",
            "act_on_ticket",
            json!({"number": 1, "action": "promote"}),
        );
        job.good(
            "operator",
            "act_on_ticket",
            json!({"number": 1, "action": "claim"}),
        );
        job
    }

    fn call(&self, who: &str, tool: &str, arguments: Value) -> (bool, String) {
        self.calls.set(self.calls.get() + 1);
        let call = format!("c{}", self.calls.get());
        let answer = self.send(who, &call, tool, &arguments).json();
        let said = answer["text"].as_str().expect("words").to_owned();
        (answer["failed"] == json!(true), said)
    }

    fn send(&self, who: &str, call: &str, tool: &str, arguments: &Value) -> Answer {
        let key = format!("Authorization: Bearer {who}");
        let body =
            json!({"call": call, "name": tool, "arguments": arguments, "by_subagent": false});
        let host = &self.server.host;
        send(host, "POST", "/agent/v1/tool", &[&key], Some(&body)).expect("an answer")
    }

    fn good(&self, who: &str, tool: &str, arguments: Value) -> String {
        let (failed, said) = self.call(who, tool, arguments);
        assert!(!failed, "{tool}: {said}");
        said
    }

    /// The operator hands in a step, and what it is answered comes later.
    fn ends(&self, call: &str, step: usize) -> JoinHandle<Answer> {
        let host = self.server.host.clone();
        let body = ending(call, step);
        std::thread::spawn(move || {
            let key = "Authorization: Bearer operator";
            send(&host, "POST", "/agent/v1/tool", &[key], Some(&body)).expect("an answer")
        })
    }

    /// The same, on a connection that the test can cut off.
    fn ends_on(&self, call: &str, step: usize) -> TcpStream {
        let key = "Authorization: Bearer operator";
        let body = ending(call, step);
        let host = &self.server.host;
        open(host, "POST", "/agent/v1/tool", &[key], Some(&body)).expect("a connection")
    }

    fn turn_ends(&self, how: &str) {
        let key = "Authorization: Bearer operator";
        let ended = json!({"turn": "1", "posts": [], "how": how, "answer": null});
        let host = &self.server.host;
        let answer = send(host, "POST", "/agent/v1/turn-ended", &[key], Some(&ended));
        assert_eq!(answer.expect("an answer").json(), json!({}));
    }

    /// Every post that says something about the operator's blueprint.
    fn told(&self) -> Vec<String> {
        let all = self.server.get("/api/v1/agents");
        let all = all["agents"].as_array().expect("agents");
        let its = |one: &&Value| one["person"]["kind"] == "operator";
        let line = &all.iter().find(its).expect("the operator")["conversation_id"];
        let posts = self
            .server
            .get(&format!("/api/v1/conversations/{line}/posts"));
        let posts = posts["posts"].as_array().expect("posts").iter();
        posts
            .map(|post| post["text"].as_str().expect("words").to_owned())
            .collect()
    }

    /// Until a checker runs.
    fn check_runs(&self) {
        until("a check", || {
            let blueprint = self.blueprint();
            let steps = blueprint["steps"].as_array()?.iter();
            let mut runs = steps.flat_map(|step| step["checks"].as_array().into_iter().flatten());
            let runs =
                blueprint["stage"] == "checking" && runs.any(|run| run["ended_at"].is_null());
            runs.then_some(())
        });
    }

    /// The same, and the call that had it run must still be open then.
    fn is_checked(&self, call: &JoinHandle<Answer>) {
        self.check_runs();
        assert!(!call.is_finished(), "answered before the check was over");
    }

    /// The same job on a new server, after `end` ended the old one.
    fn restarted(self, end: impl FnOnce(Server)) -> Self {
        end(self.server);
        let server = self.home.serve();
        Self { server, ..self }
    }

    fn file(&self, criterion: &str) {
        self.file_steps(&[criterion]);
    }

    fn file_steps(&self, criteria: &[&str]) {
        let step = |one: &&str| json!({"kind": "build", "goal": "add", "criteria": [one]});
        let steps: Vec<_> = criteria.iter().map(step).collect();
        let blueprint = json!({"goals": ["sums are right"], "tickets": [1], "steps": steps});
        self.good("operator", "file_blueprint", blueprint);
    }

    fn end(&self) {
        let end = json!({"step": 1, "result": "I added"});
        self.good("operator", "end_step", end);
    }

    fn blueprint(&self) -> Value {
        self.server.get("/api/v1/blueprints?over=true")["blueprints"][0].clone()
    }

    fn after_check(&self) -> Value {
        until("the result", || {
            Some(self.blueprint()).filter(|blueprint| blueprint["stage"] != "checking")
        })
    }

    fn act(&self, action: Value) -> Answer {
        let path = format!("/api/v1/blueprints/{}/act", self.blueprint()["id"]);
        self.server.ask("POST", &path, Some(&action))
    }
}

#[test]
fn a_foreman_sees_which_look_runs_and_for_how_long() {
    let job = Job::new();
    job.file("the sum is right");
    // Kept in the store directly, so that the server runs no checker and the check stays under way.
    let store = Store::open(&job.home.path("state/hopper.db")).expect("open");
    let worksite = WorksiteKey::parse(&job.home.path("repo").display().to_string());
    let operator = Caller::Operator {
        agent: AgentId::mint(2),
        job: JobId::mint(1),
        floor: FloorId::mint(1),
        worksite: worksite.expect("a worksite"),
    };
    let checking = store.end_blueprint_step(&operator, (1, "I added"), "tree", 2);
    let id = checking.expect("ends").blueprint.id;
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after 1970")
        .as_millis();
    let started = i64::try_from(started).expect("milliseconds") - 4 * 60_000 - 1_000;
    let begins = store.blueprint_check_begins(id, 1, 60 * 60_000, started);
    assert_eq!(begins, Ok(true));

    let jobs: Value =
        serde_json::from_str(&job.good("foreman", "list_jobs", json!({}))).expect("JSON");
    assert_eq!(jobs[0]["check"], "step 1, look 1, running for 4 minutes");
    let read = job.good("foreman", "read_blueprint", json!({"job": "swift"}));
    let looks = r#""looks":[{"look":1,"step":1,"time":"running for 4 minutes"}]"#;
    assert!(read.contains(looks), "{read}");
}

#[test]
fn a_planted_bug_is_found_and_the_person_decides_when_it_is_not_fixed() {
    let job = Job::new();
    let fault = json!({"wrong": "2 + 2 is not 5", "how_to_see": "cat sum.txt", "reproduced": true});
    let holds = json!([{"number": 1, "result": "holds", "how": "read it"}]);
    let finds = json!({"criteria": holds, "goals": holds, "breaks": [fault], "fixes": []});
    job.file(&plays(&finds.to_string()));
    job.end();
    let blueprint = job.after_check();
    assert_eq!(blueprint["stage"], "working");
    assert_eq!(blueprint["steps"][0]["items"][0]["text"], "2 + 2 is not 5");
    // The operator reads which kind it is.
    let read = job.good("operator", "read_blueprint", json!({}));
    let evidence = r#""evidence":{"seen":"reproduced","how":"cat sum.txt"}"#;
    assert!(read.contains(evidence), "{read}");
    // What the check took is for the person.
    assert_eq!(blueprint["steps"][0]["checks"][0]["used"][0]["output"], 10);
    assert!(!read.contains("\"used\""), "{read}");
    // Only the foreman is told where the record of what the checker did is.
    let of_foreman = job.good("foreman", "read_blueprint", json!({"job": "swift"}));
    let of_foreman: Value = serde_json::from_str(&of_foreman).expect("JSON");
    let record = of_foreman["looks"][0]["record"].as_str().expect("a path");
    let record = std::fs::read_to_string(record).expect("a record");
    assert!(record.contains("cat sum.txt"), "{record}");
    // How long it took is for the operator too.
    let looks = r#""looks":[{"look":1,"step":1,"time":"took under a minute"}]"#;
    assert!(read.contains(looks), "{read}");
    let (failed, said) = job.call("operator", "end_step", json!({"step": 1, "result": "so?"}));
    assert!(!failed && said.contains("found something"), "{said}");
    let finish = json!({"number": 1, "action": "finish", "text": "done"});
    let (failed, said) = job.call("operator", "act_on_ticket", finish.clone());
    assert!(failed && said.contains("your blueprint"), "{said}");

    let decline = json!({"answers": [{"item": "B1", "answer": "declined", "text": "it is 5"}]});
    job.good("operator", "answer_items", decline);
    let said = job.good(
        "operator",
        "end_step",
        json!({"step": 1, "result": "it is 5"}),
    );
    assert!(said.contains("held"), "{said}");
    let held = job.server.get("/api/v1/waiting")["blueprints"][0].clone();
    assert_eq!(held["because"]["kind"], "declined");
    // The foreman is told how many updates wait, and reads them when that suits it.
    let key = "Authorization: Bearer foreman";
    let ask = json!({"holding": []});
    let host = &job.server.host;
    let line = send(host, "POST", "/agent/v1/next", &[key], Some(&ask));
    let line = line.expect("an answer").json();
    let line = line["text"].as_str().expect("words");
    // Nothing here answers for the terminals, so how the job is cannot be told.
    let count = "from Hopper]\n2 updates: 1 ticket claimed, 1 blueprint held. Jobs: 1 cannot be seen. \
                 Finish with the person first";
    assert!(line.contains(count), "{line}");
    let news = job.good("foreman", "read_posts", json!({}));
    assert!(news.contains("blueprint of swift is held"), "{news}");

    let hold = held["hold"].as_u64().expect("a number");
    let old = job.act(json!({"action": "approve", "hold": hold + 1}));
    old.refused(409, "conflict");
    job.act(json!({"action": "refuse", "hold": hold}))
        .refused(400, "invalid");
    let refuse = json!({"action": "refuse", "hold": hold, "text": "It is 4."});
    assert_eq!(job.act(refuse).json()["stage"], "working");
    assert_eq!(job.server.get("/api/v1/waiting")["blueprints"], json!([]));
    let news = job.good("operator", "read_posts", json!({}));
    assert!(news.contains("It is 4."), "{news}");

    // The second look is played from what the operator says about its fix.
    let fix = json!({"item": "B1", "fixed": true, "remark": "4"});
    let fixes = json!({"criteria": holds, "goals": holds, "breaks": [], "fixes": [fix]});
    std::fs::write(job.home.path("repo/sum.txt"), "2 + 2 = 4\n").expect("a file");
    let fixed =
        json!({"answers": [{"item": "B1", "answer": "fixed", "text": plays(&fixes.to_string())}]});
    job.good("operator", "answer_items", fixed);
    job.end();
    let blueprint = job.after_check();
    assert_eq!(
        (&blueprint["stage"], &blueprint["steps"][0]["ended"]["how"]),
        (&json!("finished"), &json!("passed"))
    );
    job.good("operator", "act_on_ticket", finish);
}

#[test]
fn a_checker_that_crashes_or_runs_too_long_never_counts_as_a_pass() {
    for (part, why) in [
        (plays("I crashed"), "schema"),
        (
            format!("PLAY {}", json!({"steps": [{"wait": 61 * 60 * 1000}]})),
            "in time",
        ),
    ] {
        let job = Job::new();
        job.file(&part);
        job.end();
        let blueprint = job.after_check();
        assert_eq!(
            (&blueprint["stage"], &blueprint["steps"][0]["ended"]),
            (&json!("held"), &Value::Null)
        );
        let because = &blueprint["because"];
        assert_eq!(because["kind"], "check_failed");
        assert!(
            because["why"].as_str().expect("words").contains(why),
            "{because}"
        );

        let hold = &blueprint["hold"];
        let approve = json!({"job": "swift", "hold": hold, "answer": "approve"});
        let (failed, said) = job.call("foreman", "answer_hold", approve);
        assert!(failed && said.contains("say why it may pass"), "{said}");
        let again = json!({"job": "swift", "hold": hold, "answer": "continue"});
        job.good("foreman", "answer_hold", again);
        assert_eq!(job.after_check()["stage"], "held");
        let hold = job.blueprint()["hold"].clone();
        let why = "I ran its tests myself";
        let approve = json!({"job": "swift", "hold": hold, "answer": "approve", "text": why});
        job.good("foreman", "answer_hold", approve);
        assert_eq!(
            job.blueprint()["steps"][0]["ended"],
            json!({"how": "approved", "by": "foreman", "text": why})
        );
    }
}

#[test]
fn a_call_that_comes_again_moves_a_blueprint_once_and_nobody_else_reads_it() {
    let job = Job::new();
    let step = json!({"kind": "research", "goal": "look around"});
    let blueprint = json!({"goals": ["g"], "tickets": [1], "steps": [step, step]});
    let twice = |call: &str, tool: &str, arguments: &Value| {
        let [first, second] = [(); 2].map(|()| job.send("operator", call, tool, arguments).json());
        assert_eq!((&first, &first["failed"]), (&second, &json!(false)));
    };
    twice("file", "file_blueprint", &blueprint);
    twice("end", "end_step", &json!({"step": 1, "result": "seen"}));
    let shown = job.blueprint();
    assert_eq!(
        (
            &shown["steps"][0]["ended"]["how"],
            &shown["steps"][1]["ended"]
        ),
        (&json!("unchecked"), &Value::Null)
    );
    let stop = json!({"job": "swift", "reason": "not needed"});
    job.good("foreman", "stop_blueprint", stop);
    assert_eq!(
        job.server.get("/api/v1/blueprints"),
        json!({"blueprints": []})
    );
    let path = format!("/api/v1/blueprints/{}", shown["id"]);
    assert_eq!(job.server.get(&path)["stage"], "stopped");
    job.server
        .plain("GET", &path, &[])
        .refused(401, "unauthorized");
    let key = ["Authorization: Bearer operator"];
    job.server
        .plain("GET", &path, &key)
        .refused(403, "forbidden");
    job.server
        .ask("GET", "/api/v1/blueprints/99", None)
        .refused(404, "not_found");
}

#[test]
fn a_call_that_comes_again_to_a_new_server_hands_in_no_other_step() {
    let holds = json!([{"number": 1, "result": "holds", "how": "read it"}]);
    let passes = |goals: &Value| {
        let report = json!({"criteria": holds, "goals": goals, "breaks": [], "fixes": []});
        plays(&report.to_string())
    };
    let mut job = Job::new();
    job.file_steps(&[&passes(&json!([])), &passes(&holds)]);
    for (step, words) in [
        (1, "Step 1 passed its check. Step 2 is open."),
        (
            2,
            "Step 2 passed its check. The blueprint is finished, so finish its tickets.",
        ),
    ] {
        let end = json!({"step": step, "result": "I added"});
        let call = format!("end-{step}");
        job.send("operator", &call, "end_step", &end);
        let checked = job.after_check();
        // The answer was lost with the server, so the adapter sends the same call to the next one.
        job = job.restarted(Server::kill);
        let again = job.send("operator", &call, "end_step", &end).json();
        assert_eq!(again, json!({"text": words, "failed": false}));
        assert_eq!(job.blueprint(), checked);
    }
}

fn ending(call: &str, step: usize) -> Value {
    let arguments = json!({"step": step, "result": "I added"});
    json!({"call": call, "name": "end_step", "arguments": arguments, "by_subagent": false})
}

/// A checker's part that lasts until there is a file. Then it says that all holds, and what the change breaks.
fn waits(go: &Path, breaks: &[Value]) -> String {
    let holds = json!([{"number": 1, "result": "holds", "how": "read it"}]);
    let report = json!({"criteria": holds, "goals": holds, "breaks": breaks, "fixes": []});
    let steps = [json!({"until": go})];
    format!(
        "PLAY {}",
        json!({"steps": steps, "say": report.to_string()})
    )
}

#[test]
fn a_step_answers_with_what_came_of_its_check() {
    let job = Job::new();
    let go = |name: &str| job.home.path(name);
    let fault = json!({"wrong": "2 + 2 is not 5", "how_to_see": "cat sum.txt", "reproduced": true});
    job.file_steps(&[
        &waits(&go("one"), &[]),
        &waits(&go("two"), &[fault]),
        "nobody can check this",
        &waits(&go("last"), &[]),
    ]);
    let says = |step: usize, file: &str| {
        let call = job.ends(&format!("end-{file}"), step);
        if step != 3 {
            job.is_checked(&call);
            std::fs::write(go(file), "").expect("a file");
        }
        let answer = call.join().expect("joins").json();
        assert_eq!(answer["failed"], json!(false), "{answer}");
        answer["text"].as_str().expect("words").to_owned()
    };
    assert_eq!(says(1, "one"), "Step 1 passed its check. Step 2 is open.");
    assert_eq!(
        says(2, "two"),
        "The check of step 2 found something. See read_blueprint, answer every open item with answer_items, and end \
         the step again."
    );
    let holds = json!([{"number": 1, "result": "holds", "how": "read it"}]);
    let fix = json!([{"item": "B1", "fixed": true, "remark": "yes"}]);
    let fixed = json!({"criteria": holds, "goals": holds, "breaks": [], "fixes": fix});
    let answer = json!({"item": "B1", "answer": "fixed", "text": plays(&fixed.to_string())});
    job.good("operator", "answer_items", json!({"answers": [answer]}));
    let again = json!({"step": 2, "result": "I fixed it"});
    let said = job.good("operator", "end_step", again);
    assert_eq!(said, "Step 2 passed its check. Step 3 is open.");

    let held = "Step 3 did not pass: the blueprint is held until your Foreman answers. It was told, so do not ask it \
                as well. End your turn: the answer starts the next one.";
    assert_eq!(says(3, "held"), held);
    let hold = job.blueprint()["hold"].clone();
    let approve = json!({"job": "swift", "hold": hold, "answer": "approve", "text": "I looked"});
    job.good("foreman", "answer_hold", approve);
    assert_eq!(says(3, "approved"), "Step 3 was approved. Step 4 is open.");
    assert_eq!(
        says(4, "last"),
        "Step 4 passed its check. The blueprint is finished, so finish its tickets."
    );
}

#[test]
fn a_step_answers_with_what_came_of_its_check_when_the_blueprint_was_stopped() {
    let job = Job::new();
    job.file(&waits(&job.home.path("never"), &[]));
    let call = job.ends("end", 1);
    job.is_checked(&call);
    let stop = json!({"job": "swift", "reason": "not needed"});
    job.good("foreman", "stop_blueprint", stop);
    let answer = call.join().expect("joins").json();
    let words = "Your blueprint was stopped: not needed";
    assert_eq!(answer, json!({"text": words, "failed": false}));
}

#[test]
fn a_result_is_told_once() {
    let job = Job::new();
    let go = |step: usize| job.home.path(&format!("go-{step}"));
    let steps = [1, 2, 3, 4, 5].map(|step| waits(&go(step), &[]));
    job.file_steps(&steps.each_ref().map(String::as_str));
    let is_over = |step: usize| std::fs::write(go(step), "").expect("a file");
    let post = |step: usize| {
        let next = step + 1;
        format!("Step {step} passed its check. Step {next} is open: see read_blueprint.")
    };
    let is_told = |posts: &[String]| {
        let told = until("a post", || {
            Some(job.told()).filter(|told| told.len() >= posts.len())
        });
        assert_eq!(told, posts);
    };

    // A call that waits is answered, and that is all.
    let call = job.ends("waits", 1);
    job.is_checked(&call);
    is_over(1);
    call.join().expect("joins").json();

    // One that is cut off comes again a moment later, and the check was over in between.
    let call = job.ends_on("again", 2);
    job.check_runs();
    drop(call);
    is_over(2);
    std::thread::sleep(Duration::from_secs(1));
    let answer = job.ends("again", 2).join().expect("joins").json();
    assert_eq!(answer["text"], "Step 2 passed its check. Step 3 is open.");

    // One is still open when the agent's turn ends. Nobody reads what it is answered, so there is a post at once.
    let call = job.ends("ended", 3);
    job.is_checked(&call);
    job.turn_ends("stopped");
    is_over(3);
    let since = Instant::now();
    is_told(&[post(3)]);
    assert!(since.elapsed() < Duration::from_secs(4));
    call.join().expect("joins");

    // One that is cut off and never comes again.
    let call = job.ends_on("gone", 4);
    job.check_runs();
    drop(call);
    is_over(4);
    is_told(&[post(3), post(4)]);

    // A stop is told in the same way.
    let call = job.ends("stopped", 5);
    job.is_checked(&call);
    let stop = json!({"job": "swift", "reason": "not needed"});
    job.good("foreman", "stop_blueprint", stop);
    call.join().expect("joins").json();
    // Longer than any of these could still be posted after all.
    std::thread::sleep(Duration::from_secs(6));
    is_told(&[post(3), post(4)]);
}

#[test]
fn a_result_is_posted_after_all_when_the_turn_was_stopped_as_it_was_answered() {
    let job = Job::new();
    let go = |step: usize| job.home.path(&format!("go-{step}"));
    let steps = [1, 2, 3, 4].map(|step| waits(&go(step), &[]));
    job.file_steps(&steps.each_ref().map(String::as_str));
    let answered = |step: usize| {
        let call = job.ends(&format!("end-{step}"), step);
        job.is_checked(&call);
        std::fs::write(go(step), "").expect("a file");
        call.join().expect("joins").json();
    };
    // The agent goes on after the first and is stopped then. With the second one its turn is over as it should be.
    answered(1);
    job.good("operator", "read_blueprint", json!({}));
    job.turn_ends("stopped");
    answered(2);
    job.turn_ends("finished");
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(job.told(), [""; 0]);

    // Somebody stops it at the moment of the answer, so nobody can say whether the agent has it.
    answered(3);
    job.turn_ends("stopped");
    let told = until("a post", || {
        Some(job.told()).filter(|told| !told.is_empty())
    });
    let words = "Step 3 passed its check. Step 4 is open: see read_blueprint.";
    assert_eq!(told, [words]);

    // Its session ends at that moment, and no turn does.
    answered(4);
    let store = Store::open(&job.home.path("state/hopper.db")).expect("open");
    store
        .agent_ended(
            &AgentId::mint(2),
            "it was closed",
            (ProgramEnd::Exited(0), 9),
            9,
        )
        .expect("ends");
    let told = until("a second post", || {
        Some(job.told()).filter(|told| told.len() > 1)
    });
    assert!(told[1].starts_with("Step 4 passed its check."), "{told:?}");
}

#[test]
fn a_result_is_posted_after_all_by_the_next_server() {
    let mut job = Job::new();
    let go = |job: &Job, step: usize| job.home.path(&format!("go-{step}"));
    let steps = [1, 2, 3].map(|step| waits(&go(&job, step), &[]));
    job.file_steps(&steps.each_ref().map(String::as_str));
    let ends: [fn(Server); 2] = [|server| assert!(server.stop()), Server::kill];
    let mut posts = 0;
    for (step, end) in (1..).zip(ends) {
        let call = job.ends(&format!("end-{step}"), step);
        job.is_checked(&call);
        std::fs::write(go(&job, step), "").expect("a file");
        call.join().expect("joins").json();
        // The agent may not have it, and the server ends before it could look.
        job.turn_ends("stopped");
        job = job.restarted(end);
        posts += 1;
        let told = until("a post", || {
            Some(job.told()).filter(|told| told.len() >= posts)
        });
        let words = format!("Step {step} passed its check.");
        assert!(told[posts - 1].starts_with(&words), "{told:?}");
        // And only once, whichever server looks.
        job = job.restarted(end);
        std::thread::sleep(Duration::from_secs(8));
        assert_eq!(job.told().len(), posts);
    }
}

#[test]
fn a_server_stops_at_once_while_a_step_is_checked() {
    let mut job = Job::new();
    let go = job.home.path("go");
    // The check lasts for as long as this file is not there, which is until the next server runs.
    job.file(&waits(&go, &[]));
    let call = job.ends("end", 1);
    job.is_checked(&call);
    let began = Instant::now();
    job = job.restarted(|server| {
        assert!(server.stop());
        let took = began.elapsed();
        assert!(took < Duration::from_secs(5), "{took:?}");
    });
    call.join().expect("joins").refused(503, "unavailable");

    let again = job.ends("end", 1);
    job.is_checked(&again);
    std::fs::write(go, "").expect("a file");
    let words = "Step 1 passed its check. The blueprint is finished, so finish its tickets.";
    let answer = again.join().expect("joins").json();
    assert_eq!(answer, json!({"text": words, "failed": false}));
}

#[test]
fn an_agent_whose_conversation_was_shortened_hears_where_it_stands() {
    let job = Job::new();
    let ask = |who: &str, path: &str, body: Value| {
        let key = format!("Authorization: Bearer {who}");
        let answer = send(&job.server.host, "POST", path, &[&key], Some(&body));
        answer.expect("an answer").json()
    };
    let told = |who: &str| {
        let answer = ask(who, "/agent/v1/compacted", json!({}));
        answer["text"].as_str().expect("words").to_owned()
    };
    let says = |said: &str, lines: &[&str]| {
        for line in lines {
            assert!(said.contains(line), "no {line:?} in {said}");
        }
    };
    let note = |text: &str, holds: bool| {
        let note = json!({"text": text, "standing_rule": holds});
        job.good("foreman", "write_note", note);
    };
    note("Merge on Fridays only.", true);
    note("The person wants sums in base ten.", false);
    job.good("foreman", "read_posts", json!({}));
    job.file(&plays("I crashed"));
    job.end();
    job.after_check();
    let question = json!({"ticket": 1, "text": "Which sum?", "mentions": ["foreman"]});
    job.good("operator", "post", question);
    let later =
        json!({"title": "Later", "body": "Not now.", "waits_for": [1], "labels": ["after-may"]});
    job.good("foreman", "file_ticket", later);

    let held = "step 1 of 1 (add): held, because the check gave no result";
    let said = told("foreman");
    says(
        &said,
        &[
            "Standing rules (search_notes):\n- [1] Merge on Fridays only.\n\n",
            &format!("Held blueprints (read_blueprint):\n- swift, {held}"),
            "holds #1; its blueprint is held",
            "(list_tickets):\n- #1 claimed, held by swift: Work\n- #2 new, waits for #1, after-may: Later\n",
            "Not read yet (read_posts):\n- 2 updates: 1 blueprint held, 1 new message",
            "Newest notes (search_notes):\n- [2] The person wants sums in base ten.\n",
        ],
    );
    let said = told("operator");
    says(
        &said,
        &[
            "Your tickets (read_ticket):\n- ticket #1 Work: you hold it",
            &format!("Your blueprint (read_blueprint):\n- {held}"),
            "- its goals: sums are right\n",
        ],
    );
    assert!(!said.contains("Fridays") && !said.contains("base ten"));

    // A session that goes on from another one hears the same, and the first one of all hears nothing.
    let opens = |who: &str| {
        let opened = json!({"conversation": "x"});
        ask(who, "/agent/v1/session", opened)["state"].clone()
    };
    for who in ["foreman", "operator"] {
        assert_eq!(opens(who), Value::Null);
        assert_eq!(opens(who), json!(told(who)));
    }
}

#[test]
fn an_operator_is_reminded_of_its_blueprint_when_it_claims_and_not_once_it_has_one() {
    let job = Job::new();
    let claim = |branch: &str| {
        let again = json!({"number": 1, "action": "claim", "branch": branch});
        job.good("operator", "act_on_ticket", again)
    };
    assert!(claim("one").contains("file_blueprint"));
    job.file("it adds up");
    let said = claim("two");
    assert!(!said.contains("file_blueprint"), "{said}");
}

#[test]
fn an_operator_does_not_finish_without_the_blueprint_that_its_foreman_asked_for() {
    let job = Job::new();
    let filed = json!({"title": "More", "body": "Do more."});
    job.good("foreman", "file_ticket", filed);
    job.good(
        "foreman",
        "act_on_ticket",
        json!({"number": 2, "action": "promote"}),
    );
    let work =
        |note: &str| json!({"number": 2, "job": "swift", "note": note, "blueprint": "needed"});
    let (failed, said) = job.call("foreman", "assign_ticket", work(" "));
    assert!(failed && said.contains("where to start"), "{said}");
    job.good("foreman", "assign_ticket", work("Start in sum.txt."));
    let told = job.good("operator", "read_posts", json!({}));
    for part in [
        "Please take ticket #2, \"More\".",
        "on branch job/one.",
        "## Where to start\nStart in sum.txt.",
        "File a blueprint before you change any code.",
        "Commit your work and finish the ticket with the commit. I'll look",
    ] {
        assert!(told.contains(part), "{part} is not in: {told}");
    }
    let act = |action: &str| json!({"number": 2, "action": action, "text": "Here."});
    let said = job.good("operator", "act_on_ticket", act("claim"));
    assert!(said.contains("you cannot finish the ticket"), "{said}");
    let (failed, said) = job.call("operator", "act_on_ticket", act("finish"));
    assert!(failed && said.contains("file_blueprint"), "{said}");

    let without =
        json!({"number": 2, "job": "swift", "note": "Never mind.", "blueprint": "not_needed"});
    let said = job.good("foreman", "assign_ticket", without);
    assert!(said.contains("your note alone"), "{said}");
    job.good("operator", "act_on_ticket", act("finish"));
}

#[test]
fn an_operators_question_goes_to_its_foreman_in_the_ticket() {
    let job = Job::new();
    job.good("foreman", "read_posts", json!({}));
    let question = json!({"ticket": 1, "text": "Which sum?", "mentions": ["foreman"]});
    job.good("operator", "post", question);
    let news = job.good("foreman", "read_posts", json!({}));
    assert!(news.contains("in ticket #1]\nWhich sum?"), "{news}");
    let answer = json!({"ticket": 1, "text": "The first."});
    job.good("foreman", "post", answer);
    let news = job.good("operator", "read_posts", json!({}));
    assert!(news.contains("from the Foreman") && news.contains("The first."));
}

#[test]
fn a_foreman_starts_with_the_standing_rules_and_is_told_to_look_at_finished_work() {
    let job = Job::new();
    let note = |text: &str, holds: bool| {
        let note = json!({"text": text, "standing_rule": holds});
        job.good("foreman", "write_note", note);
    };
    let rules = |who: &str| {
        let key = format!("Authorization: Bearer {who}");
        let opened = json!({"conversation": "x"});
        let host = &job.server.host;
        let brief = send(host, "POST", "/agent/v1/session", &[&key], Some(&opened));
        let brief = brief.expect("an answer").json();
        brief["rules"].clone()
    };
    assert_eq!(rules("foreman"), Value::Null);
    note("Merge on Fridays only.", true);
    note("Swift is fast.", false);
    let said = rules("foreman");
    let said = said.as_str().expect("rules");
    assert!(
        said.starts_with("The standing rules of this worksite"),
        "{said}"
    );
    assert!(said.ends_with("] Merge on Fridays only.\n") && !said.contains("Swift is fast"));
    assert_eq!(rules("operator"), Value::Null);

    let finish = json!({"number": 1, "action": "finish", "text": "All done."});
    job.good("operator", "act_on_ticket", finish);
    let news = job.good("foreman", "read_posts", json!({}));
    assert!(
        news.contains("All done.\n(Look at the change itself"),
        "{news}"
    );
}

#[test]
fn what_a_foreman_read_in_the_ticket_is_news_no_longer() {
    let job = Job::new();
    let finish = json!({"number": 1, "action": "finish", "text": "All done."});
    job.good("operator", "act_on_ticket", finish);
    let there = job.good("foreman", "read_posts", json!({"ticket": 1}));
    assert!(
        there.contains("All done.") && there.ends_with("same Job again and say what.)"),
        "{there}"
    );
    let news = job.good("foreman", "read_posts", json!({}));
    assert_eq!(news, "There are no new posts for you.");
    let again = job.good("foreman", "read_posts", json!({"ticket": 1}));
    assert!(
        again.contains("All done.") && !again.contains("(Look at"),
        "{again}"
    );
}

#[test]
fn a_foreman_is_told_to_answer_the_person_where_they_wrote() {
    let job = Job::new();
    let hint = "\n(Answer it there with post, and not in this chat.)";
    let ask_in = |conversation: &Value, text: &str| {
        let path = format!("/api/v1/conversations/{conversation}/posts");
        job.server.post(&path, &json!({"text": text}));
    };
    let general = job.server.get("/api/v1/conversations")["conversations"][0]["id"].clone();
    let ask = |text: &str| ask_in(&general, text);
    ask("How far are we?");
    let news = job.good("foreman", "read_posts", json!({}));
    let expected = format!("[from the person, in #general]\nHow far are we?{hint}\n\n[");
    assert!(news.starts_with(&expected), "{news}");
    ask("And now?");
    let there = json!({"channel": "general"});
    let first = job.good("foreman", "read_posts", there.clone());
    assert!(first.ends_with(hint), "{first}");
    let again = job.good("foreman", "read_posts", there);
    assert!(!again.contains(hint), "{again}");

    // In the ticket that its operator holds, that one has the question too.
    let hint = "\n(The Operator that holds the ticket has it too, and answers it without you.)";
    let ticket = job.good("foreman", "read_ticket", json!({"number": 1}));
    let ticket: Value = serde_json::from_str(&ticket).expect("a ticket");
    ask_in(&ticket["conversation_id"], "Does it print?");
    let news = job.good("foreman", "read_posts", json!({}));
    let expected = format!("[from the person, in ticket #1]\nDoes it print?{hint}");
    assert!(news.starts_with(&expected), "{news}");
    ask_in(&ticket["conversation_id"], "And twice?");
    let there = job.good("foreman", "read_posts", json!({"ticket": 1}));
    assert!(there.ends_with(hint), "{there}");

    // Once the ticket is finished nobody holds it, and its operator may be gone.
    let finish = json!({"number": 1, "action": "finish", "text": "Done."});
    job.good("operator", "act_on_ticket", finish);
    ask_in(&ticket["conversation_id"], "Is it fast?");
    let news = job.good("foreman", "read_posts", json!({}));
    assert!(
        news.contains("Is it fast?") && !news.contains("The Operator that holds"),
        "{news}"
    );
    ask_in(&ticket["conversation_id"], "And small?");
    let there = job.good("foreman", "read_posts", json!({"ticket": 1}));
    assert!(there.ends_with("not in this chat.)"), "{there}");
}

#[test]
fn a_foreman_answers_itself_when_the_tickets_operator_does_not_run() {
    let job = Job::new();
    let ticket = job.good("foreman", "read_ticket", json!({"number": 1}));
    let ticket: Value = serde_json::from_str(&ticket).expect("a ticket");
    Store::open(&job.home.path("state/hopper.db"))
        .expect("open")
        .agent_ended(
            &AgentId::mint(2),
            "It was killed",
            (ProgramEnd::Exited(0), 5),
            5,
        )
        .expect("end");
    let path = format!("/api/v1/conversations/{}/posts", ticket["conversation_id"]);
    job.server.post(&path, &json!({"text": "Does it print?"}));
    let news = job.good("foreman", "read_posts", json!({}));
    assert!(
        news.contains("Does it print?") && !news.contains("The Operator that holds"),
        "{news}"
    );
}
