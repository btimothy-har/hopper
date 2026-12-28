//! What a server started ends when the server is killed.
//!
//! In a file of its own: this test starts the server itself, beside the runner, and on macOS that program can then hold
//! open what the runner opens for another test at that moment.

use hopper_host::PrivateFolder;
use hopper_host::run::{CommandRunner, RunOptions, SystemRunner};
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const FOLDER: &str = "HOPPER_TEST_FOLDER";
const RUNS: &str = "HOPPER_TEST_FILE_OF_A_PROGRAM_THAT_RUNS";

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

/// Ends with the test, also when that fails, and its leashes then end what it started.
struct Server(Child);

impl Server {
    /// Runs one test of this file as a program of its own.
    fn start(test: &str, name: &str, value: &Path) -> Self {
        let mut cmd = Command::new(std::env::current_exe().expect("this test"));
        cmd.args(["--exact", test]).env(name, value);
        Self(cmd.stdout(Stdio::null()).spawn().expect("start it"))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Waits for the end of them all, the first of which leads the group of the others. If one still runs by then, the
/// whole group is ended here, with what they started, and the test fails.
fn all_end(what: &str, pids: &[String]) {
    let end = Instant::now() + Duration::from_secs(20);
    while pids.iter().any(|pid| runs(pid)) {
        if Instant::now() > end {
            // One of them runs, so the number of their group is still theirs.
            let group = format!("-{}", pids[0]);
            let ended = Command::new("kill").args(["-KILL", "--", &group]).status();
            assert!(ended.is_ok_and(|code| code.success()), "end the group");
            panic!("{what} never came");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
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
    let mut server = Server::start("the_one_that_is_killed", FOLDER, &folder);
    let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap_or_default();
    until("both", || {
        read("leader").ends_with('\n') && read("child").ends_with('\n')
    });
    let pids = [read("leader"), read("child")].map(|pid| pid.trim().to_owned());
    assert!(pids.iter().all(|pid| runs(pid)));
    server.0.kill().expect("kill");
    server.0.wait().expect("wait");
    all_end("the end of both", &pids);
}

static RUNS_BY_NOW: OnceLock<CString> = OnceLock::new();

/// The system calls this in the server after each fork, before the server goes on. A fork that is not the program's
/// is let through after a while.
#[allow(unsafe_code)]
extern "C" fn die_once_the_program_runs() {
    let Some(file) = RUNS_BY_NOW.get() else {
        return;
    };
    for _ in 0..500 {
        // SAFETY: the path lives as long as this process, and `kill` takes two integers.
        unsafe {
            if libc::access(file.as_ptr(), libc::F_OK) == 0 {
                libc::kill(libc::getpid(), libc::SIGKILL);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Only does something when the test below starts it, as the server that is killed.
#[test]
#[allow(unsafe_code)]
fn the_one_that_is_killed_in_a_start() {
    let Some(file) = std::env::var_os(RUNS) else {
        return;
    };
    let path = CString::new(file.as_bytes()).expect("a path");
    RUNS_BY_NOW.set(path).expect("only once");
    // SAFETY: the function is there for as long as this process, and allocates nothing.
    let set = unsafe { libc::pthread_atfork(None, Some(die_once_the_program_runs), None) };
    assert_eq!(set, 0);
    let options = RunOptions {
        cwd: Path::new(&file).parent(),
        timeout: Some(Duration::from_secs(60)),
        ends_with_us: true,
        ..Default::default()
    };
    // Longer than the test waits for its end.
    let script = "echo $$ > new; mv new \"$1\"; exec sleep 40";
    let file = file.to_str().expect("text");
    SystemRunner.run("/bin/sh", &["-c", script, "sh", file], options);
}

/// The program runs, and the server has not even heard yet that it started.
#[test]
fn a_server_killed_in_the_middle_of_a_start_takes_the_program_along() {
    let temporary = PrivateFolder::new().expect("a folder");
    let file = temporary.path().join("runs");
    let mut server = Server::start("the_one_that_is_killed_in_a_start", RUNS, &file);
    let ended = server.0.wait().expect("wait");
    assert_eq!(ended.signal(), Some(libc::SIGKILL), "killed in the start");
    let pid = fs::read_to_string(&file).expect("its id");
    all_end("the end of the program", &[pid.trim().to_owned()]);
}
