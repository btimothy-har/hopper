use crate::{Rig, kill, programs_in, until, until_or};
use hopper_fake_engine::{Script, Step};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const READY: &[&str] = &["idle", "done"];
/// Longer than any test waits.
const FOR_EVER: Step = Step::Wait(300_000);

/// What an engine does with a post that comes after Escape stopped its turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterStop {
    TakesPosts,
    /// It leaves the post waiting, and reads it with the next words that somebody types at its terminal.
    WaitsForTyping,
}

/// Phase 3's test in docs/plan.md: posts to an idle agent, a busy one and a restarted one, stops a long turn
/// at its terminal and one with its program, and reads the answer that the agent posts in the ticket.
pub fn phase_3(rig: &Rig, after_stop: AfterStop) {
    let server = rig.serve();
    server.open_floor(&rig.repository).reaches(READY);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(READY);

    job.answers("while idle");

    // The turn goes on with the second post, and the agent speaks once for both.
    let long = job.tell(&Script::then_say([Step::Wait(3000)], "not said"));
    job.progress(long, "taken");
    let joined = job.tell(&Script::say("while busy"));
    job.progress(joined, "taken");
    job.said_once("while busy");

    let endless = job.tell(&Script::then_say([FOR_EVER], "stopped"));
    job.progress(endless, "taken");
    job.reaches(&["working"]);
    let stopping = Instant::now();
    let keys = format!("/api/v1/agents/{}/keys", job.id);
    server.ask("POST", &keys, Some(&json!({"key": "escape"})));
    job.reaches(READY);
    assert!(stopping.elapsed() < Duration::from_secs(20));
    if after_stop == AfterStop::TakesPosts {
        job.answers("after the stop");
    } else {
        let waits = job.tell(&Script::say("after the stop"));
        std::thread::sleep(Duration::from_secs(3));
        job.reaches(READY);
        job.progress(waits, "posted");
        rig.types_to("job-avocet", &Script::say("typed after the stop").words());
        job.progress(waits, "taken");
        job.said_once("typed after the stop");
    }

    // Nothing of it runs after the person's Stop, and a post waits for them to start it again.
    let cut = job.tell(&Script::then_say([FOR_EVER], "cut by the person"));
    job.progress(cut, "taken");
    assert_eq!(job.act("/stop")["state"], "stopped");
    let left = programs_in(&job.folder());
    assert!(left.is_empty(), "{left:?}");
    let waits = job.tell(&Script::say("while it was stopped"));
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(job.now()["state"], "stopped");
    job.progress(waits, "posted");
    job.act("/restart");
    job.progress(waits, "taken");
    job.said_once("while it was stopped");

    // It dies in the middle of a turn, and the next post comes while nobody is there.
    let cut = job.tell(&Script::then_say([FOR_EVER], "cut off"));
    job.progress(cut, "taken");
    kill(&programs_in(&job.folder()));
    until("the end", || (job.now()["state"] == "ended").then_some(()));
    let waited = job.tell(&Script::say("after the restart"));
    job.act("/restart");
    job.progress(waited, "taken");
    job.said_once("after the restart");

    // A restart that the person asks for, with a turn that runs.
    let cut = job.tell(&Script::then_say([FOR_EVER], "cut again"));
    job.progress(cut, "taken");
    job.act("/restart");
    job.answers("after a restart in a turn");

    // It holds the ticket, so a post there is for it. What it says in its own chat does not get there, and it is told
    // so. What it posts there is the answer.
    let worksite = rig.repository.display().to_string();
    let wanted =
        json!({"worksite": worksite, "title": "Talk", "body": "Say something.", "key": "1"});
    let ticket = server.post("/api/v1/tickets", &wanted);
    let number = ticket["number"].as_i64().expect("a number");
    let act = format!(
        "/api/v1/tickets/{number}/act?worksite={}",
        worksite.replace('/', "%2F")
    );
    server.post(&act, &json!({"action": "promote"}));
    let claim = Step::Call {
        tool: "act_on_ticket".to_owned(),
        arguments: json!({"number": number, "action": "claim"}),
    };
    job.tell(&Script::then_say([claim], "claimed"));
    job.said_once("claimed");
    let posts = format!("/api/v1/conversations/{}/posts", ticket["conversation_id"]);
    let ask = |script: Script| server.post(&posts, &json!({"text": script.words()}));
    let asked = ask(Script::say("in the ticket"));
    job.said_once("in the ticket");
    let notice = format!("without a word in ticket #{number}");
    let is_told = || {
        let has = |entry: &Value| entry["text"].as_str().is_some_and(|t| t.contains(&notice));
        let all = job.transcript();
        all.iter()
            .any(|entry| entry["kind"] == "told" && has(entry))
            .then_some(())
    };
    until_or("the notice", is_told, || job.explain());
    job.reaches(READY);
    let page = server.get(&posts);
    let last = page["posts"].as_array().expect("posts").last();
    assert_eq!(last.expect("a post")["id"], asked["id"], "{page:#?}");

    let write = Step::Call {
        tool: "post".to_owned(),
        arguments: json!({"ticket": number, "text": "by its own hand"}),
    };
    let asked = ask(Script::then_say([write], "posted it"));
    let answer = until("the answer in the ticket", || {
        let page = server.get(&posts);
        let all = page["posts"].as_array().expect("posts").clone();
        let asked = all
            .iter()
            .find(|post| post["id"] == asked["id"])
            .expect("the post");
        // The foreman of the worksite has a receipt too, and answers nothing.
        let receipts = asked["receipts"].as_array()?;
        let answered = receipts.iter().any(|r| r["progress"] == "answered");
        answered.then(|| all.last().cloned())?
    });
    assert_eq!(answer["text"], "by its own hand");
    assert_eq!(answer["author"]["agent_id"], job.id.as_str());

    let transcript = job.transcript();
    for words in [
        "while idle",
        "not said",
        "while busy",
        "stopped",
        "after the stop",
        "cut off",
        "after the restart",
        "cut again",
        "after a restart in a turn",
        "in the ticket",
        "posted it",
    ] {
        assert_eq!(job.times_told(words), 1, "{words}: {transcript:#?}");
    }
    for words in ["not said", "stopped", "cut off", "cut again"] {
        assert_eq!(job.times_said(words), 0, "{words}: {transcript:#?}");
    }
    let line = job.line();
    let by_nobody_else = |post: &Value| post["author"]["kind"] != "operator";
    assert!(line.iter().all(by_nobody_else), "{line:#?}");
}
