use crate::{Rig, is_running, kill, programs_in, until};
use hopper_fake_engine::{Script, Step};
use std::time::Duration;

/// Ends what a failed test would leave.
struct Left(Vec<u32>);

impl Drop for Left {
    fn drop(&mut self) {
        self.0.retain(|pid| is_running(*pid));
        if !self.0.is_empty() {
            kill(&self.0);
        }
    }
}

/// The server dies while it waits for the last of what a stopped agent had started. The next one finishes the Stop.
pub fn dies_in_a_stop(rig: &Rig) {
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(&["idle", "done"]);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let folder = job.folder();
    let own = programs_in(&folder);
    job.tell(&Script::then_say([Step::Leave], "left it"));
    job.said_once("left it");
    let mut left = Left(programs_in(&folder));
    left.0.retain(|pid| !own.contains(pid));
    assert!(!left.0.is_empty(), "it started nothing");
    let (id, foreman) = (job.id.clone(), floor.id.clone());

    let _asked = server.send("POST", &job.path("/stop"), None);
    until("the end of its program", || {
        own.iter().all(|pid| !is_running(*pid)).then_some(())
    });
    server.kill();
    // Otherwise the Stop was over, and this shows nothing.
    assert!(left.0.iter().all(|pid| is_running(*pid)));

    let server = rig.serve();
    let job = server.agent(&id);
    job.reaches(&["stopped"]);
    assert!(!left.0.iter().any(|pid| is_running(*pid)));
    job.tell(&Script::say("not now"));
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(job.now()["state"], "stopped");
    assert_eq!(programs_in(&folder), Vec::<u32>::new());
    let line = server.agent(&foreman).line();
    let told = line.iter().filter_map(|post| post["text"].as_str());
    let of_it: Vec<_> = told.filter(|text| text.contains("avocet")).collect();
    assert_eq!(of_it.len(), 1, "{of_it:?}");
    assert!(of_it[0].starts_with("The person stopped the Operator of avocet."));
}
