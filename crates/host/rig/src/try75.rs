//! TRY75: what happens around an `end_step` that stays open until its check is over. Which try is in `TRY75_CASE`, and
//! the transcripts go to `TRY75_OUT`. An experiment, not to be merged.

use crate::server::{Agent, Server};
use crate::{AfterStop, Rig, kill, programs_in};
use hopper_fake_engine::{Script, Step};
use serde_json::{Value, json};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn say(words: &str) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after 1970");
    eprintln!("TRY75 {} test: {words}", now.as_millis());
}

fn ours(tool: &str, arguments: Value) -> Step {
    Step::Call {
        tool: tool.to_owned(),
        arguments,
    }
}

/// What the checker does: it is busy for so long, and then says this.
fn checker(seconds: u64, says: &Value) -> String {
    let mut steps = vec![Step::Wait(50_000); usize::try_from(seconds / 50).expect("few")];
    if !seconds.is_multiple_of(50) {
        steps.push(Step::Wait(seconds % 50 * 1000));
    }
    Script::then_say(steps, &says.to_string()).words()
}

fn one(result: &str) -> Value {
    json!([{"number": 1, "result": result, "how": "seen"}])
}

fn eventually<T>(limit: u64, what: &str, mut look: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_secs(limit);
    while Instant::now() < end {
        if let Some(found) = look() {
            return Some(found);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    say(&format!("NEVER in {limit} s: {what}"));
    None
}

struct Try<'a> {
    rig: &'a Rig,
    number: i64,
}

impl Try<'_> {
    fn blueprint(&self, server: &Server) -> Value {
        server.get("/api/v1/blueprints?over=true")["blueprints"][0].clone()
    }

    fn checking(&self, server: &Server) {
        eventually(60, "a check", || {
            (self.blueprint(server)["stage"] == "checking").then_some(())
        });
        std::thread::sleep(Duration::from_secs(2));
    }

    fn checked(&self, server: &Server, limit: u64) {
        eventually(limit, "the end of the check", || {
            (self.blueprint(server)["stage"] != "checking").then_some(())
        });
        let blueprint = self.blueprint(server);
        let ended = blueprint["steps"].as_array().into_iter().flatten();
        let ended: Vec<_> = ended.map(|step| step["ended"]["how"].clone()).collect();
        say(&format!(
            "the check is over: stage {}, steps ended {ended:?}",
            blueprint["stage"]
        ));
    }

    fn shown(&self, server: &Server, job: &Agent<'_>) {
        let out = self
            .rig
            .command(&self.rig.program)
            .args(["jobs"])
            .output()
            .expect("hopper jobs");
        say(&format!(
            "hopper jobs says:\n{}",
            String::from_utf8_lossy(&out.stdout)
        ));
        say(&format!("the API says {}", job.now()["state"]));
        let waiting = server.get("/api/v1/waiting");
        say(&format!(
            "waits for the person: {} agents",
            waiting["agents"].as_array().map_or(0, Vec::len)
        ));
        say(&format!("its terminal shows:\n{}", job.screen()));
    }

    fn at_rest(&self, job: &Agent<'_>, limit: u64) {
        eventually(limit, "rest", || {
            let state = job.now()["state"].clone();
            (state == "idle" || state == "done").then_some(())
        });
    }
}

fn report(job: &Agent<'_>, name: &str) {
    let entries = job.transcript();
    for entry in &entries {
        let text = entry["text"].as_str().unwrap_or_default();
        let text: String = text.chars().take(600).collect();
        eprintln!(
            "  | {} {} {}{}",
            entry["kind"].as_str().unwrap_or("?"),
            entry["tool"].as_str().unwrap_or_default(),
            if entry["failed"] == true {
                "FAILED "
            } else {
                ""
            },
            text.replace('\n', "\n  |     ")
        );
    }
    let line = job.line();
    say("its direct line, by who wrote and how far it got:");
    for post in &line {
        let text: String = post["text"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(160)
            .collect();
        eprintln!(
            "  > {} {}: {text}",
            post["author"]["kind"], post["receipts"][0]["progress"]
        );
    }
    if let Ok(out) = std::env::var("TRY75_OUT") {
        let all = json!({"transcript": entries, "line": line});
        std::fs::write(format!("{out}/{name}.json"), all.to_string()).expect("a file");
    }
}

pub fn try75(rig: &Rig, engine: &str, after_stop: AfterStop) {
    let case = std::env::var("TRY75_CASE").expect("TRY75_CASE");
    let seconds: u64 = std::env::var("TRY75_SECONDS").map_or(20, |s| s.parse().expect("seconds"));
    let with_step = std::env::var("TRY75_WITH_STEP").is_ok();
    rig.set("check_minutes", &json!(90));
    let mut server = rig.serve();
    let floor = server.open_floor(&rig.repository).id;
    let id = server.open_job(&rig.repository, "avocet").id;
    server.agent(&id).reaches(&["idle", "done"]);
    let worksite = rig.repository.display().to_string();
    let wanted = json!({"worksite": worksite, "title": "T", "body": "Do it.", "key": "1"});
    let number = server.post("/api/v1/tickets", &wanted)["number"]
        .as_i64()
        .expect("a number");
    let site = worksite.replace('/', "%2F");
    server.post(
        &format!("/api/v1/tickets/{number}/act?worksite={site}"),
        &json!({"action": "promote"}),
    );
    let t = Try { rig, number };

    let first = match case.as_str() {
        "hold" => json!({"criteria": one("unchecked"), "breaks": [], "fixes": []}),
        "refused" => json!({"criteria": one("fails"), "breaks": [], "fixes": []}),
        _ => json!({"criteria": one("holds"), "breaks": [], "fixes": []}),
    };
    let last = json!({"criteria": one("holds"), "goals": one("holds"), "breaks": [], "fixes": []});
    let steps = json!([
        {"kind": "design", "goal": "Draw it", "criteria": [checker(seconds, &first)]},
        {"kind": "build", "goal": "Build it", "criteria": [checker(5, &last)]},
    ]);
    let blueprint = json!({"goals": ["It works"], "tickets": [t.number], "steps": steps});
    let end = |step: usize| {
        let mut arguments = json!({"result": "Did it"});
        if with_step {
            arguments["step"] = json!(step);
        }
        ours("end_step", arguments)
    };
    let mut script = vec![
        ours(
            "act_on_ticket",
            json!({"number": number, "action": "claim"}),
        ),
        ours("file_blueprint", blueprint),
        end(1),
    ];
    match case.as_str() {
        "gives-up-again" => script.push(end(1)),
        "gives-up-next" => script.push(end(2)),
        _ => {}
    }
    if case == "refused" {
        let fix = json!({"item": "B1", "fixed": true, "remark": "seen"});
        let fixed = json!({"criteria": [], "breaks": [], "fixes": [fix]});
        let fixed =
            json!({"criteria": one("holds"), "breaks": fixed["breaks"], "fixes": fixed["fixes"]});
        let answer = json!({"item": "B1", "answer": "fixed", "text": checker(3, &fixed)});
        script.extend([ours("answer_items", json!({"answers": [answer]})), end(1)]);
    }
    if case == "dies" {
        std::fs::write(rig.folder.join("dies"), "").expect("a file");
        drop(server);
        server = rig.serve();
    }
    say(&format!(
        "==== {engine}, {case}, a check of {seconds} s, step passed: {with_step} ===="
    ));
    let since = Instant::now();
    server.agent(&id).tell(&Script::then_say(script, "went on"));
    if case != "dies" {
        t.checking(&server);
    }
    match case.as_str() {
        "long" => {
            let mut last = String::new();
            while t.blueprint(&server)["stage"] == "checking" {
                let state = server.agent(&id).now()["state"].to_string();
                if state != last {
                    say(&format!(
                        "after {} s the API says {state}",
                        since.elapsed().as_secs()
                    ));
                    last = state;
                }
                std::thread::sleep(Duration::from_secs(10));
            }
        }
        "seen" => {
            let look = ours("list_jobs", json!({}));
            server
                .agent(&floor)
                .tell(&Script::then_say([look], "looked"));
            let link = rig
                .command(&rig.program)
                .args(["link"])
                .output()
                .expect("hopper link");
            let out = std::env::var("TRY75_OUT").expect("TRY75_OUT");
            let link = String::from_utf8_lossy(&link.stdout).trim().to_owned();
            std::fs::write(format!("{out}/{engine}.link"), format!("{link}\n{id}\n"))
                .expect("a file");
            t.shown(&server, &server.agent(&id));
            t.checked(&server, seconds + 60);
            report(&server.agent(&floor), &format!("{engine}-foreman"));
        }
        "gives-up-again" | "gives-up-next" | "gives-up-rests" => {
            std::thread::sleep(Duration::from_secs(6));
            say(&format!(
                "after the call was given up the API says {}",
                server.agent(&id).now()["state"]
            ));
            t.checked(&server, seconds + 60);
            std::thread::sleep(Duration::from_secs(5));
        }
        "plain" | "hold" | "refused" => {
            t.shown(&server, &server.agent(&id));
            t.checked(&server, seconds + 60);
        }
        "stop" => {
            say("stop is pressed");
            server.agent(&id).act("/stop");
            t.at_rest(&server.agent(&id), 20);
            t.shown(&server, &server.agent(&id));
            t.checked(&server, seconds + 60);
            std::thread::sleep(Duration::from_secs(8));
            say(&format!(
                "8 s after the check the API says {}",
                server.agent(&id).now()["state"]
            ));
            if after_stop == AfterStop::WaitsForTyping {
                rig.types_to("job-avocet", &Script::say("typed after").words());
                std::thread::sleep(Duration::from_secs(5));
            }
        }
        "talk" => {
            let mut terminal = crate::by_hand::opens(rig, "avocet");
            say("a line is typed");
            terminal.press(&format!(
                "{}\r",
                Script::say("answers what was typed").words()
            ));
            std::thread::sleep(Duration::from_secs(3));
            say("a post is written");
            server.agent(&id).tell(&Script::say("answers the post"));
            std::thread::sleep(Duration::from_secs(4));
            t.shown(&server, &server.agent(&id));
            t.checked(&server, seconds + 60);
            std::thread::sleep(Duration::from_secs(5));
            drop(terminal);
        }
        "agent-restart" => {
            say("the agent is restarted");
            server.agent(&id).act("/restart");
            t.at_rest(&server.agent(&id), 60);
            t.shown(&server, &server.agent(&id));
            t.checked(&server, seconds + 60);
        }
        "agent-killed" => {
            say("the agent's program is killed");
            let folder = server.agent(&id).folder();
            kill(&programs_in(&folder));
            t.checked(&server, seconds + 60);
            server.agent(&id).act("/restart");
        }
        "server-stop" => {
            say("the server is told to stop");
            let took = server.stop();
            say(&format!("the server stopped after {} ms", took.as_millis()));
            server = rig.serve();
            say("the server is back");
            t.checked(&server, seconds + 60);
        }
        "server-kill" => {
            say("the server is killed");
            server.kill();
            server = rig.serve();
            say("the server is back");
            t.checked(&server, seconds + 60);
        }
        "dies" => {
            server.ends();
            say("the server died with its answer");
            server = rig.serve();
            say("the server is back");
        }
        _ => panic!("no such case: {case}"),
    }
    std::thread::sleep(Duration::from_secs(4));
    t.at_rest(&server.agent(&id), 60);
    if case == "dies" {
        std::thread::sleep(Duration::from_secs(10));
        t.checked(&server, 60);
    }
    if case == "hold" {
        let now = t.blueprint(&server);
        let act = json!({"action": "approve", "hold": now["hold"], "text": "It may pass."});
        server.post(&format!("/api/v1/blueprints/{}/act", now["id"]), &act);
        std::thread::sleep(Duration::from_secs(5));
    }
    let blueprint = t.blueprint(&server);
    say(&format!(
        "at the end, {} s in: stage {}",
        since.elapsed().as_secs(),
        blueprint["stage"]
    ));
    for step in blueprint["steps"].as_array().into_iter().flatten() {
        eprintln!(
            "  step {}: ended {}, runs of a check {}",
            step["goal"],
            step["ended"]["how"],
            step["checks"].as_array().map_or(0, Vec::len)
        );
    }
    let name = format!(
        "{engine}-{case}{}",
        std::env::var("TRY75_NAME").unwrap_or_default()
    );
    report(&server.agent(&id), &name);
}
