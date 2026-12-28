use crate::checked::{BY_POST, Work, hand_in};
use crate::server::Agent;
use crate::{Rig, is_running, kill, programs_in, until};
use hopper_fake_engine::{Script, Step};
use std::path::Path;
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

/// The server dies while it waits for the last of what an agent had started, of which somebody asked `what`: `stop`,
/// `restart` or `close`. The next one finishes that. A call of the agent waited for a check, which goes on: its result
/// is a post then, and nobody hears it once the job is closed.
pub fn dies_in(rig: &Rig, what: &str) {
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

    let (work, mut begins) = Work::new(rig, &server, id.clone(), 1);
    begins.push(hand_in(1));
    job.tell(&Script::then_say(begins, "cut off"));
    work.is_checked(&server, 1);

    let _asked = server.send("POST", &job.path(&format!("/{what}")), None);
    until("the end of its program", || {
        own.iter().all(|pid| !is_running(*pid)).then_some(())
    });
    server.kill();
    // Otherwise it was over, and this shows nothing.
    assert!(left.0.iter().all(|pid| is_running(*pid)));

    let server = rig.serve();
    let job = server.agent(&id);
    // It never says that the program ended by itself or by something else: `reaches` fails over that.
    job.reaches(match what {
        "stop" => &["stopped"],
        "restart" => &["idle", "done"],
        _ => &["closed"],
    });
    assert!(!left.0.iter().any(|pid| is_running(*pid)));
    assert_eq!(folder.exists(), what != "close");
    match what {
        "stop" => {
            work.passes(&server, 1);
            work.hears(&job, 1, BY_POST);
            job.stays(&folder);
            job.act("/restart");
            job.progress(work.posted(&job, 1), "taken");
        }
        "restart" => {
            job.answers("goes on");
            assert_eq!(job.times_said("left it"), 1, "its conversation");
            work.is_checked(&server, 1);
            work.passes(&server, 1);
            work.hears(&job, 1, BY_POST);
        }
        _ => {
            work.lets_go(1);
            job.stays(&folder);
            assert_eq!(work.told(&job, 1), (0, 0));
        }
    }
    let line = server.agent(&foreman).line();
    let told: Vec<_> = line
        .iter()
        .filter_map(|post| post["text"].as_str())
        .collect();
    let stopped = "The person stopped the Operator of avocet.";
    let of_stop = told.iter().filter(|text| text.starts_with(stopped));
    assert_eq!(of_stop.count(), usize::from(what == "stop"), "{told:?}");
    assert!(!told.iter().any(|text| text.contains("ended")), "{told:?}");
}

/// The server dies while the working copy of a job that closes is put away, when nothing of the agent runs any more.
/// The next one closes the job and starts nothing.
pub fn dies_while_a_copy_is_put_away(rig: &Rig) {
    let seen = rig.folder.join("reads-the-file");
    // Git reads the file through this when the copy is saved.
    let slow = format!("touch '{}'; sleep 6; cat", seen.display());
    let info = rig.repository.join(".git/info");
    std::fs::create_dir_all(&info).expect("a folder");
    std::fs::write(info.join("attributes"), "*.slow filter=slow\n").expect("the attributes");
    rig.git(&rig.repository, &["config", "filter.slow.clean", &slow]);
    let server = rig.serve();
    server
        .open_floor(&rig.repository)
        .reaches(&["idle", "done"]);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let folder = job.folder();
    std::fs::write(folder.join("half.slow"), "half").expect("a file");
    let id = job.id.clone();
    let _asked = server.send("POST", &job.path("/close"), None);
    until("git's look at the file", || seen.exists().then_some(()));
    server.kill();

    let server = rig.serve();
    let job = server.agent(&id);
    let closed = job.reaches(&["closed"]);
    job.stays(&folder);
    let note = closed["note"].as_str().expect("a note");
    assert!(!folder.exists(), "{note}");
    let patch = std::fs::read_to_string(folder.with_extension("patch"));
    assert!(patch.expect("the patch").contains("+half"), "{note}");
}

impl Agent<'_> {
    /// Nothing starts it: no post, and not the time that passes.
    fn stays(&self, folder: &Path) {
        let state = self.now()["state"].clone();
        if state == "stopped" {
            self.tell(&Script::say("not now"));
        }
        std::thread::sleep(Duration::from_secs(5));
        assert_eq!(self.now()["state"], state);
        assert_eq!(programs_in(folder), Vec::<u32>::new());
    }
}
