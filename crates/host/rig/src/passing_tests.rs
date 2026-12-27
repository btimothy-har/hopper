use crate::{Programs, gone, is_running, lasting, that_stay};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

/// Ends what the test started, also when it fails.
struct Running {
    folder: PathBuf,
    helper: Child,
    own: Child,
}

impl Drop for Running {
    fn drop(&mut self) {
        for child in [&mut self.helper, &mut self.own] {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Stand-ins: `sleep` for a helper that comes and goes, and a git that waits for input for an agent's own program.
#[test]
fn a_program_that_comes_and_goes_is_not_expected_to_stay_and_every_other_is() {
    let folder = std::env::temp_dir().join(format!("hp{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let folder = folder.canonicalize().expect("a real path");
    let helper = Command::new("sleep").arg("60").current_dir(&folder).spawn();
    let own = Command::new("git")
        .args(["hash-object", "--stdin"])
        .current_dir(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn();
    let mut running = Running {
        folder: folder.clone(),
        helper: helper.expect("run sleep"),
        own: own.expect("run git"),
    };
    let (helper, own) = (running.helper.id(), running.own.id());
    let mut both = vec![helper, own];
    both.sort_unstable();

    let before = lasting(&folder, &["sleep"]);
    assert_eq!(before.all, both);
    assert_eq!(before.staying, [own]);

    running.helper.kill().expect("end the helper");
    running.helper.wait().expect("it ended");
    let without = lasting(&folder, &["sleep"]);
    assert_eq!(without.all, [own]);
    assert_eq!(without.staying, before.staying);

    running.own.kill().expect("end the other");
    running.own.wait().expect("it ended");
    let none = Programs::of(&folder, &["sleep"]);
    assert_ne!(none.staying, before.staying, "its end has to show");
}

/// Stand-ins: a `sleep` that ends by itself for the gh that an engine runs once, and one that lasts for the engine.
#[test]
fn a_program_that_passes_through_is_not_expected_to_run_still_and_one_that_was_ended_is() {
    let folder = std::env::temp_dir().join(format!("hq{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let folder = folder.canonicalize().expect("a real path");
    let sleep = |seconds: &str| {
        let started = Command::new("sleep")
            .arg(seconds)
            .current_dir(&folder)
            .spawn();
        started.expect("run sleep")
    };
    let mut running = Running {
        folder: folder.clone(),
        own: sleep("60"),
        // Well within the half second between two looks.
        helper: sleep("0.2"),
    };
    let own = running.own.id();
    assert!(
        is_running(running.helper.id()),
        "it runs as the look begins"
    );
    let stay = that_stay(&folder, &[]);
    assert_eq!(stay, [(own, "sleep".to_owned())]);
    assert!(gone(&stay).is_empty());

    running.own.kill().expect("end the other");
    running.own.wait().expect("it ended");
    assert_eq!(gone(&stay), [&(own, "sleep".to_owned())]);
}
