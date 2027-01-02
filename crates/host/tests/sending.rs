//! What the command of a text gets, and that it goes with the server that runs it.
//!
//! In a file of its own, as the one about a killed server is: this starts a server itself, beside the runner.

use hopper_domain::outbox::Outcome;
use hopper_host::PrivateFolder;
use hopper_host::run::send;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const FOLDER: &str = "HOPPER_TEST_FOLDER";
/// What an agent has in its environment because Hopper put it there.
const OF_AN_AGENT: [&str; 8] = [
    "HOPPER_SERVER",
    "HOPPER_KEY",
    "HOPPER_PROMPT",
    "HOPPER_SUBAGENT_MODEL",
    "HOPPER_ENV_FROM",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_KEY_0",
    "GIT_CONFIG_VALUE_0",
];

/// With the folder of the test, where its commands write.
fn env(folder: &Path) -> Vec<(String, String)> {
    let to = folder.display().to_string();
    let env = [
        ("PATH", "/usr/bin:/bin"),
        ("THEIRS", "one\ntwo=2"),
        ("TO", &to),
    ];
    env.map(|(name, value)| (name.to_owned(), value.to_owned()))
        .to_vec()
}

fn sent() -> Outcome {
    let said = String::new();
    Outcome::Ended { code: 0, said }
}

/// Ends with the test, also when that fails, and its leashes then end what it started.
struct Server(Child);

impl Server {
    /// Runs one test of this file as a program of its own, with the environment of an agent.
    fn start(test: &str, folder: &Path) -> Self {
        let mut cmd = Command::new(std::env::current_exe().expect("this test"));
        cmd.args(["--exact", test]).env(FOLDER, folder);
        cmd.envs(OF_AN_AGENT.map(|name| (name, "of an agent")));
        Self(cmd.stdout(Stdio::null()).spawn().expect("start it"))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn until(what: &str, mut look: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !look() {
        assert!(Instant::now() < end, "{what} never came");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_text_arrives_byte_for_byte_in_an_empty_folder_that_goes_afterwards() {
    let temporary = PrivateFolder::new().expect("a folder");
    let at = temporary.path();
    let script = "set -eu\nls -A > \"$TO/listed\"\npwd > \"$TO/where\"\ntouch left\n\
                  if (: < /dev/tty); then exit 9; fi 2> /dev/null\ncat > \"$TO/got\"";
    // More than a pipe holds, with what a shell or a reader of lines would change.
    let long = "a line\n".repeat(40_000);
    for text in [
        "",
        "no end of a line",
        " \"$HOME\" `id` \\n %s\té 🦆\n\n",
        &long,
    ] {
        assert_eq!(send(script, text, &env(at)), sent());
        assert!(fs::read(at.join("got")).expect("the text") == text.as_bytes());
        assert_eq!(fs::read_to_string(at.join("listed")).expect("a list"), "");
        let folder = fs::read_to_string(at.join("where")).expect("a path");
        assert!(!Path::new(folder.trim_end()).exists(), "{folder}");
    }
}

/// Only does something when a test below starts it, as the server.
#[test]
fn the_one_that_sends() {
    let Some(folder) = std::env::var_os(FOLDER) else {
        return;
    };
    let folder = Path::new(&folder);
    let command = fs::read_to_string(folder.join("command")).expect("a command");
    send(&command, "", &env(folder));
}

#[test]
fn nothing_that_hopper_adds_for_an_agent_is_in_its_environment() {
    let temporary = PrivateFolder::new().expect("a folder");
    let at = temporary.path();
    temporary
        .write("command", "env > \"$TO/env\"")
        .expect("write");
    let mut server = Server::start("the_one_that_sends", at);
    assert!(server.0.wait().expect("wait").success());
    let env = fs::read_to_string(at.join("env")).expect("what it had");
    assert!(env.contains("THEIRS=one\ntwo=2\n"), "{env}");
    let has = |name: &&str| {
        env.lines()
            .any(|line| line.starts_with(&format!("{name}=")))
    };
    let found: Vec<_> = OF_AN_AGENT.iter().filter(|name| has(name)).collect();
    assert_eq!(found, Vec::<&&str>::new());
    assert!(!env.contains("of an agent") && !has(&FOLDER), "{env}");
}

#[test]
fn a_killed_server_takes_the_command_along() {
    let temporary = PrivateFolder::new().expect("a folder");
    let at = temporary.path();
    // Both end by themselves after a while, so that a failure here leaves nothing behind.
    let command = "sleep 40 & echo $! > \"$TO/child\"; echo $$ > \"$TO/leader\"; wait";
    temporary.write("command", command).expect("write");
    let mut server = Server::start("the_one_that_sends", at);
    let read = |name: &str| fs::read_to_string(at.join(name)).unwrap_or_default();
    until("both", || {
        read("leader").ends_with('\n') && read("child").ends_with('\n')
    });
    let runs = |pid: &str| {
        let out = Command::new("ps")
            .args(["-o", "pid=,stat=", "-p", pid.trim()])
            .output();
        let line = String::from_utf8(out.expect("run ps").stdout).expect("text");
        let mut words = line.split_whitespace();
        words.next().is_some() && !words.next().is_some_and(|stat| stat.starts_with('Z'))
    };
    let pids = [read("leader"), read("child")];
    assert!(pids.iter().all(|pid| runs(pid)));
    server.0.kill().expect("kill");
    server.0.wait().expect("wait");
    until("the end of both", || !pids.iter().any(|pid| runs(pid)));
}
