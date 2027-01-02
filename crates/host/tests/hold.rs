//! The launcher as a real program.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn hold(script: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hopper-hold"));
    command.args(["/bin/sh", "-c", script]);
    command
}

#[test]
fn the_exit_code_comes_through() {
    let code = |script| hold(script).status().unwrap().code();
    assert_eq!(code("exit 0"), Some(0));
    assert_eq!(code("exit 42"), Some(42));
    assert_eq!(code("kill -9 $$"), Some(137));
    let missing = Command::new(env!("CARGO_BIN_EXE_hopper-hold"))
        .arg("/no/such/program")
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(127));
}

/// A socket's place, in a folder that goes with this.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("hh{name}{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("s")
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_engine_gets_the_environment_that_is_handed_over_and_no_other() {
    let place = Place::new("a");
    let server = UnixListener::bind(place.socket()).unwrap();
    let answers = std::thread::spawn(move || {
        let (mut asks, _) = server.accept().unwrap();
        let env = r#"{"PATH":"/usr/bin:/bin","MINE":"one\ntwo"}"#;
        asks.write_all(env.as_bytes()).unwrap();
    });
    let out = hold("env")
        .env_clear()
        .env("HOPPER_ENV_FROM", place.socket())
        // What names variables to keep is for a server of 0.1.0 alone.
        .envs([("HOPPER_ENV", "THEIRS"), ("THEIRS", "2"), ("TERM", "xterm")])
        .output()
        .unwrap();
    answers.join().unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    for wanted in ["PATH=/usr/bin:/bin\n", "MINE=one\ntwo\n", "TERM=xterm\n"] {
        assert!(out.contains(wanted), "{wanted} is missing:\n{out}");
    }
    for name in ["THEIRS=", "HOPPER_ENV"] {
        assert!(!out.contains(name), "{name} came through:\n{out}");
    }
}

#[test]
fn without_its_environment_no_engine_starts_and_the_terminal_says_what_to_do() {
    let place = Place::new("b");
    let refused = |what: &str| {
        let out = hold("echo it started")
            .env("HOPPER_ENV_FROM", place.socket())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1), "{what}");
        assert_eq!(String::from_utf8(out.stdout).unwrap(), "", "{what}");
        let said = String::from_utf8(out.stderr).unwrap();
        assert!(
            said.contains("the engine was not started"),
            "{what}: {said}"
        );
        assert!(said.contains("Restart this agent"), "{what}: {said}");
    };
    refused("there is no socket, as after it was used");
    let server = UnixListener::bind(place.socket()).unwrap();
    let answers = std::thread::spawn(move || {
        let (mut asks, _) = server.accept().unwrap();
        asks.write_all(br#"{"PATH":"/usr/b"#).unwrap();
    });
    refused("the server was killed while it answered");
    answers.join().unwrap();
    refused("nobody listens, as after a server was killed");
}

#[test]
fn what_0_1_0_gives_to_the_core_still_reaches_the_engine_and_nothing_else_does() {
    let out = hold("env")
        .env_clear()
        .envs([
            ("HOPPER_ENV", "PATH,MINE"),
            ("PATH", "/usr/bin:/bin"),
            ("MINE", "1"),
            ("THEIRS", "2"),
            ("TMUX", "3"),
            ("TERM", "xterm"),
            ("HC_TERMINAL_ID", "t1"),
        ])
        .output()
        .unwrap();
    let out = String::from_utf8(out.stdout).unwrap();
    let has = |name: &str| out.lines().any(|line| line.starts_with(name));
    for name in ["PATH=", "MINE=1", "TERM=xterm", "HC_TERMINAL_ID=t1"] {
        assert!(has(name), "{name} is missing:\n{out}");
    }
    for name in ["THEIRS=", "TMUX=", "HOPPER_ENV="] {
        assert!(!has(name), "{name} came through:\n{out}");
    }
}

#[test]
fn a_signal_reaches_the_engine_and_nothing_it_started_is_left() {
    // The engine ends in its own way when asked, and leaves a child that would go on. The child says its number itself:
    // until it runs a program of its own it has the engine's handler, which would take the signal and let it go on.
    let child = "sh -c 'echo $$; exec sleep 300'";
    let mut held = hold(&format!(
        "trap 'exit 7' TERM; {child} & while :; do sleep 0.05; done"
    ))
    .stdout(Stdio::piped())
    .spawn()
    .unwrap();
    let mut child = String::new();
    BufReader::new(held.stdout.take().unwrap())
        .read_line(&mut child)
        .unwrap();
    let sent = Command::new("kill")
        .args(["-TERM", &held.id().to_string()])
        .status()
        .unwrap();
    assert!(sent.success());
    assert_eq!(held.wait().unwrap().code(), Some(7));
    let gone = (0..100).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        // A dead process that nobody has waited for yet is `Z`.
        let ps = Command::new("ps")
            .args(["-o", "stat=", "-p", child.trim()])
            .output()
            .unwrap();
        let stat = String::from_utf8(ps.stdout).unwrap();
        stat.trim().is_empty() || stat.trim().starts_with('Z')
    });
    assert!(gone, "the engine's child is still running");
}
