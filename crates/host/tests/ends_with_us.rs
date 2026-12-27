//! What a server started ends when the server is killed.

use hopper_host::PrivateFolder;
use hopper_host::run::{CommandRunner, RunOptions, SystemRunner};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const FOLDER: &str = "HOPPER_TEST_FOLDER";

fn until(what: &str, mut look: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !look() {
        assert!(Instant::now() < end, "{what} never came");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn runs(pid: &str) -> bool {
    // The pid as well, because macOS can leave the state of a running program blank.
    let out = Command::new("ps")
        .args(["-o", "pid=,stat=", "-p", pid])
        .output();
    let line = String::from_utf8(out.expect("run ps").stdout).expect("text");
    let mut words = line.split_whitespace();
    words.next().is_some() && !words.next().is_some_and(|stat| stat.starts_with('Z'))
}

/// Only does something when the test below starts it, as the server that will be killed.
#[test]
fn the_one_that_is_killed() {
    let Some(folder) = std::env::var_os(FOLDER) else {
        return;
    };
    // The child ignores the friendly signal, and both have to go. It ends by itself after about a
    // minute, so that a failure here leaves nothing behind.
    let script = "sh -c 'trap \"\" TERM; echo $$ > child; for i in 1 2 3 4 5 6; do sleep 10; done' & \
                  echo $$ > leader; wait";
    let options = RunOptions {
        cwd: Some(Path::new(&folder)),
        timeout: Some(Duration::from_secs(60)),
        ends_with_us: true,
        ..Default::default()
    };
    SystemRunner.run("/bin/sh", &["-c", script], options);
}

#[test]
fn a_killed_server_takes_its_programs_along() {
    let temporary = PrivateFolder::new().expect("a folder");
    let folder = temporary.path().to_owned();
    let mut server = Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "the_one_that_is_killed"])
        .env(FOLDER, &folder)
        .stdout(Stdio::null())
        .spawn()
        .expect("start it");
    let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap_or_default();
    until("both", || {
        read("leader").ends_with('\n') && read("child").ends_with('\n')
    });
    let pids = [read("leader"), read("child")].map(|pid| pid.trim().to_owned());
    assert!(pids.iter().all(|pid| runs(pid)));
    server.kill().expect("kill");
    server.wait().expect("wait");
    until("the end of both", || !pids.iter().any(|pid| runs(pid)));
}

#[test]
fn a_program_that_ends_by_itself_answers_as_always() {
    let options = RunOptions {
        ends_with_us: true,
        ..Default::default()
    };
    let started = Instant::now();
    let out = SystemRunner.run("/bin/sh", &["-c", "echo said; exit 3"], options);
    assert_eq!((out.code, out.stdout.as_str()), (3, "said\n"));
    assert!(started.elapsed() < Duration::from_secs(1), "nobody waits");
}
