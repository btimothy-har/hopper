//! Each of these fails when its guard is gone. The core is a stand-in, so that nothing here can reach a real one.

use crate::apart::{Apart, BY_NAME, check, check_port};
use crate::temporary_folder_of;
use std::collections::BTreeMap;
use std::io::Read;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::os::unix::process::CommandExt;
use std::panic::catch_unwind;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("ha{}-{n}", std::process::id()));
        for sub in ["own/home/config", "theirs"] {
            std::fs::create_dir_all(path.join(sub)).expect("a folder");
        }
        symlink(path.join("theirs"), path.join("own/link")).expect("a link");
        Self(path)
    }

    fn path(&self, sub: &str) -> String {
        self.0.join(sub).display().to_string()
    }

    fn apart(&self) -> Apart {
        let own = self.0.join("own");
        Apart::new(&[&own], &own.join("home"), &[])
    }

    /// What would lead a program to the person's: a variable, and its value if it has one.
    fn ways_out(&self) -> Vec<(&'static str, Option<String>)> {
        let mut all: Vec<_> = [None, Some(""), Some("default"), Some("../default")]
            .map(|session| ("HC_SESSION", session.map(str::to_owned)))
            .into();
        for name in ["HOME", "XDG_STATE_HOME", "XDG_RUNTIME_DIR", "HOPPER_HOME"] {
            all.extend([(name, None), (name, Some(String::new()))]);
            for sub in [
                "theirs",
                "own/link",
                "own/../theirs",
                "own/gone/../../theirs",
            ] {
                all.push((name, Some(self.path(sub))));
            }
        }
        all
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_program_inherits_only_what_is_written_down() {
    let folder = Folder::new();
    let out = folder.apart().command("/usr/bin/env").output();
    let out = String::from_utf8(out.expect("run env").stdout).expect("text");
    let names: Vec<_> = out
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let known = [
        "HC_SESSION",
        "HOME",
        "HOPPER_HOME",
        "PATH",
        "SHELL",
        "TMPDIR",
        "XDG_CACHE_HOME",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_RUNTIME_DIR",
        "XDG_STATE_HOME",
    ];
    // Every test has more than these from cargo, so this would see an environment that is passed on.
    assert!(std::env::vars_os().any(|(name, _)| !known.iter().any(|one| name == *one)));
    for (name, value) in names {
        // macOS adds it to every program.
        if name == "__CF_USER_TEXT_ENCODING" {
            continue;
        }
        assert!(known.contains(&name), "{name} was inherited");
        let is_place = !["HC_SESSION", "PATH", "SHELL"].contains(&name);
        assert!(
            !is_place || value.starts_with(&folder.path("own")),
            "{name}={value:?}"
        );
    }
}

#[test]
fn an_environment_that_leads_to_the_person_is_refused() {
    let folder = Folder::new();
    let own = [folder.0.join("own")];
    let good = folder.apart().vars().clone();
    assert_eq!(check(&good, &own), Ok(()));
    let more = [
        ("SHELL", None),
        ("SHELL", Some(String::new())),
        ("HC_SOCKET", Some(folder.path("theirs/core.sock"))),
        ("HC_TERMINAL_SOCKET", Some(folder.path("own/core.sock"))),
        ("HC_TERMINAL_ID", Some("one".to_owned())),
        ("XDG_CONFIG_HOME", Some(folder.path("theirs"))),
    ];
    for (name, value) in folder.ways_out().into_iter().chain(more) {
        let vars = with(&good, name, value.clone());
        let why = check(&vars, &own).expect_err(&format!("{name}={value:?}"));
        assert!(
            why.contains(name) && why.contains("Take the environment from"),
            "{why}"
        );
    }
}

#[test]
#[should_panic(expected = "this test could reach what is the person's: HOME")]
fn no_program_can_be_started_in_a_home_that_is_not_the_tests() {
    let folder = Folder::new();
    let _ = folder.apart().with(&[("HOME", &folder.path("theirs"))]);
}

/// The keeper refuses a folder that is not there, and an engine may name one that it would make itself.
#[test]
fn the_places_that_an_engine_names_are_made_when_they_are_the_tests() {
    let folder = Folder::new();
    let own = folder.0.join("own");
    let state = |sub: &str| [("XDG_STATE_HOME".to_owned(), folder.path(sub))];
    let _ = Apart::new(&[&own], &own.join("home"), &state("own/engine/state"));
    assert!(own.join("engine/state").is_dir());
    let refused =
        std::panic::catch_unwind(|| Apart::new(&[&own], &own.join("home"), &state("theirs/state")));
    assert!(refused.is_err() && !folder.0.join("theirs/state").exists());
}

/// A machine without systemd may have the variable all the same.
#[test]
fn an_empty_folder_for_sockets_is_none() {
    let folder = Folder::new();
    let own = folder.apart();
    for runtime in [None, Some(String::new())] {
        assert_eq!(own.clone().beside(runtime).vars(), own.vars());
    }
    let shared = own.beside(Some(folder.path("theirs")));
    let is_shared = shared.vars()["XDG_RUNTIME_DIR"] == folder.path("theirs");
    assert_eq!(is_shared, cfg!(target_os = "linux"));
}

/// Linux has the person's own folder for sockets there, because systemd needs it.
#[test]
fn a_core_beside_the_persons_has_a_name_of_the_tests() {
    let folder = Folder::new();
    let own = [folder.0.join("own")];
    let mut vars = folder.apart().vars().clone();
    vars.insert("XDG_RUNTIME_DIR".to_owned(), folder.path("theirs"));
    for (session, is_fine) in [
        ("t", false),
        ("default", false),
        ("own", true),
        ("own-b", true),
    ] {
        vars.insert("HC_SESSION".to_owned(), session.to_owned());
        let is_fine = is_fine && cfg!(target_os = "linux");
        assert_eq!(check(&vars, &own).is_ok(), is_fine, "{session}");
    }
}

#[test]
fn settings_without_a_port_of_their_own_are_refused() {
    let folder = Folder::new();
    let home = folder.0.join("own/home");
    let port = |settings: &str| {
        std::fs::write(home.join("config/settings.json"), settings).expect("write");
        check_port(&home)
    };
    assert!(
        check_port(&home)
            .expect_err("no file")
            .contains("or 0 for any")
    );
    for settings in ["{}", r#"{"hosts": []}"#, r#"{"port": 7430}"#] {
        assert!(port(settings).is_err(), "{settings}");
    }
    // The server itself refuses the last one.
    for settings in [r#"{"port": 0}"#, r#"{"port": 7000}"#, "{"] {
        assert_eq!(port(settings), Ok(()), "{settings}");
    }
}

#[test]
#[should_panic(expected = "this test's server could take port 7430")]
fn hopper_is_not_started_on_the_usual_port() {
    let folder = Folder::new();
    let _ = folder.apart().command(folder.0.join("hopper")).spawn();
}

/// Lingering counts for the whole account of whoever runs the tests.
#[test]
fn no_program_of_a_test_finds_the_real_loginctl() {
    let folder = Folder::new();
    let apart = folder.apart();
    let found = |path: Option<&str>| {
        let mut shell = apart.command("/bin/sh");
        shell.args(["-c", "command -v loginctl"]);
        if let Some(path) = path {
            shell.env("PATH", path);
        }
        let out = shell.output().expect("run a shell");
        String::from_utf8(out.stdout).expect("text")
    };
    // Also where a test gives a `PATH` of its own.
    for path in [None, Some("/usr/bin:/bin")] {
        let found = found(path);
        assert!(found.trim().ends_with("/rig/on-path/loginctl"), "{found}");
    }
}

/// By its name it would be whichever the person has on their `PATH`, and nobody would ask for its port.
#[test]
fn only_what_is_known_goes_by_its_name() {
    let folder = Folder::new();
    let apart = folder.apart();
    for name in BY_NAME {
        let _ = apart.command(name);
    }
    for name in ["hopper", "fake-hopper", "env", ""] {
        let refused = catch_unwind(|| apart.command(name)).expect_err(name);
        let why = refused.downcast::<String>().expect("words");
        assert!(why.contains("Give Hopper by its path"), "{why}");
    }
    // Nor is it one of the system's because its path begins there.
    let around = format!("/usr/bin/../..{}", folder.path("hopper"));
    assert!(catch_unwind(|| apart.command(&around).spawn()).is_err());
}

/// The keeper starts it that way.
#[test]
#[should_panic(expected = "this test's server could take port 7430")]
fn hopper_is_not_started_on_the_usual_port_by_a_script() {
    let folder = Folder::new();
    let hopper = folder.apart().command(folder.0.join("hopper"));
    let _ = hopper.behind("exit").spawn();
}

#[test]
fn a_program_keeps_its_environment_until_it_starts() {
    let folder = Folder::new();
    let theirs = folder.path("theirs");
    for name in ["HOPPER_HOME", "HOME", "HC_SOCKET"] {
        let refused = catch_unwind(|| {
            folder.apart().command("/usr/bin/env").env(name, &theirs);
        });
        assert!(refused.is_err(), "{name}");
    }
    let mut asks = folder.apart().command("/usr/bin/env");
    let mut asks = asks.env("MORE", "1").behind("exec \"$0\" \"$@\"");
    let out = String::from_utf8(asks.output().expect("run env").stdout).expect("text");
    let home = format!("HOPPER_HOME={}", folder.path("own/home"));
    assert!(
        out.lines().any(|line| line == home) && out.contains("MORE=1"),
        "{out}"
    );
}

#[test]
fn a_test_has_its_folders_where_tests_have_them() {
    let folder = Folder::new();
    let (own, theirs) = (folder.0.join("own"), folder.0.join("theirs"));
    let sources = Path::new(env!("CARGO_MANIFEST_DIR"));
    let all = std::env::temp_dir();
    let new = |own: &Path, home: &Path| catch_unwind(|| Apart::new(&[own], home, &[])).is_ok();
    assert!(new(&own, &own.join("home")));
    assert!(!new(&own, &theirs), "a home that is not in the folder");
    assert!(
        !new(sources, &sources.join("home")),
        "a folder of the person's"
    );
    assert!(
        !new(&all, &all.join("home")),
        "the folder that everybody has"
    );
    let made = |place: &Path| place.join("h").exists() || place.join("home").exists();
    assert!(!made(&theirs) && !made(sources));
}

/// Its folder goes at the end of a test.
#[test]
fn an_engine_has_its_home_below_the_folder_for_temporary_files() {
    let folder = Folder::new();
    let real = folder.0.canonicalize().expect("a real path");
    assert_eq!(temporary_folder_of(&real.join("own/home")), real);
    for home in [env!("CARGO_MANIFEST_DIR"), "/", ""] {
        assert!(
            catch_unwind(|| temporary_folder_of(Path::new(home))).is_err(),
            "{home}"
        );
    }
}

/// Stands in for what holds a core's terminals: a shell that runs the script `hold` in its folder, with the command line
/// of the real one. It runs until it is stopped or this is dropped.
struct Holder(Child);

impl Holder {
    fn start(folder: &Path, core: &Path, socket: &Path) -> Self {
        if !socket.exists() {
            std::fs::write(socket, "").expect("a socket");
        }
        std::fs::write(folder.join("hold"), "echo ready\nread -r _\n").expect("a script");
        let mut child = Command::new("/bin/sh")
            .arg0(core)
            .args(["hold", "--socket"])
            .arg(socket)
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start the holder");
        let mut ready = [0; 6];
        let out = child.stdout.as_mut().expect("its output");
        out.read_exact(&mut ready).expect("it runs");
        Self(child)
    }

    fn runs(&mut self) -> bool {
        self.0.try_wait().expect("look").is_none()
    }
}

impl Drop for Holder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A stand-in for the program of a core that writes down each call, and the socket that it was handed. Its first stop
/// ends the holder.
fn a_core(folder: &Folder) -> (PathBuf, PathBuf) {
    let core = folder.0.join("a core");
    let called = folder.0.join("called");
    let script = format!(
        "#!/bin/sh\necho \"$2 $HC_SOCKET\" >>'{called}'\n[ \"$2\" = stop ] || exit 0\n\
         holder='{holder}'-$HC_SESSION\n\
         if [ -e \"$holder\" ]; then kill \"$(cat \"$holder\")\"; rm \"$holder\"; echo '\"stopped\":true'\n\
         else echo '\"stopped\":false'; fi\n",
        called = called.display(),
        holder = folder.path("holder"),
    );
    std::fs::write(&core, script).expect("write");
    std::fs::set_permissions(&core, PermissionsExt::from_mode(0o755)).expect("make it run");
    (core, called)
}

/// What the stand-in writes down when the keeper finds out what runs on this socket, stops it and looks again.
fn stopped_once(socket: &Path) -> String {
    let socket = socket.display();
    format!("start {socket}\nstop {socket}\nstop {socket}\n")
}

/// A core that runs in these variables, as far as the keeper can see: a holder, and its socket where the core has it.
struct Untold {
    holder: Holder,
    called: PathBuf,
    /// The core's own socket, by its full path.
    socket: PathBuf,
    /// The holder's.
    held_on: PathBuf,
}

impl Untold {
    /// `link` leads from somewhere in the test's folders to somewhere outside, before anything is there.
    fn start(folder: &Folder, link: Option<(&str, &str)>) -> Self {
        let (core, called) = a_core(folder);
        // The folder of its sockets has the name of its program.
        let sockets = folder.0.join("own/r").join(BY_NAME[1]);
        std::fs::create_dir_all(folder.0.join("own/r")).expect("a folder");
        if let Some((from, to)) = link {
            // Nothing to join would end in a slash, and no link has such a name.
            let from = match from {
                "" => sockets.clone(),
                name => sockets.join(name),
            };
            std::fs::create_dir_all(from.parent().expect("a folder")).expect("a folder");
            symlink(folder.0.join(to), from).expect("a link");
        }
        std::fs::create_dir_all(&sockets).expect("a folder");
        let held_on = sockets.join("t.holder.1.sock");
        let holder = Holder::start(&folder.0, &core, &held_on);
        folder.ends_with_session("t", &holder);
        Self {
            holder,
            called,
            socket: sockets.join("t.sock"),
            held_on,
        }
    }

    /// Runs a keeper that is told there is no core, and answers with what the core's program was asked.
    fn kept(&self, folder: &Folder) -> String {
        let out = keep(folder, folder.apart().vars(), Path::new(""));
        assert_eq!(String::from_utf8_lossy(&out.stdout), "ready\nstopped\n");
        std::fs::read_to_string(&self.called).unwrap_or_default()
    }
}

impl Folder {
    /// Tells the core's stand-in which process to end when it is asked to stop this session.
    fn ends_with_session(&self, session: &str, holder: &Holder) {
        let file = self.path(&format!("holder-{session}"));
        std::fs::write(file, holder.0.id().to_string()).expect("write");
    }
}

/// A run that was to have no core, and started one all the same.
#[test]
fn the_keeper_stops_a_core_that_it_was_not_told_of() {
    let folder = Folder::new();
    let mut untold = Untold::start(&folder, None);
    // Each time it is handed the socket, so that it cannot fall back to another one.
    assert_eq!(untold.kept(&folder), stopped_once(&untold.socket));
    assert!(!untold.holder.runs() && !folder.0.join("own").exists());
}

/// It answers that it stopped, and lets go of its socket, before its process is over.
#[test]
fn the_keeper_removes_nothing_before_the_cores_process_has_ended() {
    let folder = Folder::new();
    let core = folder.0.join("core");
    let mut process = Command::new("sleep").arg("60").spawn().expect("run");
    // A second after its answer, the process looks whether the folder is there, and ends.
    let script = format!(
        "#!/bin/sh\ncd '{folder}'\ncase $2 in\n\
         start) echo '{{\"pid\":{pid}}}' ;;\n\
         stop) if [ -e answered ]; then echo '\"stopped\":false'; else\n\
         : >answered; echo '\"stopped\":true'\n\
         (sleep 1; [ ! -e own ] || : >was-there; kill {pid}) >/dev/null 2>&1 &\n\
         fi ;;\nesac\n",
        folder = folder.0.display(),
        pid = process.id(),
    );
    std::fs::write(&core, script).expect("write");
    std::fs::set_permissions(&core, PermissionsExt::from_mode(0o755)).expect("make it run");
    let out = keep(&folder, folder.apart().vars(), &core);
    let _ = process.kill();
    let _ = process.wait();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ready\nstopped\n");
    assert!(
        folder.0.join("was-there").exists(),
        "the folder went before the core"
    );
    assert!(!folder.0.join("own").exists());
}

/// Some tests have a second core beside the one that they tell of, by another name.
#[test]
fn the_keeper_stops_a_second_core_beside_the_one_that_it_was_told_of() {
    let folder = Folder::new();
    let mut second = Untold::start(&folder, None);
    let other = second.held_on.with_file_name("t-other.holder.2.sock");
    let core = folder.0.join("a core");
    let mut holder = Holder::start(&folder.0, &core, &other);
    folder.ends_with_session("t-other", &holder);
    let out = keep(&folder, folder.apart().vars(), &core);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ready\nstopped\n");
    assert!(!second.holder.runs() && !holder.runs());
}

/// Wherever in the test's folders its socket is, and however the holder spells the path.
#[test]
fn the_keeper_stops_a_core_by_any_name_and_spelling() {
    for (socket, spelled) in [
        ("own/r/u.holder.1.sock", "own/r/u.holder.1.sock"),
        ("own/deep/er/u.holder.1.sock", "own/deep/er/u.holder.1.sock"),
        ("own/deep/u.holder.1.sock", "own/way/u.holder.1.sock"),
    ] {
        let folder = Folder::new();
        let (core, called) = a_core(&folder);
        let socket = folder.0.join(socket);
        std::fs::create_dir_all(socket.parent().expect("a folder")).expect("a folder");
        std::fs::write(&socket, "").expect("a socket");
        symlink(folder.0.join("own/deep"), folder.0.join("own/way")).expect("a link");
        let mut holder = Holder::start(&folder.0, &core, &folder.0.join(spelled));
        folder.ends_with_session("u", &holder);
        let out = keep(&folder, folder.apart().vars(), Path::new(""));
        assert_eq!(String::from_utf8_lossy(&out.stdout), "ready\nstopped\n");
        assert!(!holder.runs(), "{spelled}");
        let calls = std::fs::read_to_string(&called).unwrap_or_default();
        let asked = socket.with_file_name("u.sock");
        assert_eq!(calls, stopped_once(&asked));
    }
}

/// The environment is the test's own, and a link in it leads to the sockets of another core all the same.
#[test]
fn the_keeper_leaves_a_core_whose_socket_is_elsewhere() {
    // The folder of the sockets, the holder's and the core's own.
    for link in ["", "t.holder.1.sock", "t.sock"] {
        let folder = Folder::new();
        std::fs::write(folder.0.join("theirs/socket"), "").expect("write");
        let to = if link.is_empty() {
            "theirs"
        } else {
            "theirs/socket"
        };
        let mut untold = Untold::start(&folder, Some((link, to)));
        assert_eq!(untold.kept(&folder), "", "{link:?}");
        assert!(untold.holder.runs(), "{link:?}");
    }
}

/// Without its socket there is nothing to say which core it is, though a holder still names the path.
#[test]
fn the_keeper_asks_nothing_to_stop_where_the_socket_is_gone() {
    let folder = Folder::new();
    let mut untold = Untold::start(&folder, None);
    std::fs::remove_file(&untold.held_on).expect("remove");
    assert_eq!(untold.kept(&folder), "");
    assert!(untold.holder.runs());
}

/// A killed core leaves its socket behind.
#[test]
fn the_keeper_asks_nothing_to_stop_where_nobody_holds_the_socket() {
    let folder = Folder::new();
    let mut untold = Untold::start(&folder, None);
    let _ = untold.holder.0.kill();
    let _ = untold.holder.0.wait();
    assert_eq!(untold.kept(&folder), "");
}

/// These variables with another value for one of them, or without it.
fn with(
    vars: &BTreeMap<String, String>,
    name: &str,
    value: Option<String>,
) -> BTreeMap<String, String> {
    let mut vars = vars.clone();
    vars.remove(name);
    vars.extend(value.map(|value| (name.to_owned(), value)));
    vars
}

/// Runs the keeper to its end, with a stand-in for the core that writes down each call.
fn keep(folder: &Folder, vars: &BTreeMap<String, String>, core: &Path) -> Output {
    keep_folders(vars, core, &[folder.0.join("own")])
}

fn keep_folders(vars: &BTreeMap<String, String>, core: &Path, folders: &[PathBuf]) -> Output {
    Command::new("/bin/sh")
        .args(["-c", include_str!("../keeper.sh"), "keeper"])
        .arg(core)
        .args(folders)
        .env_clear()
        .envs(vars)
        .stdin(Stdio::null())
        .output()
        .expect("run the keeper")
}

fn refuses_every_way_out(folder: &Folder, core: &Path, called: &Path) {
    let good = folder.apart().vars().clone();
    let more = [("HC_SOCKET", Some(folder.path("own/core.sock")))];
    for (name, value) in folder.ways_out().into_iter().chain(more) {
        let vars = with(&good, name, value.clone());
        let out = keep(folder, &vars, core);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{name}={value:?}");
        assert!(
            said.contains(name) && said.contains("Start it through"),
            "{said}"
        );
        assert!(out.stdout.is_empty(), "{name}={value:?} was ready");
        assert!(!called.exists(), "{name}={value:?} called something");
        assert!(
            folder.0.join("own").exists(),
            "{name}={value:?} removed something"
        );
    }
}

/// It has an installed Hopper uninstall itself with its agents, and that talks to whichever core it finds.
#[test]
fn the_keeper_refuses_it_without_a_core_of_its_own_too() {
    let folder = Folder::new();
    let called = folder.0.join("called");
    let bin = folder.0.join("own/home/bin");
    std::fs::create_dir_all(&bin).expect("a folder");
    let script = format!("#!/bin/sh\necho \"$HOME $*\" >>'{}'\n", called.display());
    std::fs::write(bin.join("hopper"), script).expect("write");
    std::fs::set_permissions(bin.join("hopper"), PermissionsExt::from_mode(0o755))
        .expect("make it run");
    let none = Path::new("");
    refuses_every_way_out(&folder, none, &called);
    // The same with nothing wrong, which shows that the stand-in would have told.
    let out = keep(&folder, folder.apart().vars(), none);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ready\nstopped\n");
    let calls = std::fs::read_to_string(&called).expect("calls");
    let expected = format!("{} uninstall --stop-agents\n", folder.path("own/h"));
    assert_eq!(calls, expected);
}

#[test]
fn the_keeper_refuses_what_leads_to_the_person() {
    let folder = Folder::new();
    let core = folder.0.join("core");
    let called = folder.0.join("called");
    // One that ran until it was stopped once.
    let script = format!(
        "#!/bin/sh\necho \"$2\" >>'{0}'\n[ \"$2\" = stop ] || exit 0\n\
         [ \"$(grep -c stop '{0}')\" = 1 ] && echo '\"stopped\":true' || echo '\"stopped\":false'\n",
        called.display()
    );
    std::fs::write(&core, script).expect("write");
    std::fs::set_permissions(&core, PermissionsExt::from_mode(0o755)).expect("make it run");
    let good = folder.apart().vars().clone();
    refuses_every_way_out(&folder, &core, &called);
    let out = keep_folders(&good, &core, &[]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && said.contains("no folder of the test"),
        "{said}"
    );
    assert!(!called.exists());
    // The same with nothing wrong, which shows that the stand-in would have told. An engine's home is kept.
    let engine = folder.0.join("engine");
    std::fs::create_dir_all(engine.join("home")).expect("a folder");
    let vars = with(&good, "HOME", Some(folder.path("engine/home")));
    let folders = [folder.0.join("own"), "--".into(), engine.clone()];
    let out = keep_folders(&vars, &core, &folders);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ready\nstopped\n");
    let calls = std::fs::read_to_string(&called).expect("calls");
    assert_eq!(calls, "start\nstart\nstop\nstop\n");
    assert!(!folder.0.join("own").exists() && engine.join("home").exists());
}
