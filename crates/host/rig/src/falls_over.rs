use crate::server::Agent;
use crate::{Rig, kill, programs_in, terminate, until, until_or, with_descendants};
use hopper_fake_engine::{Script, Step};
use serde_json::{Value, json};
use std::thread;
use std::time::Duration;

const READY: &[&str] = &["idle", "done"];

/// What a Foreman whose program ended is told.
const BACK: &str = "Hopper started you again";

/// A Foreman is killed in the middle of a turn, and then at the same moment as its two Operators. Nobody does anything,
/// and it goes on in its conversation, is told what happened, and can start each of them again.
pub fn falls_over(rig: &Rig) {
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(READY);
    floor.answers("before");
    let folder = rig.floor_folder().expect("a checkout");
    let cut = floor.tell(&Script::then_say([Step::Wait(300_000)], "cut off"));
    floor.progress(cut, "taken");
    kill(&programs_in(&folder));
    let meanwhile = floor.tell(&Script::say("came meanwhile"));
    floor.progress(meanwhile, "taken");
    floor.said_once("came meanwhile");
    floor.hears_that_it_is_back(1);
    assert_eq!(floor.times_said("before"), 1, "its conversation");
    // Until it has read that, it is not told again.
    let read = Step::Call {
        tool: "read_posts".to_owned(),
        arguments: json!({}),
    };
    floor.tell(&Script::then_say([read], "read it"));
    floor.said_once("read it");
    let transcript = json!(floor.transcript()).to_string();
    assert!(transcript.contains(BACK), "{transcript}");

    // As a stray `pkill` does it.
    let jobs = ["avocet", "bittern"].map(|name| server.open_job(&rig.repository, name));
    for job in &jobs {
        job.reaches(READY);
    }
    let mut all = programs_in(&folder);
    all.extend(jobs.iter().flat_map(|job| programs_in(&job.folder())));
    terminate(&all);
    floor.hears_that_it_is_back(2);
    until("the end of both Operators", || {
        let ended = |job: &Agent<'_>| job.now()["state"] == "ended";
        jobs.iter().all(ended).then_some(())
    });
    let line = floor.line();
    let texts: Vec<&str> = line.iter().filter_map(|p| p["text"].as_str()).collect();
    for name in ["avocet", "bittern"] {
        let of_it = |text: &&&str| text.contains(&format!("The Operator of {name}"));
        assert_eq!(texts.iter().filter(of_it).count(), 1, "{texts:#?}");
    }
    let reopen = ["avocet", "bittern"].map(|name| Step::Call {
        tool: "reopen_job".to_owned(),
        arguments: json!({"job": name}),
    });
    floor.tell(&Script::then_say(reopen, "both again"));
    floor.said_once("both again");
    for job in &jobs {
        job.reaches(READY);
    }
}

/// A signal hits what started the engine, and not the engine, which may run on for a while. It is ended before the next
/// one goes on in its conversation.
pub fn loses_its_launcher(rig: &Rig) {
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(READY);
    floor.answers("before");
    let folder = rig.floor_folder().expect("a checkout");
    // The server looks every few seconds at what runs of it.
    thread::sleep(Duration::from_secs(7));
    let before = programs_in(&folder);
    let has_most_below = |pid: &&u32| with_descendants(vec![**pid]).len();
    let launcher = before
        .iter()
        .max_by_key(has_most_below)
        .expect("a launcher");
    assert!(with_descendants(vec![*launcher]).len() > 1, "{before:?}");
    kill(&[*launcher]);
    floor.hears_that_it_is_back(1);
    floor.answers("after");
    assert_eq!(floor.times_said("before"), 1, "its conversation");
    let now = programs_in(&folder);
    let is_left = now.iter().any(|pid| before.contains(pid));
    assert!(!is_left, "two of them: {before:?} {now:?}");
}

impl Agent<'_> {
    /// Waits until it was told so for this many times in all, each of them has reached it, and it is at rest.
    fn hears_that_it_is_back(&self, times: usize) {
        let look = || {
            let line = self.line();
            let of_it = |post: &&Value| post["text"].as_str().is_some_and(|t| t.contains(BACK));
            let told: Vec<_> = line.iter().filter(of_it).cloned().collect();
            assert!(told.len() <= times, "{told:#?}");
            (told.len() == times).then_some(())
        };
        until_or("that it is back", look, || {
            format!("{}\n{}", self.now(), self.screen())
        });
        until("its rest", || {
            READY.contains(&self.now()["state"].as_str()?).then_some(())
        });
    }
}
