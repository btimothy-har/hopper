//! What ends a test's core and login service when the test cannot. `keeper.sh` says how.

use crate::apart::{Apart, Program};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Output, Stdio};

/// Has the script, which is `$0` here, make the home and then keep it. It waits until the shell that the test started is
/// gone: only then does no kill of the test reach it, and so there is no moment in which one leaves the folder.
const MAKES: &str = r#"
script=$0
exec 3<&0
{
  while kill -s 0 $$ 2>/dev/null; do sleep 0.01; done
  mkdir -p "$HOPPER_HOME" "$XDG_STATE_HOME" "$XDG_RUNTIME_DIR" &&
    exec /bin/sh -c "$script" keeper "" "$HOPPER_HOME" <&3 3<&-
} <&3 &
"#;

pub struct Keeper {
    tells: ChildStdin,
    says: BufReader<ChildStdout>,
}

impl Keeper {
    /// Starts the core that `apart` is about. The folders go at the end, except for those that somebody else `keeps`.
    pub fn start(apart: &Apart, folders: &[&Path], keeps: &[&Path]) -> Self {
        let mut shell = apart.command("/bin/sh");
        shell
            .args(["-c", include_str!("../keeper.sh"), "keeper", "herdr-core"])
            .args(folders)
            .arg("--")
            .args(keeps);
        Self::ready(&mut shell)
    }

    /// For a test that has no core, but may install Hopper as a login service. `home` is not there yet: it is made
    /// here, and goes at the end. `apart` is about it, and from [`Apart::unmade`].
    #[allow(
        dead_code,
        reason = "crates/host's tests take this file too, and each has a core"
    )]
    pub fn making(apart: &Apart, home: &Path) -> Self {
        let mut shell = apart.command("/bin/sh");
        shell
            .args(["-c", MAKES, include_str!("../keeper.sh")])
            .current_dir("/");
        let keeper = Self::ready(&mut shell);
        assert!(home.is_dir(), "the keeper did not make the home");
        keeper
    }

    fn ready(shell: &mut Program) -> Self {
        let mut script = shell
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
