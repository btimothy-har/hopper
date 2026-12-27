//! What ends a test's core and login service when the test cannot. `keeper.sh` says how.

use crate::apart::{Apart, Program};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Output, Stdio};

pub struct Keeper {
    tells: ChildStdin,
    says: BufReader<ChildStdout>,
}

impl Keeper {
    /// Starts the core that `apart` is about. The folders go at the end, except for those that somebody else `keeps`.
    pub fn start(apart: &Apart, folders: &[&Path], keeps: &[&Path]) -> Self {
        Self::with(apart, ["keeper", "herdr-core"], folders, keeps)
    }

    /// For a test that has no core, but may install Hopper as a login service. The folders go at the end.
    #[allow(
        dead_code,
        reason = "crates/host's tests take this file too, and each has a core"
    )]
    pub fn without_core(apart: &Apart, folders: &[&Path]) -> Self {
        Self::with(apart, ["keeper", ""], folders, &[])
    }

    /// `called` is the script's own name, and then the core it is to keep.
    fn with(apart: &Apart, called: [&str; 2], folders: &[&Path], keeps: &[&Path]) -> Self {
        let mut script = apart
            .command("/bin/sh")
            .args(["-c", include_str!("../keeper.sh")])
            .args(called)
            .args(folders)
            .arg("--")
            .args(keeps)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .alone()
            .spawn()
            .expect("start the keeper");
        let mut keeper = Self {
            tells: script.stdin.take().expect("its input"),
            says: BufReader::new(script.stdout.take().expect("its output")),
        };
        // It goes on in the background.
        assert!(
            script.wait().expect("wait").success(),
            "the keeper refused, and said why"
        );
        assert!(keeper.says("ready"), "the keeper did not get ready");
        keeper
    }

    fn says(&mut self, word: &str) -> bool {
        let mut line = String::new();
        self.says.read_line(&mut line).is_ok() && line.trim_end() == word
    }

    /// Has it end this server too.
    #[allow(dead_code, reason = "not every test with a core has a server")]
    pub fn minds(&self, server: u32) {
        writeln!(&self.tells, "server {server}").expect("tell the keeper");
    }

    /// Runs a command of Hopper to its end. It starts only once the keeper knows of it, which then waits for it.
    #[allow(dead_code, reason = "not every test with a core runs one")]
    pub fn runs(&self, program: &Program) -> Output {
        let mut waits = program.behind("read -r _ && exec \"$0\" \"$@\" </dev/null");
        waits.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = waits.stderr(Stdio::piped()).spawn().expect("run hopper");
        writeln!(&self.tells, "program {}", child.id()).expect("tell the keeper");
        let mut go = child.stdin.take().expect("its input");
        go.write_all(b"go\n").expect("start it");
        let out = child.wait_with_output().expect("wait for hopper");
        writeln!(&self.tells, "program").expect("tell the keeper");
        out
    }

    /// Stops the core, removes the folders, and says whether the core stopped. The test has ended its servers.
    pub fn finish(&mut self) -> bool {
        self.tells.write_all(b"done\n").is_ok() && self.says("stopped")
    }
}
