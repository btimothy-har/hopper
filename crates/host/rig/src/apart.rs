//! The environment of a test's programs, and the one way to start them.
//!
//! Hopper, the core and the system's service manager all fall back to what the person has when a variable is missing,
//! and follow whatever they inherit. So they inherit nothing here, and everything that says where they look is worked out
//! from the test's own folder. What leads out of it is refused before a program starts. `make layout` sees to it that
//! no test starts one in another way.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

/// All that a test's programs have from the person who runs it. Linux adds `XDG_RUNTIME_DIR`, through which systemd is
/// reached.
const INHERITED: [&str; 1] = ["PATH"];
/// What the server listens on when nobody says a port, and so what the person's own one does.
const USUAL_PORT: u64 = 7430;
/// What goes by its name, since each machine has it somewhere else: git, the core and the system's service managers.
pub(crate) const BY_NAME: [&str; 4] = ["git", "herdr-core", "launchctl", "systemctl"];

#[derive(Debug, Clone)]
pub struct Apart {
    /// The test's own. The first is where its programs work.
    folders: Vec<PathBuf>,
    vars: BTreeMap<String, String>,
}

impl Apart {
    /// The first of the folders gets what belongs to a home, and should have a short path: a socket's may have 103 bytes
    /// on macOS. `home` is where Hopper keeps its files. `env` is laid over the rest. All of it has to be in the folders,
    /// and the places that it names are made.
    ///
    /// Panics when something leads out of them, or when one is not where tests have their folders.
    pub fn new(folders: &[&Path], home: &Path, env: &[(String, String)]) -> Self {
        let apart = Self::unmade(folders, home, env);
        for (name, place) in &apart.vars {
            if (is_place(name) && name != "HC_SOCKET") || name == "TMPDIR" {
                std::fs::create_dir_all(place).expect("a folder");
            }
        }
        apart
    }

    /// The same, checked in the same way, but nothing is made: for `Keeper::making`, whose script makes the home.
    #[allow(
        dead_code,
        reason = "crates/host's tests take this file too, and make their folders first"
    )]
    pub fn unmade(folders: &[&Path], home: &Path, env: &[(String, String)]) -> Self {
        for folder in folders {
            assert!(
                is_a_tests(folder),
                "a test's folder has to be in the folder for temporary files"
            );
        }
        let mut vars = BTreeMap::new();
        for name in INHERITED {
            vars.extend(std::env::var(name).map(|value| (name.to_owned(), value)));
        }
        for (name, sub) in [
            ("HOME", "h"),
            ("TMPDIR", "t"),
            ("XDG_STATE_HOME", "s"),
            ("XDG_CONFIG_HOME", "c"),
            ("XDG_DATA_HOME", "d"),
            ("XDG_CACHE_HOME", "e"),
            ("XDG_RUNTIME_DIR", "r"),
        ] {
            vars.insert(name.to_owned(), folders[0].join(sub).display().to_string());
        }
        vars.insert("SHELL".to_owned(), "/bin/sh".to_owned());
        vars.insert("HOPPER_HOME".to_owned(), home.display().to_string());
        vars.insert("HC_SESSION".to_owned(), "t".to_owned());
        vars.extend(env.iter().cloned());
        let folders = folders.iter().map(|&folder| folder.to_owned()).collect();
        Self { folders, vars }.checked()
    }

    /// For a test that needs the login service. On Linux that is reached in the person's own folder for sockets, where
    /// only its name keeps a core apart from theirs.
    pub fn with_services(self) -> Self {
        self.beside(std::env::var("XDG_RUNTIME_DIR").ok())
    }

    /// With the person's own folder for sockets, if there is one.
    pub(crate) fn beside(self, runtime: Option<String>) -> Self {
        let runtime = runtime.filter(|path| cfg!(target_os = "linux") && !path.is_empty());
        let Some(runtime) = runtime else { return self };
        let session = name(&self.folders[0]);
        self.with(&[("XDG_RUNTIME_DIR", &runtime), ("HC_SESSION", &session)])
    }

    /// The same with these variables. Panics when one of them leads out of the test's folders.
    pub fn with(mut self, vars: &[(&str, &str)]) -> Self {
        let owned = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
        self.vars.extend(vars.iter().map(owned));
        self.checked()
    }

    fn checked(mut self) -> Self {
        self.stand_in();
        if let Err(why) = check(&self.vars, &self.folders) {
            panic!("{why}");
        }
        self
    }

    /// Puts what stands in for programs of the system on the `PATH`, unless it is there.
    fn stand_in(&mut self) {
        // This file is also built into tests of crates/host, so the folder is looked for from above.
        let ours = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .map(|above| above.join("crates/host/rig/on-path"))
            .find(|folder| folder.is_dir())
            .expect("the folder of stand-ins");
        let ours = ours.display().to_string();
        let path = self.vars.entry("PATH".to_owned()).or_default();
        if !path.split(':').any(|folder| folder == ours) {
            *path = format!("{ours}:{path}");
        }
    }

    pub fn vars(&self) -> &BTreeMap<String, String> {
        &self.vars
    }

    /// It works in the first of the test's folders. What is neither one of the few that go by their name nor in the
    /// system's folders is Hopper.
    ///
    /// Panics at any other name, since that would start whatever the person has on their `PATH`.
    pub fn command(&self, program: impl AsRef<OsStr>) -> Program {
        let program = program.as_ref();
        let path = program.to_string_lossy();
        let goes_by_name = BY_NAME.contains(&path.as_ref());
        assert!(
            goes_by_name || path.contains('/'),
            "`{path}` could be the person's own, from their PATH. Give Hopper by its path, as `Rig` and `Home` do, \
             and a program of the system as /bin/… or /usr/bin/…"
        );
        let is_the_systems =
            ["/bin/", "/usr/bin/"].iter().any(|at| path.starts_with(at)) && !path.contains("/../");
        let mut command = Command::new(program);
        command.current_dir(&self.folders[0]);
        Program {
            command,
            is_hopper: !goes_by_name && !is_the_systems,
            apart: self.clone(),
        }
    }
}

/// A program of a test that has not started. It has no more of a [`Command`] than this, because that one could still lose
/// its environment, or get another one that nobody checked.
#[derive(Debug)]
pub struct Program {
    command: Command,
    is_hopper: bool,
    apart: Apart,
}

impl Program {
    pub fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Self {
        self.command.arg(arg);
        self
    }

    pub fn args(&mut self, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> &mut Self {
        self.command.args(args);
        self
    }

    /// Panics when it leads out of the test's folders.
    pub fn env(&mut self, name: &str, value: impl AsRef<str>) -> &mut Self {
        self.apart = self.apart.clone().with(&[(name, value.as_ref())]);
        self
    }

    pub fn current_dir(&mut self, folder: impl AsRef<Path>) -> &mut Self {
        self.command.current_dir(folder);
        self
    }

    pub fn stdin(&mut self, from: Stdio) -> &mut Self {
        self.command.stdin(from);
        self
    }

    pub fn stdout(&mut self, to: Stdio) -> &mut Self {
        self.command.stdout(to);
        self
    }

    pub fn stderr(&mut self, to: Stdio) -> &mut Self {
        self.command.stderr(to);
        self
    }

    /// In a process group of its own.
    pub fn alone(&mut self) -> &mut Self {
        self.command.process_group(0);
        self
    }

    /// This shell script, which has the program and its arguments as `$0` and `$@`.
    pub fn behind(&self, script: &str) -> Self {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]).arg(self.command.get_program());
        command.args(self.command.get_args());
        if let Some(folder) = self.command.get_current_dir() {
            command.current_dir(folder);
        }
        Self {
            command,
            is_hopper: self.is_hopper,
            apart: self.apart.clone(),
        }
    }

    /// Panics when Hopper's settings name no port, since a server would then take the person's.
    fn ready(&mut self) -> &mut Command {
        if self.is_hopper
            && let Err(why) = check_port(Path::new(&self.apart.vars["HOPPER_HOME"]))
        {
            panic!("{why}");
        }
        self.command.env_clear().envs(&self.apart.vars)
    }

    pub fn spawn(&mut self) -> std::io::Result<Child> {
        self.ready().spawn()
    }

    pub fn output(&mut self) -> std::io::Result<Output> {
        self.ready().output()
    }
}

/// Whether the core's program is there. It is asked in an empty environment, and starts nothing.
pub fn has_core_program() -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut asked = Command::new("herdr-core");
    asked.arg("--version").env_clear().env("PATH", path);
    asked.env("HOME", "/nonexistent");
    asked.output().is_ok_and(|out| out.status.success())
}

/// Whether tests may have this folder: it is below the one for temporary files.
fn is_a_tests(folder: &Path) -> bool {
    let (folder, all) = (real(folder), real(&std::env::temp_dir()));
    let both = folder.zip(all);
    both.is_some_and(|(folder, all)| folder != all && folder.starts_with(all))
}

/// Whether a variable says where Hopper, the core or an engine keeps something.
fn is_place(name: &str) -> bool {
    let places = ["HOME", "HOPPER_HOME", "HC_SOCKET", "XDG_RUNTIME_DIR"];
    places.contains(&name) || (name.starts_with("XDG_") && name.ends_with("_HOME"))
}

fn name(folder: &Path) -> String {
    let name = folder.file_name().expect("a name");
    name.to_string_lossy().into_owned()
}

/// Where this really is, also when the last part of it is not there yet.
fn real(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return None;
    }
    path.ancestors().find_map(|above| {
        let rest = path.strip_prefix(above).ok()?;
        Some(above.canonicalize().ok()?.join(rest))
    })
}

/// Whether programs with these variables stay in these folders. The error says what to do.
pub fn check(vars: &BTreeMap<String, String>, folders: &[PathBuf]) -> Result<(), String> {
    const HOW: &str = "Take the environment from `Apart` in crates/host/rig/src/apart.rs, and lay only \
         folders of the test's own over it";
    let refuse = |what: String| {
        Err(format!(
            "this test could reach what is the person's: {what}. {HOW}"
        ))
    };
    let get = |name: &str| vars.get(name).filter(|value| !value.is_empty());
    let folders: Vec<_> = folders.iter().filter_map(|folder| real(folder)).collect();
    let is_own = |path: &str| {
        real(Path::new(path)).is_some_and(|path| folders.iter().any(|own| path.starts_with(own)))
    };
    for name in [
        "HOPPER_HOME",
        "HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
        "HC_SESSION",
        "SHELL",
    ] {
        if get(name).is_none() {
            return refuse(format!("{name} is missing"));
        }
    }
    let session = &vars["HC_SESSION"];
    if session == "default" || session.contains('/') {
        return refuse("HC_SESSION is not a name of the test's own".to_owned());
    }
    // Only there for systemd, and then the core's name has to do what the folder does otherwise.
    let has_own_name = folders
        .first()
        .is_some_and(|own| session.starts_with(&name(own)));
    let may_share = cfg!(target_os = "linux") && has_own_name;
    for (name, value) in vars {
        let is_shared = name == "XDG_RUNTIME_DIR" && may_share;
        if is_place(name) && !is_shared && !is_own(value) {
            return refuse(format!("{name} is outside of the test's folders"));
        }
        if name.starts_with("HC_") && !["HC_SESSION", "HC_SOCKET"].contains(&name.as_str()) {
            return refuse(format!("{name} is about a terminal that is not the test's"));
        }
    }
    Ok(())
}

/// Settings that cannot be read are fine: the server says so and does not start.
pub fn check_port(home: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(home.join("config/settings.json"));
    let settings = text.map(|text| serde_json::from_str::<serde_json::Value>(&text));
    let port = match &settings {
        Ok(Ok(settings)) => settings["port"].as_u64(),
        Ok(Err(_)) => return Ok(()),
        Err(_) => None,
    };
    match port {
        Some(port) if port != USUAL_PORT => Ok(()),
        _ => Err(format!(
            "this test's server could take port {USUAL_PORT}, which is the person's: write another \"port\" into \
             config/settings.json in its HOPPER_HOME first, or 0 for any"
        )),
    }
}
