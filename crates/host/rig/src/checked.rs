use crate::by_hand::opens;
use crate::{AfterStop, Agent, Rig, Server, until_or};
use hopper_fake_engine::{Script, Step};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

const READY: &[&str] = &["idle", "done"];

fn ours(tool: &str, arguments: Value) -> Step {
    Step::Call {
        tool: tool.to_owned(),
        arguments,
    }
}

pub(crate) fn hand_in(step: usize) -> Step {
    ours("end_step", json!({"step": step, "result": "Did it"}))
}

/// A blueprint whose checks end when the test says so.
pub(crate) struct Work<'a> {
    rig: &'a Rig,
    job: String,
}

impl<'a> Work<'a> {
    /// A ticket that waits, and what an operator does first: it claims that and files a blueprint of so many steps.
    pub(crate) fn new(
        rig: &'a Rig,
        server: &Server,
        job: String,
        last: usize,
    ) -> (Self, Vec<Step>) {
        let worksite = rig.repository.display().to_string();
        let wanted = json!({"worksite": worksite, "title": "T", "body": "Do it.", "key": "1"});
        let number = &server.post("/api/v1/tickets", &wanted)["number"];
        let site = worksite.replace('/', "%2F");
        let act = format!("/api/v1/tickets/{number}/act?worksite={site}");
        server.post(&act, &json!({"action": "promote"}));

        let work = Work { rig, job };
        let holds = json!([{"number": 1, "result": "holds", "how": "seen"}]);
        let steps = (1..=last).map(|step| {
            let mut report = json!({"criteria": holds, "breaks": [], "fixes": []});
            let mut kind = "design";
            if step == last {
                // Only the last one is asked about the goals.
                report["goals"] = holds.clone();
                kind = "build";
            }
            let until = [Step::Until(work.go(step))];
            let checker = Script::then_say(until, &report.to_string()).words();
            json!({"kind": kind, "goal": "Do it", "criteria": [checker]})
        });
        let steps: Vec<_> = steps.collect();
        let blueprint = json!({"goals": ["It works"], "tickets": [number], "steps": steps});
        let claim = json!({"number": number, "action": "claim"});
        let begins = vec![
            ours("act_on_ticket", claim),
            ours("file_blueprint", blueprint),
        ];
        (work, begins)
    }

    fn go(&self, step: usize) -> PathBuf {
        self.rig.folder.join(format!("go-{step}"))
    }

    fn blueprint(&self, server: &Server) -> Value {
        server.get("/api/v1/blueprints?over=true")["blueprints"][0].clone()
    }

    /// Until a checker is at this step, which was handed in once and for which a call waits.
    pub(crate) fn is_checked(&self, server: &Server, step: usize) {
        let job = server.agent(&self.job);
        let look = || {
            let blueprint = self.blueprint(server);
            let runs = blueprint["steps"][step - 1]["checks"].as_array()?.clone();
            (blueprint["stage"] == "checking" && runs.last()?["ended_at"].is_null()).then_some(())
        };
        until_or(&format!("a check of step {step}"), look, || job.explain());
    }

    pub(crate) fn lets_go(&self, step: usize) {
        std::fs::write(self.go(step), "").expect("a file");
    }

    /// Lets the check end, and waits until its step did.
    pub(crate) fn passes(&self, server: &Server, step: usize) {
        self.lets_go(step);
        let ended = || {
            let blueprint = self.blueprint(server);
            (blueprint["steps"][step - 1]["ended"]["how"] == "passed").then_some(())
        };
        until_or("the end of the check", ended, || {
            let blueprint = self.blueprint(server);
            format!("{} {}", blueprint["stage"], blueprint["because"])
        });
    }

    /// How often the operator heard that a step passed: by the answer of a call, and by a post.
    pub(crate) fn told(&self, job: &Agent<'_>, step: usize) -> (usize, usize) {
        let words = format!("Step {step} passed its check.");
        let has = |entry: &&Value| {
            let text = entry["text"].as_str();
            text.is_some_and(|text| text.contains(&words))
        };
        let entries = job.transcript();
        let returned = entries.iter().filter(|entry| entry["kind"] == "returned");
        (
            returned.filter(has).count(),
            job.line().iter().filter(has).count(),
        )
    }

    /// The post that says so.
    pub(crate) fn posted(&self, job: &Agent<'_>, step: usize) -> i64 {
        let words = format!("Step {step} passed its check.");
        let posted = job.line().iter().find_map(|post| {
            let is_it = post["text"]
                .as_str()
                .is_some_and(|text| text.contains(&words));
            is_it.then(|| post["id"].as_i64().expect("an id"))
        });
        posted.expect("the result")
    }

    pub(crate) fn hears(&self, job: &Agent<'_>, step: usize, wanted: (usize, usize)) {
        let look = || (self.told(job, step) == wanted).then_some(());
        until_or(&format!("{wanted:?} for step {step}"), look, || {
            format!("{:?}\n{}", self.told(job, step), job.explain())
        });
    }
}

/// Cuts its turn off at its terminal, where the program goes on.
fn escapes(server: &Server, job: &Agent<'_>) {
    let answer = server.ask("POST", &job.path("/keys"), Some(&json!({"key": "escape"})));
    assert_eq!(answer.status, 204, "{}", answer.body);
}

/// What a Foreman reads of its only Job in `list_jobs`.
fn listed(floor: &Agent<'_>, words: &str) -> Value {
    floor.tell(&Script::then_say([ours("list_jobs", json!({}))], words));
    floor.said_once(words);
    let entries = floor.transcript();
    let newest = entries.iter().rfind(|entry| entry["kind"] == "returned");
    let text = newest.and_then(|entry| entry["text"].as_str());
    let jobs: Value = serde_json::from_str(text.expect("a list")).expect("JSON");
    let job = jobs.as_array().unwrap_or_else(|| {
        let all = jobs.as_object().expect("a list or an object").values();
        all.filter_map(Value::as_array).next().expect("the Jobs")
    });
    job[0].clone()
}

const LAST: usize = 10;

const BY_CALL: (usize, usize) = (1, 0);
pub(crate) const BY_POST: (usize, usize) = (0, 1);

/// An operator hands in steps, and each call is cut off in another way while the step is checked. It hears of each
/// check once.
pub fn a_step_is_checked(rig: &Rig, after_stop: AfterStop) {
    let mut server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(READY);
    let floor_id = floor.id.clone();
    let id = server.open_job(&rig.repository, "avocet").id;
    server.agent(&id).reaches(READY);
    let (work, mut begins) = Work::new(rig, &server, id, LAST);
    begins.push(hand_in(1));

    // Somebody types and somebody posts. Both are read after the answer.
    let job = server.agent(&work.job);
    job.tell(&Script::then_say(begins, "began"));
    work.is_checked(&server, 1);
    let mut terminal = opens(rig, "avocet");
    terminal.press(&format!("{}\r", Script::say("what was typed").words()));
    std::thread::sleep(Duration::from_secs(1));
    let posted = job.tell(&Script::say("what was posted"));
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(work.told(&job, 1), (0, 0), "{}", job.explain());
    // It works for as long as its call waits, for whoever asks and in a Foreman's count.
    let now = job.now();
    assert_eq!(
        (&now["state"], &now["checking"]),
        (&json!("working"), &json!(1))
    );
    let seen = listed(&floor, "listed while it waits");
    assert_eq!(seen["operator"]["state"], "working", "{seen}");
    assert!(
        seen["check"]
            .as_str()
            .is_some_and(|check| check.starts_with("step 1,")),
        "{seen}"
    );
    let counted = |entry: &Value| {
        entry["text"]
            .as_str()
            .is_some_and(|text| text.contains("Jobs: 1 working"))
    };
    let count = || floor.transcript().iter().any(counted).then_some(());
    until_or("the count of its Jobs", count, || floor.explain());
    work.passes(&server, 1);
    work.hears(&job, 1, BY_CALL);
    job.progress(posted, "taken");
    until_or(
        "what was typed",
        || (job.times_told("what was typed") == 1).then_some(()),
        || job.explain(),
    );
    job.reaches(READY);
    drop(terminal);

    // Somebody presses Escape at its terminal. The check goes on.
    job.tell(&Script::then_say([hand_in(2)], "cut off by Escape"));
    work.is_checked(&server, 2);
    escapes(&server, &job);
    let rests = job.reaches(READY);
    assert_eq!(rests["checking"], 2);
    let seen = listed(&floor, "listed after Escape");
    assert_eq!(seen["operator"]["state"], "idle", "{seen}");
    assert!(
        seen["check"]
            .as_str()
            .is_some_and(|check| check.starts_with("step 2,")),
        "{seen}"
    );
    work.is_checked(&server, 2);
    work.passes(&server, 2);
    work.hears(&job, 2, BY_POST);
    let takes_posts_again = |job: &Agent<'_>, words: &str| {
        if after_stop == AfterStop::WaitsForTyping {
            rig.types_to("job-avocet", &Script::say(words).words());
            job.said_once(words);
        }
        job.reaches(READY);
    };
    takes_posts_again(&job, "typed after Escape");

    // Its program is started again.
    job.answers("before the restart");
    job.tell(&Script::then_say([hand_in(3)], "cut off"));
    work.is_checked(&server, 3);
    job.act("/restart");
    // A call that was cut off may be gone from its conversation, and a stand-in for a model would do its newest script
    // again then.
    job.answers("after the restart");
    work.is_checked(&server, 3);
    work.passes(&server, 3);
    work.hears(&job, 3, BY_POST);
    job.reaches(READY);

    // The server stops, as for an upgrade, and later it is killed. The same call goes on at the next one.
    let ends: [fn(Server); 2] = [Server::stop, Server::kill];
    for (step, end) in (4..).zip(ends) {
        let words = format!("handed in {step}");
        let job = server.agent(&work.job);
        job.tell(&Script::then_say([hand_in(step)], &words));
        work.is_checked(&server, step);
        end(server);
        server = rig.serve();
        work.is_checked(&server, step);
        work.passes(&server, step);
        let job = server.agent(&work.job);
        work.hears(&job, step, BY_CALL);
        job.said_once(&words);
    }

    // It has read the answer and is at work with the engine's own tools when its turn is cut off.
    for (step, act) in [(6, "escape"), (7, "/restart"), (8, "/stop"), (9, "kill")] {
        let job = server.agent(&work.job);
        let file = job.folder().join(format!("own-{step}.txt"));
        let at_work = [hand_in(step), Step::Write(file.clone()), Step::Wait(60_000)];
        job.tell(&Script::then_say(at_work, "not said"));
        work.is_checked(&server, step);
        work.passes(&server, step);
        until_or("a file", || file.exists().then_some(()), || job.explain());
        match act {
            "escape" => {
                escapes(&server, &job);
                job.reaches(READY);
                takes_posts_again(&job, "typed after another Escape");
            }
            // The server dies before it knows that the answer was read, and the next one looks.
            "kill" => {
                server.kill();
                server = rig.serve();
                // Longer than that takes.
                std::thread::sleep(Duration::from_secs(9));
                let job = server.agent(&work.job);
                assert_eq!(work.told(&job, step), BY_CALL);
                job.act("/restart");
                job.reaches(READY);
            }
            "/stop" => {
                assert_eq!(job.act(act)["state"], "stopped");
                // Longer than a result could still come a second time.
                std::thread::sleep(Duration::from_secs(9));
                assert_eq!(work.told(&job, step), BY_CALL);
                job.act("/restart");
                job.reaches(READY);
            }
            _ => {
                job.act(act);
                job.reaches(READY);
            }
        }
    }

    // The person stops it while it waits. The check goes on, and its result starts nothing.
    let job = server.agent(&work.job);
    job.answers("before the person's stop");
    job.tell(&Script::then_say([hand_in(LAST)], "not said either"));
    work.is_checked(&server, LAST);
    assert_eq!(job.act("/stop")["state"], "stopped");
    let seen = listed(&server.agent(&floor_id), "listed after the person's stop");
    assert_eq!(seen["operator"]["state"], "stopped by the person", "{seen}");
    work.passes(&server, LAST);
    work.hears(&job, LAST, BY_POST);
    let posted = work.posted(&job, LAST);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(job.now()["state"], "stopped");
    job.progress(posted, "posted");
    job.act("/restart");
    job.progress(posted, "taken");
    job.reaches(READY);

    // Longer than a result could still come a second time.
    std::thread::sleep(Duration::from_secs(9));
    let job = server.agent(&work.job);
    // The stand-in may hand the last one in again after the restart, as after the one before, and is told how it ended.
    assert_eq!(work.told(&job, LAST).1, 1);
    for (step, wanted) in (1..LAST).zip([
        BY_CALL, BY_POST, BY_POST, BY_CALL, BY_CALL, BY_CALL, BY_CALL, BY_CALL, BY_CALL,
    ]) {
        assert_eq!(work.told(&job, step), wanted, "step {step}");
    }
    let blueprint = work.blueprint(&server);
    assert_eq!(blueprint["stage"], "finished");
    // A server that starts again runs the same check again, so a step has one number however often it ran.
    for (at, step) in blueprint["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .enumerate()
    {
        let runs = step["checks"].as_array().expect("checks").iter();
        let numbers: Vec<_> = runs.map(|run| run["number"].clone()).collect();
        assert!(numbers.iter().all(|one| *one == json!(at + 1)), "{step}");
    }
}
