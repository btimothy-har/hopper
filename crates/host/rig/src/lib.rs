//! The built server on a machine of its own: a private `herdr-core` that nobody is attached to, a home and a
//! repository, all in folders of their own. The core that a person runs is never touched.
//!
//! An engine's crate writes a function that sets it up and names it in [`server_tests!`], which has every test that all
//! engines share.

mod apart;
#[cfg(test)]
mod apart_tests;
mod by_hand;
mod checked;
mod comes_back;
mod guards;
mod keeper;
#[cfg(test)]
mod killed;
mod off_the_disk;
mod own_folders;
#[cfg(test)]
mod passing_tests;
mod phase_2;
mod phase_3;
mod port;
#[cfg(test)]
mod port_tests;
mod search;
mod server;
mod two_engines;
mod upgrade;

pub use apart::{Apart, Program};
pub use by_hand::{by_hand, in_a_workspace, leaves_the_mode};
pub use checked::a_step_is_checked;
pub use comes_back::comes_back;
pub use guards::guards;
pub use keeper::Keeper;
pub use off_the_disk::off_the_disk;
pub use own_folders::own_folders;
pub use phase_2::phase_2;
pub use phase_3::{AfterStop, phase_3};
use port::Port;
pub use server::{Agent, Answer, Server};
pub use two_engines::two_engines;
pub use upgrade::upgrade;

use hopper_fake_engine::real::is_required;
use serde_json::json;
use std::any::Any;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// For anything that is meant to happen. Generous, since a busy machine is slow and a failure is rare.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// What to ask cargo for: `--bin hopper`, or the example with the fake engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Binary {
    AsItShips,
    WithTheFake,
}

/// Makes a test of everything that an engine has to do in the built server. The function answers with a [`Rig`] and
/// whatever else its engine's tests want, or with `None` where the engine or Herdr's core is missing. The second argument is the
/// engine's [`AfterStop`].
#[macro_export]
macro_rules! server_tests {
    ($rig:path, $after_stop:expr) => {
        $crate::server_tests!($rig:
            five_agents_outlive_the_server_and_lose_nothing: $crate::phase_2,
            a_core_that_is_gone_is_started_and_the_agent_goes_on: $crate::comes_back,
            every_post_arrives_once_and_a_stopped_agent_goes_on:
                |rig: &$crate::Rig| $crate::phase_3(rig, $after_stop),
            a_step_is_checked_inside_its_call:
                |rig: &$crate::Rig| $crate::a_step_is_checked(rig, $after_stop),
            an_upgrade_leaves_the_agents_working: $crate::upgrade,
            a_person_works_from_a_terminal: $crate::by_hand,
            a_workspace_shows_a_foreman_with_its_operators: $crate::in_a_workspace,
            agents_write_only_where_they_may: $crate::guards,
            checkouts_go_where_the_person_wants_them_with_what_they_named: $crate::own_folders,
        );
    };
    ($rig:path: $($name:ident: $test:expr),+ $(,)?) => {
        $(#[test]
        fn $name() {
            if let Some((rig, _)) = $rig() {
                ($test)(&rig);
            }
        })+
    };
}

/// `target/debug` or `target/release`. How deep a test's own program lies below it differs between versions of cargo.
fn profile_folder() -> PathBuf {
    let own = std::env::current_exe().expect("this test's path");
    let name = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let mut above = own.ancestors();
    let found = above.find(|folder| folder.file_name().is_some_and(|its| its == name));
    found.expect("the profile's folder").to_owned()
}

impl Binary {
    /// Built once for all tests of a process. Cargo puts the file there anew each time, and a test that starts it just
    /// then would find none.
    fn path(self) -> PathBuf {
        static BUILT: Mutex<BTreeMap<Binary, PathBuf>> = Mutex::new(BTreeMap::new());
        let mut built = BUILT.lock().expect("no build failed");
        built.entry(self).or_insert_with(|| self.build()).clone()
    }

    /// Names one that is there already, so that it is not built. For the program as it ships that may be a release.
    fn ready(self) -> &'static str {
        match self {
            Self::AsItShips => "HOPPER_TEST_BINARY",
            Self::WithTheFake => "HOPPER_TEST_WITH_FAKE",
        }
    }

    /// Builds it, since cargo builds no binary of another crate for a test, and answers with its path.
    fn build(self) -> PathBuf {
        if let Some(ready) = std::env::var_os(self.ready()) {
            return ready.into();
        }
        let profile = profile_folder();
        let (what, path): (&[&str], _) = match self {
            Self::AsItShips => (&["--bin", "hopper"], "hopper"),
            Self::WithTheFake => (&["--examples"], "examples/fake-hopper"),
        };
        let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
        cargo
            .args(["build", "--quiet", "--locked", "-p", "hopper"])
            .args(what)
            .arg("--target-dir")
            .arg(profile.parent().expect("the target folder"));
        if !cfg!(debug_assertions) {
            cargo.arg("--release");
        }
        assert!(cargo.status().expect("run cargo").success());
        profile.join(path)
    }
}

/// The folder below the one for temporary files that this is in. Panics when it is somewhere else, since that is no
/// folder of a test.
fn temporary_folder_of(path: &Path) -> PathBuf {
    let all = std::env::temp_dir().canonicalize().expect("a real path");
    let first = path
        .strip_prefix(&all)
        .ok()
        .and_then(|rest| rest.components().next());
    let first = first.expect("give an engine a home below the folder for temporary files");
    all.join(first)
}

/// Whether the core is installed. `HOPPER_REQUIRE_CORE=1` makes a no a failure.
fn has_core() -> bool {
    let found = apart::has_core_program();
    assert!(
        found || !is_required("HOPPER_REQUIRE_CORE"),
        "a core is required and there is no herdr-core"
    );
    if !found {
        eprintln!("skipped: herdr-core is not installed");
    }
    found
}

/// Everything one run needs. Dropping it stops the core and removes the folders, and so does the end of the test's own
/// process.
pub struct Rig {
    /// Short and temporary, for the core and for whatever a test needs.
    pub folder: PathBuf,
    /// Where Hopper keeps its files.
    home: PathBuf,
    /// The worksite that the agents work in.
    pub repository: PathBuf,
    env: Apart,
    program: PathBuf,
    keeper: Keeper,
    /// The server's. A field, so that the claim outlives the server, which `drop` sees the end of.
    _port: Port,
    /// Programs that an engine starts and ends as it sees fit, by name.
    passing: &'static [&'static str],
    /// Fields go after `drop`, and so after the core. In which order a test lets go of its own does not matter.
    _keep: Arc<dyn Any + Send + Sync>,
}

impl Rig {
    /// `None` where the core is not installed. `HOPPER_REQUIRE_CORE=1` makes that a failure instead.
    ///
    /// The settings name `engine` for every role, so that no test runs on whichever is the default.
    /// `env` is laid over a home of the rig's own, for an engine that needs one with its settings in it. `keep` is
    /// whatever has to outlive the core, such as the folder with that home.
    pub fn new(
        binary: Binary,
        engine: &str,
        env: &[(String, String)],
        keep: Arc<dyn Any + Send + Sync>,
    ) -> Option<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        if !has_core() {
            return None;
        }
        let program = binary.path();
        // Short, because a socket's path may have 103 bytes on macOS.
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("hr{}-{n}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let folder = folder.canonicalize().expect("a real path");
        // A session keeps the address it was started with, so the server has to come back on the same one.
        let port = Port::claim();
        let engines = json!({"foreman": engine, "operator": engine, "checker": engine});
        let settings = json!({"port": port.number(), "engines": engines}).to_string();
        // Not in a temporary folder, where every agent may write.
        let lasting = profile_folder()
            .with_file_name("tmp")
            .join(folder.file_name().expect("a name"));
        let [home, repository] = ["home", "repository"].map(|name| {
            let path = lasting.join(name);
            std::fs::create_dir_all(&path).expect("a folder");
            path.canonicalize().expect("a real path")
        });
        std::fs::create_dir_all(home.join("config")).expect("a folder");
        std::fs::write(home.join("config/settings.json"), settings).expect("settings");
        // An engine's home is in a folder of its own.
        let engines: Vec<_> = env
            .iter()
            .filter(|(name, _)| name == "HOME")
            .map(|(_, home)| temporary_folder_of(Path::new(home)))
            .collect();
        let both = home.parent().expect("the folder of both");
        let mut folders = vec![folder.as_path(), both];
        folders.extend(engines.iter().map(PathBuf::as_path));
        let env = Apart::new(&folders, &home, env).with_services();
        // The files of a login shell may set `PATH` afresh, and the server starts the core with what that shell knows.
        let login = Path::new(&env.vars()["HOME"]);
        let profile = login.join(".profile");
        std::fs::write(profile, format!("PATH='{}'\n", env.vars()["PATH"])).expect("a file");
        let keeper = Keeper::start(&env, &folders[..2], &folders[2..]);
        let rig = Self {
            folder,
            home,
            repository,
            env,
            program,
            keeper,
            _port: port,
            passing: &[],
            _keep: keep,
        };
        rig.git(&rig.repository, &["init", "-q", "-b", "main"]);
        std::fs::write(rig.repository.join("a.txt"), "one\n").expect("a file");
        rig.git(&rig.repository, &["add", "-A"]);
        rig.git(&rig.repository, &["commit", "-q", "-m", "first"]);
        Some(rig)
    }

    /// For an engine that starts and ends programs of these names as it sees fit, whatever its agent does. No test
    /// expects one of them to stay or to be gone while its agent runs. One that ends with its agent still has to.
    pub fn comes_and_goes(mut self, names: &'static [&'static str]) -> Self {
        self.passing = names;
        self
    }

    /// What works in this folder, from one look.
    fn programs(&self, folder: &Path) -> Programs {
        Programs::of(folder, self.passing)
    }

    /// The same, once none that stays came or went for a moment. A git of the agent or of the server is soon gone.
    fn lasting_programs(&self, folder: &Path) -> Programs {
        lasting(folder, self.passing)
    }

    /// Changes what the person has set. The server reads that when it starts.
    fn set(&self, name: &str, value: &serde_json::Value) {
        let file = self.home.join("config/settings.json");
        let text = std::fs::read_to_string(&file).expect("settings");
        let mut all: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        all[name] = value.clone();
        std::fs::write(file, all.to_string()).expect("settings");
    }

    /// The foreman's own checkout, while there is one floor.
    fn floor_folder(&self) -> Option<PathBuf> {
        let name = self.repository.file_name().expect("a name");
        let copies = std::fs::read_dir(self.home.join("state/copies").join(name)).ok()?;
        let paths = copies.map(|entry| entry.expect("one").path());
        let is_a_floors = |path: &PathBuf| {
            let name = path.file_name().expect("a name").to_string_lossy();
            name.starts_with("floor-") && path.is_dir()
        };
        let found: Vec<_> = paths.filter(is_a_floors).collect();
        assert!(
            found.len() < 2,
            "one floor and more than one checkout: {found:?}"
        );
        found.into_iter().next()
    }

    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Program {
        self.env.command(program)
    }

    fn core(&self, what: &str) -> serde_json::Value {
        let out = self
            .command("herdr-core")
            .args(["server", what, "--json"])
            .output();
        let out = out.expect("run the core");
        assert!(out.status.success(), "server {what}: {out:?}");
        serde_json::from_slice(&out.stdout).expect("JSON")
    }

    pub fn git(&self, folder: &Path, args: &[&str]) -> String {
        let out = self
            .command("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.net"])
            .args(args)
            .current_dir(folder)
            .output()
            .expect("run git");
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8(out.stdout).expect("text")
    }

    /// Types a line at the terminal of this name, as somebody who is attached to it would.
    fn types_to(&self, name: &str, line: &str) {
        let out = self
            .command("herdr-core")
            .args(["send", name, line])
            .output();
        let out = out.expect("run the core");
        assert!(out.status.success(), "send to {name}: {out:?}");
    }

    pub fn serve(&self) -> Server {
        let command = self.command(&self.program);
        Server::start(command, &self.home, |pid| self.keeper.minds(pid))
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let stopped = self.keeper.finish();
        if !std::thread::panicking() {
            assert!(stopped, "the core did not stop");
        }
    }
}

/// Looks until there is an answer.
pub fn until<T>(what: &str, look: impl FnMut() -> Option<T>) -> T {
    until_or(what, look, String::new)
}

/// The same, with something to say about it when it never comes.
fn until_or<T>(what: &str, mut look: impl FnMut() -> Option<T>, explain: impl Fn() -> String) -> T {
    let end = Instant::now() + PATIENCE;
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < end, "{what} never came\n{}", explain());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The programs that work in this very folder, by process id.
pub fn programs_in(folder: &Path) -> Vec<u32> {
    Programs::of(folder, &[]).all
}

/// The programs in a folder, by process id and in order.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Programs {
    /// Every one, which is what to end.
    all: Vec<u32>,
    /// Those that run until somebody ends them, which is what to expect to find again.
    staying: Vec<u32>,
}

impl Programs {
    /// Each name comes with the same look as its program, since one that has ended since could not be asked for it.
    fn of(folder: &Path, passing: &[&str]) -> Self {
        let mut found = named_programs_in(folder);
        found.sort_unstable();
        let stays =
            |name: &Option<String>| name.as_deref().is_some_and(|name| !passing.contains(&name));
        Self {
            all: found.iter().map(|(pid, _)| *pid).collect(),
            staying: found
                .iter()
                .filter(|(_, name)| stays(name))
                .map(|(pid, _)| *pid)
                .collect(),
        }
    }
}

/// Without a name where one ended while it was looked at.
fn named_programs_in(folder: &Path) -> Vec<(u32, Option<String>)> {
    let mut found = Vec::new();
    if cfg!(target_os = "linux") {
        for entry in std::fs::read_dir("/proc").expect("/proc").flatten() {
            let pid = entry.file_name().to_string_lossy().parse();
            let cwd = std::fs::read_link(entry.path().join("cwd"));
            if let (Ok(pid), Ok(cwd)) = (pid, cwd)
                && cwd == folder
            {
                let name = std::fs::read_to_string(entry.path().join("comm"));
                found.push((pid, name.ok().map(|name| name.trim_end().to_owned())));
            }
        }
    } else {
        // It exits with 1 whenever it could not look at something. Without `+c 0` it cuts names short.
        let out = Command::new("lsof")
            .args(["-w", "+c", "0", "-d", "cwd", "-Fpcn"])
            .output();
        let out = out.expect("run lsof");
        let (mut pid, mut name) = (0, None);
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some(number) = line.strip_prefix('p') {
                (pid, name) = (number.parse().expect("a process id"), None);
            } else if let Some(command) = line.strip_prefix('c') {
                name = Some(command.to_owned());
            } else if line
                .strip_prefix('n')
                .is_some_and(|cwd| Path::new(cwd) == folder)
            {
                found.push((pid, name.clone()));
            }
        }
    }
    found
}

/// Looks until what stays is the same twice in a row.
fn lasting(folder: &Path, passing: &[&str]) -> Programs {
    let mut before = Programs::of(folder, passing).staying;
    until("programs that stay", || {
        std::thread::sleep(Duration::from_millis(500));
        let now = Programs::of(folder, passing);
        let is_same = now.staying == before;
        before.clone_from(&now.staying);
        is_same.then_some(now)
    })
}

/// Panics unless each id can be of a process of the test's own. `kill` takes 0 for the group of the test itself, 1 is
/// the machine's first process, and an id that is too large for the system reads as a negative one, such as -1 for all.
fn refuse_others(pids: &[u32]) {
    assert!(
        pids.iter()
            .all(|&pid| i32::try_from(pid).is_ok_and(|pid| pid > 1)),
        "{pids:?} has an id that is not of a process of the test's own: give ones of programs the test started"
    );
}

/// These processes and all that they started, with everything that those started. Refuses 0 and 1: from either, the walk
/// goes over the whole machine, and what it lists gets killed.
pub fn with_descendants(mut pids: Vec<u32>) -> Vec<u32> {
    refuse_others(&pids);
    let out = Command::new("ps").args(["-axo", "pid=,ppid="]).output();
    let out = String::from_utf8(out.expect("run ps").stdout).expect("text");
    let all: Vec<(u32, u32)> = out
        .lines()
        .map(|line| {
            let mut ids = line.split_whitespace().map(|id| id.parse().expect("an id"));
            (ids.next().expect("a pid"), ids.next().expect("a parent"))
        })
        .collect();
    let mut next = 0;
    while let Some(&parent) = pids.get(next) {
        let children = all.iter().filter(|(_, its)| *its == parent);
        pids.extend(children.map(|(pid, _)| pid));
        next += 1;
    }
    pids
}

/// Whether it still runs. One that has ended and was not waited for does not.
pub fn is_running(pid: u32) -> bool {
    let out = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("run ps");
    out.status.success() && !out.stdout.starts_with(b"Z")
}

/// As a crash would, or somebody else's `kill -9`. One that ended by itself meanwhile, such as a git of the server, is
/// as gone as it should be.
pub fn kill(pids: &[u32]) {
    kill_by(pids, |name, pid| {
        let mut kill = Command::new("kill");
        kill.args([name, &pid.to_string()]).stderr(Stdio::null());
        kill.status().expect("run kill").success()
    });
}

/// [`kill`], with what sends a signal and says whether it could: a test of what is refused must send none.
fn kill_by(pids: &[u32], mut signal: impl FnMut(&str, u32) -> bool) {
    assert!(!pids.is_empty(), "nothing to kill");
    // All of them first, so that nothing is signalled when one is refused.
    refuse_others(pids);
    for &pid in pids {
        assert!(
            signal("-9", pid) || !signal("-0", pid),
            "{pid} was not killed"
        );
    }
}
