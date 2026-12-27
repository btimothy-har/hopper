//! What a test started ends when the test is killed, which leaves it no time to clean up.

use crate::by_hand::a_person_at_two_terminals;
use crate::upgrade::{domain, has_service};
use crate::{
    Binary, Rig, has_core, is_running, kill, kill_by, programs_in, until, with_descendants,
};
use serde_json::{Value, json};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FOLDER: &str = "HOPPER_TEST_FOLDER";

/// A run that is to be killed is in a process group of its own, so nobody who ends its test ends it too. That test holds
/// the other end of the input, which closes with it.
fn ends_with_its_input() {
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        Command::new("/bin/sh")
            .args(["-c", "kill -s KILL 0"])
            .status()
    });
}

/// Starts one of the runs here that are to be killed. It says in this folder when it has `started`.
fn start(run: &str, folder: &Path) -> Child {
    start_as(false, run, folder)
}

/// A run that `is_deaf` ignores a hang-up, with all below it, unless one of them says otherwise: as one that was started
/// under `nohup`.
fn start_as(is_deaf: bool, run: &str, folder: &Path) -> Child {
    std::fs::create_dir_all(folder).expect("a folder");
    let own = std::env::current_exe().expect("this test");
    let mut command = if is_deaf {
        let mut shell = Command::new("/bin/sh");
        shell
            .args(["-c", "trap '' HUP; exec \"$0\" \"$@\""])
            .arg(own);
        shell
    } else {
        Command::new(std::env::current_exe().expect("this test"))
    };
    // It is not to build the program again: on macOS that takes the file away for a moment, also from a test here that
    // is about to start it. So it gets the one that is built, and a cargo that only fails. It says why it fails on its
    // errors, which are this test's, and not in its output.
    let built = Binary::WithTheFake;
    command
        .args(["--exact", run, "--nocapture"])
        .env(FOLDER, folder)
        .env(built.ready(), built.path())
        .env("CARGO", "/usr/bin/false")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .process_group(0)
        .spawn()
        .expect("start it")
}

/// What it said.
fn started(run: &mut Child, folder: &Path) -> Value {
    until("a run that has started", || {
        assert!(run.try_wait().expect("look").is_none(), "it ended early");
        let text = std::fs::read(folder.join("started")).ok()?;
        Some(serde_json::from_slice(&text).expect("JSON"))
    })
}

fn says_started(folder: &Path, what: &Value) {
    std::fs::write(folder.join("written"), what.to_string()).expect("write");
    std::fs::rename(folder.join("written"), folder.join("started")).expect("rename");
}

/// Only does something when the test below starts it, as the run that will be killed.
#[test]
fn the_run_that_is_killed() {
    let Some(folder) = std::env::var_os(FOLDER) else {
        return;
    };
    ends_with_its_input();
    let rig = Rig::new(Binary::WithTheFake, "fake", &[], Arc::new(())).expect("a core");
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(&["idle", "done"]);
    let status = rig.core("status");
    let pid = |of: &Value| serde_json::from_value(of["pid"].clone()).expect("its pid");
    // With systemd, what holds the terminals is no child of the core.
    let (core, holder) = (pid(&status), pid(&status["holder"]));
    let mut pids = with_descendants(vec![core, holder, server.pid().expect("its pid")]);
    pids.sort_unstable();
    pids.dedup();
    let started = json!({"pids": pids, "folders": [rig.folder, rig.home]});
    says_started(Path::new(&folder), &started);
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn a_killed_run_leaves_no_process_and_no_folder() {
    if !has_core() {
        return;
    }
    let folder = std::env::temp_dir().join(format!("hopper-killed-{}", std::process::id()));
    let mut run = start("killed::the_run_that_is_killed", &folder);
    let started = started(&mut run, &folder);
    let pids: Vec<u32> = serde_json::from_value(started["pids"].clone()).expect("pids");
    // The core, what holds its terminals, the agent's program in one of them, its engine, and the server.
    assert!(pids.len() >= 5 && pids.iter().all(|pid| is_running(*pid)));

    // Some end the process group, and others every descendant.
    let descendants = with_descendants(vec![run.id()]);
    let group = format!("-{}", run.id());
    let killed = Command::new("kill")
        .args(["-s", "KILL", "--", &group])
        .status();
    assert!(killed.expect("run kill").success());
    kill(&descendants);
    run.wait().expect("wait");

    let folders: Vec<String> = serde_json::from_value(started["folders"].clone()).expect("paths");
    let end = Instant::now() + Duration::from_secs(20);
    let (mut left, mut kept) = (pids, folders);
    while !(left.is_empty() && kept.is_empty()) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
        left.retain(|pid| is_running(*pid));
        kept.retain(|path| Path::new(path).exists());
    }
    // A failure leaves nothing behind either.
    if !left.is_empty() {
        kill(&left);
    }
    std::fs::remove_dir_all(&folder).expect("clean up");
    assert_eq!((left, kept), (vec![], vec![]), "what the run left");
}

/// What comes of it is killed by some. Nothing here is.
#[test]
fn only_what_is_below_a_process_of_the_tests_own_is_listed() {
    // `launchd`, or `init`, is 1 and the parent of all, and 0 is its parent.
    for id in [0, 1] {
        let listed = std::panic::catch_unwind(|| with_descendants(vec![std::process::id(), id]));
        assert!(listed.is_err(), "{id} was walked");
    }
    let own = std::process::id();
    assert!(with_descendants(vec![own]).contains(&own));
}

/// The signals go to a stand-in that only writes them down.
#[test]
fn only_a_process_of_the_tests_own_is_signalled() {
    let own = std::process::id();
    let mut sent = Vec::new();
    // As `kill` reads it, the last one is -1: every process there is.
    for id in [0, 1, u32::MAX] {
        let asked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            kill_by(&[own, id], |name, pid| {
                sent.push((name.to_owned(), pid));
                true
            });
        }));
        assert!(asked.is_err(), "{id} was taken");
        assert_eq!(sent, [], "before {id} was refused");
    }
    kill_by(&[own], |name, pid| {
        sent.push((name.to_owned(), pid));
        true
    });
    assert_eq!(sent, [("-9".to_owned(), own)]);
}

/// Looks whether the core still runs when an engine's folder would go.
struct Kept {
    core: AtomicU32,
    ran: Arc<Mutex<Option<bool>>>,
}

impl Drop for Kept {
    fn drop(&mut self) {
        *self.ran.lock().expect("nobody failed") = Some(is_running(*self.core.get_mut()));
    }
}

/// A core that is stopped writes down what it has, and would make the folder anew.
#[test]
fn an_engines_folder_goes_after_the_core_whatever_the_test_lets_go_of_first() {
    let ran = Arc::new(Mutex::new(None));
    let kept = Arc::new(Kept {
        core: AtomicU32::new(0),
        ran: ran.clone(),
    });
    let Some(rig) = Rig::new(Binary::WithTheFake, "fake", &[], kept.clone()) else {
        return;
    };
    let core = serde_json::from_value(rig.core("status")["pid"].clone());
    let core: u32 = core.expect("its pid");
    kept.core.store(core, Ordering::Relaxed);
    let ran = || *ran.lock().expect("nobody failed");
    drop(kept);
    assert_eq!(ran(), None, "it went before the core");
    drop(rig);
    assert_eq!(ran(), Some(false));
}

/// For a moment there is no core to stop then, and what holds the terminals starts one a few seconds later.
#[test]
fn a_test_that_ends_while_its_core_restarts_leaves_nothing_that_starts_it_again() {
    if !has_core() {
        return;
    }
    let left = [0, 25, 50, 75, 100].map(|after| {
        let rig = Rig::new(Binary::WithTheFake, "fake", &[], Arc::new(())).expect("a core");
        let sleeps = ["run", "--bg", "--", "/bin/sleep", "300"];
        let out = rig.command("herdr-core").args(sleeps).output();
        assert!(out.expect("run the core").status.success());
        let holder = serde_json::from_value(rig.core("status")["holder"]["pid"].clone());
        let pids = with_descendants(vec![holder.expect("its pid")]);
        assert_eq!(pids.len(), 2, "what holds the terminal, and its program");

        let mut restart = rig.command("herdr-core");
        restart.args(["server", "restart"]).stdout(Stdio::null());
        let mut restart = restart.stderr(Stdio::null()).spawn().expect("restart");
        std::thread::sleep(Duration::from_millis(after));
        restart.kill().expect("kill");
        restart.wait().expect("wait");
        drop(rig);

        let left: Vec<u32> = pids.into_iter().filter(|pid| is_running(*pid)).collect();
        // A failure leaves nothing behind either.
        if !left.is_empty() {
            kill(&left);
        }
        (after, left)
    });
    assert_eq!(left, [0, 25, 50, 75, 100].map(|after| (after, vec![])));
}

/// Only does something when the test below starts it, as the run that will be killed.
#[test]
fn the_run_with_a_person_at_its_terminals() {
    let Some(folder) = std::env::var_os(FOLDER) else {
        return;
    };
    ends_with_its_input();
    let rig = Rig::new(Binary::WithTheFake, "fake", &[], Arc::new(())).expect("a core");
    let server = rig.serve();
    let _terminals = a_person_at_two_terminals(&rig, &server);
    let both = rig.home.parent().expect("the folder of both");
    let started = json!({"repository": rig.repository, "folders": [rig.folder, both]});
    says_started(Path::new(&folder), &started);
    std::thread::sleep(Duration::from_secs(60));
}

/// The programs that work in one of these folders, or name one.
fn programs_about(folders: &[PathBuf], repository: &Path) -> Vec<u32> {
    let out = Command::new("ps")
        .args(["-axwwo", "pid=,command="])
        .output();
    let out = String::from_utf8_lossy(&out.expect("run ps").stdout).into_owned();
    let names_one = |line: &&str| {
        let inside = |folder: &PathBuf| line.contains(&format!("{}/", folder.display()));
        folders.iter().any(inside)
    };
    let pid = |line: &str| line.split_whitespace().next()?.parse().ok();
    let mut found: Vec<u32> = out.lines().filter(names_one).filter_map(pid).collect();
    let in_them = folders.iter().map(PathBuf::as_path).chain([repository]);
    found.extend(in_them.flat_map(programs_in));
    found.sort_unstable();
    found.dedup();
    found
}

/// A person's terminal is in a process group of its own, so it goes on when the run's group is ended, as by a time limit.
/// What it does then must not start a core again, once the rig has stopped its own.
#[test]
fn a_run_that_is_killed_with_a_person_at_its_terminals_leaves_no_core() {
    if !has_core() {
        return;
    }
    let folder = std::env::temp_dir().join(format!("hopper-typing-{}", std::process::id()));
    let mut run = start_as(
        true,
        "killed::the_run_with_a_person_at_its_terminals",
        &folder,
    );
    let started = started(&mut run, &folder);
    let folders: Vec<PathBuf> = serde_json::from_value(started["folders"].clone()).expect("paths");
    let repository: PathBuf =
        serde_json::from_value(started["repository"].clone()).expect("a path");

    let group = format!("-{}", run.id());
    let killed = Command::new("kill")
        .args(["-s", "KILL", "--", &group])
        .status();
    assert!(killed.expect("run kill").success());
    run.wait().expect("wait");
    std::fs::remove_dir_all(&folder).expect("clean up");

    let is_there = || {
        folders
            .iter()
            .filter(|path| path.exists())
            .collect::<Vec<_>>()
    };
    let end = Instant::now() + Duration::from_secs(30);
    while !is_there().is_empty() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    // What is started late takes a moment to be there.
    std::thread::sleep(Duration::from_secs(5));
    let left = programs_about(&folders, &repository);
    let kept: Vec<PathBuf> = is_there().into_iter().cloned().collect();
    // A failure leaves nothing behind either.
    if !left.is_empty() {
        kill(&with_descendants(left.clone()));
    }
    for path in &kept {
        let _ = std::fs::remove_dir_all(path);
    }
    assert_eq!((left, kept), (vec![], vec![]), "what the run left");
}

/// Only does something when the test below starts it, as the run that will be killed.
#[test]
fn the_run_that_installs() {
    let Some(folder) = std::env::var_os(FOLDER) else {
        return;
    };
    ends_with_its_input();
    let rig = Rig::new(Binary::WithTheFake, "fake", &[], Arc::new(())).expect("a core");
    let both = rig.home.parent().expect("the folder of both");
    says_started(
        Path::new(&folder),
        &json!({"home": [rig.home], "folders": [rig.folder, both]}),
    );
    rig.keeper.runs(rig.command(&rig.program).arg("install"));
    std::thread::sleep(Duration::from_secs(60));
}

/// Asks about the service with this name, through a rig that has nothing to do with it.
fn asks_service(rig: &Rig, name: &str, mac: &str, linux: &str) -> bool {
    let out = if cfg!(target_os = "macos") {
        let target = format!("{}/{name}", domain());
        rig.command("launchctl").args([mac, &target]).output()
    } else {
        let unit = format!("{name}.service");
        rig.command("systemctl")
            .args(["--user", linux, &unit])
            .output()
    };
    out.expect("ask for the service").status.success()
}

/// The name of the service that is described in this home, if one is.
fn service_in(home: &Path) -> Option<String> {
    let files = std::fs::read_dir(home.join("service")).ok()?;
    let mut paths = files.filter_map(|file| Some(file.ok()?.path()));
    let is_whole = |path: &PathBuf| path.extension().is_some_and(|ending| ending != "part");
    let file = paths.find(is_whole)?;
    Some(file.file_stem()?.to_str()?.to_owned())
}

/// Nobody ends the install then: it goes on, and sets up a service that starts a server.
#[test]
fn a_run_that_is_killed_alone_leaves_nothing_of_what_it_installs() {
    let Some(rig) = Rig::new(Binary::WithTheFake, "fake", &[], Arc::new(())) else {
        return;
    };
    if !has_service(&rig) {
        return;
    }
    let left = [0, 200, 400, 600, 800].map(|after| {
        let folder = format!("hopper-installs-{}-{after}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let mut run = start("killed::the_run_that_installs", &folder);
        let started = started(&mut run, &folder);
        let paths = |name: &str| -> Vec<PathBuf> {
            serde_json::from_value(started[name].clone()).expect("paths")
        };
        let (homes, folders) = (paths("home"), paths("folders"));
        std::thread::sleep(Duration::from_millis(after));
        let mut pids = with_descendants(vec![run.id()]);
        run.kill().expect("kill");
        run.wait().expect("wait");
        std::fs::remove_dir_all(&folder).expect("clean up");

        // What describes the service goes with the folders, and so does its name.
        let mut service = None;
        let mut look = |pids: &mut Vec<u32>, is_over: &dyn Fn(&[u32]) -> bool| {
            let end = Instant::now() + Duration::from_secs(60);
            while !is_over(pids) && Instant::now() < end {
                service = service_in(&homes[0]).or(service.take());
                std::thread::sleep(Duration::from_millis(20));
                pids.retain(|pid| is_running(*pid));
            }
            service.clone()
        };
        let are_gone = |_: &[u32]| !folders.iter().any(|path| path.exists());
        look(&mut pids, &are_gone);
        pids.retain(|pid| is_running(*pid));
        let still_run = pids.clone();
        // A failure leaves nothing behind either.
        let service = look(&mut pids, &<[u32]>::is_empty);
        let service = service.filter(|name| asks_service(&rig, name, "print", "is-active"));
        if let Some(name) = &service {
            asks_service(&rig, name, "bootout", "stop");
        }
        let kept: Vec<_> = folders.iter().filter(|path| path.exists()).collect();
        for path in &kept {
            let _ = std::fs::remove_dir_all(path);
        }
        (after, still_run.len(), service, kept.len())
    });
    let nothing = [0, 200, 400, 600, 800].map(|after| (after, 0, None, 0));
    assert_eq!(
        left, nothing,
        "programs, a service and folders that are left"
    );
}
