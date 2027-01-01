//! Installing, upgrading and uninstalling, with the system's own login service.
//!
//! Skipped where the user has none, such as in most containers. `HOPPER_REQUIRE_SERVICE=1` makes that a failure
//! instead. Everything is in a temporary `HOPPER_HOME`, and the service has a name made from it. Each home here is kept,
//! so that a killed test leaves neither a service nor a server nor a folder.

use crate::machine::{Answer, Home, example, send, until};
use hopper_rig::{is_running, kill, with_descendants};
use serde_json::json;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Where launchd has the services of this user.
fn domain() -> String {
    // SAFETY: `getuid` takes nothing, always succeeds and touches no memory.
    #[allow(unsafe_code)]
    let user = unsafe { libc::getuid() };
    format!("gui/{user}")
}

fn has_service() -> bool {
    let home = Home::kept();
    let asked = if cfg!(target_os = "macos") {
        home.system("launchctl").args(["print", &domain()]).output()
    } else {
        home.system("systemctl")
            .args(["--user", "show-environment"])
            .output()
    };
    let found = asked.is_ok_and(|out| out.status.success());
    let is_required = std::env::var_os("HOPPER_REQUIRE_SERVICE").is_some();
    assert!(
        found || !is_required,
        "HOPPER_REQUIRE_SERVICE is set and there is no login service"
    );
    if !found {
        eprintln!("skipped: this user has no login service");
    }
    found
}

/// A kept home with Hopper installed in it.
struct Installed(Home);

impl Installed {
    fn new() -> Self {
        let home = Self(Home::kept());
        home.0.say(&["install"]);
        home
    }

    fn program(&self) -> PathBuf {
        self.0.path("bin/hopper")
    }

    fn ask(&self, method: &str, path: &str, body: Option<&serde_json::Value>) -> Answer {
        let host = std::fs::read_to_string(self.0.path("state/server.url")).expect("an address");
        let host = host
            .trim()
            .strip_prefix("http://")
            .expect("an address")
            .to_owned();
        let key = format!("Authorization: Bearer {}", self.0.key());
        send(&host, method, path, &[&key], body).expect("an answer")
    }

    fn titles(&self) -> Vec<String> {
        let tickets = self.ask("GET", "/api/v1/tickets?limit=100", None).json();
        let tickets = tickets["tickets"].as_array().expect("a list").clone();
        tickets
            .iter()
            .map(|t| t["title"].as_str().expect("a title").to_owned())
            .collect()
    }

    fn file(&self, title: &str) {
        let worksite = json!({"key": "/work/repo"});
        assert_eq!(
            self.ask("POST", "/api/v1/worksites", Some(&worksite))
                .status,
            200
        );
        let ticket =
            json!({"worksite": "/work/repo", "title": title, "body": "Do it.", "key": title});
        assert_eq!(
            self.ask("POST", "/api/v1/tickets", Some(&ticket)).status,
            200
        );
    }
}

impl Installed {
    /// Sends a file with a post, and answers with where it is read.
    fn send_file(&self) -> String {
        let upload = "/api/v1/attachments?name=a.json";
        let file = self.ask("POST", upload, Some(&json!({}))).json();
        let post = json!({"text": "", "attachments": [file["id"]]});
        let posted = self.ask("POST", "/api/v1/conversations/1/posts", Some(&post));
        assert_eq!(posted.status, 200, "{}", posted.body);
        format!(
            "/api/v1/attachments/{}",
            file["id"].as_str().expect("an id")
        )
    }
}

fn same(a: &Path, b: &Path) -> bool {
    std::fs::read(a).expect("read") == std::fs::read(b).expect("read")
}

#[test]
fn installing_twice_keeps_everything_and_uninstalling_leaves_the_data() {
    if !has_service() {
        return;
    }
    let home = Installed::new();
    assert!(home.0.say(&["status"]).contains("running at"));
    home.file("Before");
    let key = home.0.key();
    let stored = home.send_file();

    // Another program of the same version stands for a newer one.
    let newer = example("fake-hopper");
    assert!(!same(&home.program(), &newer));
    let out = home.0.runs(&mut home.0.command_of(&newer, &["install"]));
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("is up to date"), "{text}");
    assert!(same(&home.program(), &newer));
    assert_eq!(
        (home.titles(), home.0.key()),
        (vec!["Before".to_owned()], key.clone())
    );
    assert!(!home.0.path("bin/.hopper.old").exists());
    assert!(!home.0.path("bin/.hopper.new").exists());

    home.0.say(&["off"]);
    assert!(home.0.fail(&["status"]).contains("not running"));
    home.0.say(&["on"]);
    assert_eq!(home.titles(), ["Before"]);

    home.0.say(&["uninstall"]);
    assert!(home.0.fail(&["status"]).contains("not running"));
    assert!(home.0.fail(&["on"]).contains("not installed"));
    let left = |folder: &str| {
        let mut names: Vec<String> = std::fs::read_dir(home.0.path(folder))
            .expect("list")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .into_string()
                    .expect("text")
            })
            .collect();
        names.sort();
        names
    };
    assert_eq!(left("bin"), [""; 0]);
    assert_eq!(left("service"), [""; 0]);
    assert_eq!(left("config"), ["key", "settings.json"]);
    assert_eq!(left("state"), ["attachments", "backups", "hopper.db"]);
    assert_eq!(home.0.key(), key);

    // What was left is taken up again.
    home.0.say(&["install"]);
    assert_eq!(home.titles(), ["Before"]);
    let file = home.ask("GET", &stored, None);
    assert_eq!((file.status, file.body.as_str()), (200, "{}"));
}

#[cfg(target_os = "linux")]
#[test]
fn an_install_that_may_not_turn_lingering_on_ends_with_the_one_command() {
    if !has_service() {
        return;
    }
    let home = Home::kept();
    std::fs::write(home.path("linger-refused"), "").expect("write");
    let said = home.say(&["install"]);
    let last = said.lines().last().expect("words");
    assert!(last.starts_with("  sudo loginctl enable-linger "), "{said}");
    assert!(
        said.contains("`hopper code`") && said.contains("`hopper link ADDRESS`"),
        "{said}"
    );
    assert!(!said.contains("`hopper web`"), "{said}");
    let said = home.say(&["uninstall"]);
    assert!(!said.contains("Lingering"), "{said}");
}

#[test]
fn an_install_whose_output_is_closed_early_still_succeeds() {
    if !has_service() {
        return;
    }
    let home = Installed::new();
    // Nobody reads what this run prints, so its first line already fails, as it does after `| head -1`.
    let mut run = home.0.command_of(&home.program(), &["install"]);
    let mut child = run
        .stdout(Stdio::piped())
        .spawn()
        .expect("start the install");
    drop(child.stdout.take());
    let status = child.wait().expect("wait for the install");
    assert!(status.success(), "the install ended with {status}");
    assert!(home.0.say(&["status"]).starts_with("running at "));
}

#[test]
fn an_upgrade_to_the_version_there_is_whose_output_is_closed_early_still_succeeds() {
    let home = Home::kept();
    release(&home, env!("CARGO_PKG_VERSION"));
    let mut upgrade = home.command(&["upgrade"]);
    upgrade
        .env(
            "HOPPER_RELEASES",
            format!("file://{}", home.path("releases").display()),
        )
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = upgrade.spawn().expect("start the upgrade");
    drop(child.stdout.take());
    let status = child.wait().expect("wait for the upgrade");
    let mut said = String::new();
    if let Some(mut err) = child.stderr.take() {
        std::io::Read::read_to_string(&mut err, &mut said).expect("read its errors");
    }
    assert!(status.success(), "the upgrade ended with {status}: {said}");
}

#[test]
fn an_upgrade_that_fails_puts_the_old_version_and_the_store_back() {
    if !has_service() {
        return;
    }
    let home = Installed::new();
    home.file("Before");
    let old = home.0.path("old");
    std::fs::copy(home.program(), &old).expect("copy");
    let place = where_the_rest_is(&home.0);
    let said_it = format!(
        "did not start. The last thing it said: this one never serves. The rest is in {place}."
    );
    let was_mute = format!("did not start, and no reason of its own was found. Look in {place}.");
    // The mute one comes after the one that says something, whose line is not to be taken for its own.
    for (how, why) in [
        ("store", "could not be brought up to date"),
        ("serve", said_it.as_str()),
        ("mute", was_mute.as_str()),
    ] {
        let mut upgrade = home.0.command_of(&example("broken-hopper"), &["install"]);
        upgrade.env("HOPPER_BROKEN", how);
        if how == "mute" {
            std::fs::write(home.0.path("mute"), "").expect("write");
        }
        let out = home.0.runs(&mut upgrade);
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success());
        let at = |what: &str| {
            said.find(what)
                .unwrap_or_else(|| panic!("no {what:?} in {said}"))
        };
        assert!(at(why) < at("is back"), "{said}");
        assert!(at("is back") < at("run `hopper upgrade` again"), "{said}");
        assert!(same(&home.program(), &old));
        assert_eq!(home.titles(), ["Before"]);
    }
}

/// The lines are long with many worksites, and a person copies them out of the terminal.
#[test]
fn an_upgrade_that_cannot_write_the_settings_prints_all_that_is_to_be_added() {
    if !has_service() {
        return;
    }
    let home = Installed(Home::kept());
    let settings = home.0.path("config/settings.json");
    let before = std::fs::read_to_string(&settings).expect("the settings");
    // The store of a Hopper that ran an older version, with nothing set.
    std::fs::create_dir_all(home.0.path("state")).expect("a folder");
    std::fs::copy(crate::older::SERVED_MANY, home.0.path("state/hopper.db")).expect("a store");
    crate::older::cannot_write(&home.0);

    let said = home.0.fail(&["install"]);
    let (_, lines) = said.split_once("\"engines\": ").expect("what to add");
    let lines = lines.split_once(". The rest is in ").expect("its end").0;
    let added: serde_json::Value = serde_json::from_str(&format!("{{\"engines\": {lines}}}"))
        .unwrap_or_else(|why| panic!("{why}: {said}"));
    let worksites = added["worksite_engines"].as_object().expect("worksites");
    assert_eq!(worksites.len(), 30, "{said}");

    // By hand, as the words say, while the file still cannot be written by Hopper.
    let mut all: serde_json::Value = serde_json::from_str(&before).expect("JSON");
    for (name, value) in added.as_object().expect("two entries") {
        all[name] = value.clone();
    }
    std::fs::write(&settings, all.to_string()).expect("settings");
    home.0.say(&["install"]);
}

#[test]
fn an_install_that_does_not_succeed_keeps_the_store_from_before_the_upgrade() {
    if !has_service() {
        return;
    }
    let old = std::fs::read(crate::older::OLD).expect("a store of an older version");
    let home = Installed(Home::kept());
    std::fs::create_dir_all(home.0.path("state")).expect("a folder");
    std::fs::write(home.0.path("state/hopper.db"), &old).expect("a store");
    home.0.say(&["install"]);
    let backup = home.0.path("state/backups/before-upgrade/hopper.db");
    let kept = || std::fs::read(&backup).expect("the backup");
    assert!(kept() == old, "the upgrade did not keep the store");

    for how in ["refuse", "serve"] {
        let mut install = home.0.command_of(&example("broken-hopper"), &["install"]);
        install.env("HOPPER_BROKEN", how);
        assert!(!home.0.runs(&mut install).status.success());
        assert!(kept() == old, "{how}: the store from before is gone");
        assert_eq!(
            names(&home.0.path("state/backups"), "before"),
            ["before-upgrade"]
        );
    }

    // A store file that cannot be copied stands for a disk that is full.
    home.0.say(&["off"]);
    let in_the_way = home.0.path("state/hopper.db-wal");
    std::fs::create_dir(&in_the_way).expect("a folder");
    let said = home.0.fail(&["install"]);
    std::fs::remove_dir(&in_the_way).expect("remove");
    assert!(kept() == old, "{said}");
    assert_eq!(names(&home.0.path("bin"), ""), ["hopper"], "{said}");

    home.0.say(&["off"]);
    let now = std::fs::read(home.0.path("state/hopper.db")).expect("the store");
    home.0.say(&["install"]);
    assert!(
        kept() == now,
        "an install that succeeds keeps the store from just before it"
    );
    assert_eq!(
        names(&home.0.path("state/backups"), "before"),
        ["before-upgrade"]
    );
}

/// What is in a folder and begins so.
fn names(folder: &Path, start: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .expect("list")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .into_string()
                .expect("text")
        })
        .filter(|name| name.starts_with(start))
        .collect();
    names.sort();
    names
}

#[test]
fn a_server_that_refuses_to_start_is_quoted_with_the_place_of_the_rest() {
    if !has_service() {
        return;
    }
    let home = Installed::new();
    home.0.say(&["off"]);
    let key = home.0.path("config/key");
    std::fs::write(&key, "damaged").expect("write");
    let said = home.0.fail(&["on"]);
    let expected = format!(
        "hopper: the server did not start. The last thing it said: the key in {} is not one: \
         delete the file and restart to get a new one. The rest is in {}\n",
        key.display(),
        where_the_rest_is(&home.0),
    );
    assert_eq!(said, expected);
}

/// What a failed start names as the place of everything that the server printed.
fn where_the_rest_is(home: &Home) -> String {
    if cfg!(target_os = "macos") {
        return home.path("state/logs/server.log").display().to_string();
    }
    let name = service_in(home.folder()).expect("a service");
    format!("journalctl --user -u {name}.service")
}

/// A release whose program is a small script. It says which version it is, and notes down that it was installed.
fn release(home: &Home, version: &str) {
    let folder = home.path("releases");
    std::fs::create_dir_all(&folder).expect("a folder");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = version ]; then echo hopper {version}; else echo \"$1\" >\"$HOPPER_HOME/did\"; fi\n"
    );
    std::fs::write(folder.join("hopper"), script).expect("write");
    let pack = "chmod +x hopper; os=linux; [ \"$(uname -s)\" = Darwin ] && os=macos
        arch=$(uname -m); [ \"$arch\" = arm64 ] && arch=aarch64; file=hopper-$os-$arch.tar.gz
        tar -czf $file hopper
        if command -v sha256sum; then sha256sum $file; else shasum -a 256 $file; fi >sum
        (echo 0 hopper-other.tar.gz; cat sum) >SHA256SUMS";
    let mut packs = home.system("/bin/sh");
    packs.args(["-c", pack]).current_dir(&folder);
    assert!(home.runs(&mut packs).status.success());
}

#[test]
fn an_upgrade_takes_a_newer_release_and_nothing_else() {
    let home = Home::kept();
    let folder = home.path("releases");
    let upgrade = || {
        let mut command = home.command(&["upgrade"]);
        command.env("HOPPER_RELEASES", format!("file://{}", folder.display()));
        let out = home.runs(&mut command);
        let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        (out.status.success(), said.into_owned())
    };
    let did = || std::fs::read_to_string(home.path("did")).unwrap_or_default();

    let (is_done, said) = upgrade();
    assert!(!is_done && said.contains("cannot be downloaded"), "{said}");

    release(&home, env!("CARGO_PKG_VERSION"));
    let (is_done, said) = upgrade();
    assert!(is_done && said.contains("is the newest there is"), "{said}");
    assert_eq!(did(), "");

    release(&home, "99.0.0");
    let archives = || {
        std::fs::read_dir(&folder)
            .expect("list")
            .map(|f| f.expect("a file").path())
    };
    let archive = archives()
        .find(|p| p.extension().is_some_and(|e| e == "gz"))
        .expect("one");
    let whole = std::fs::read(&archive).expect("read");
    std::fs::write(&archive, [&whole[..], b"x"].concat()).expect("damage it");
    let (is_done, said) = upgrade();
    assert!(
        !is_done && said.contains("the download is damaged"),
        "{said}"
    );
    assert_eq!(did(), "");

    std::fs::write(&archive, whole).expect("mend it");
    let (is_done, said) = upgrade();
    assert!(is_done, "{said}");
    assert_eq!(did(), "install\n");
}

/// Where the run that is to be killed says which folder is its home's.
const REPORT: &str = "HOPPER_TEST_REPORT";

/// Only does something when the test below starts it, as the run that will be killed.
#[test]
fn the_run_that_installs() {
    let Some(report) = std::env::var_os(REPORT).map(PathBuf::from) else {
        return;
    };
    let home = Installed(Home::kept());
    let says = |file: PathBuf, what: &str| {
        let written = file.with_extension("part");
        std::fs::write(&written, what).expect("write");
        std::fs::rename(written, file).expect("rename");
    };
    says(
        report.clone(),
        home.0.folder().to_str().expect("a path in words"),
    );
    home.0.say(&["install"]);
    says(report.with_extension("installed"), "");
    // The test holds the other end. Should it end without killing this run, this one ends too, and takes its home along.
    std::io::copy(&mut std::io::stdin(), &mut std::io::sink()).expect("read");
}

#[derive(Debug, Clone, Copy)]
enum Killed {
    Alone,
    WithItsGroup,
    WithEveryDescendant,
}

impl Killed {
    /// Kills it, and answers with what it had started until then.
    fn end(self, run: &mut Child) -> Vec<u32> {
        let all = with_descendants(vec![run.id()]);
        match self {
            Self::Alone => run.kill().expect("kill"),
            Self::WithItsGroup => {
                let group = libc::pid_t::try_from(run.id()).expect("a process id");
                // SAFETY: the run has not been waited for, so the group of its id is still its own.
                #[allow(unsafe_code)]
                let sent = unsafe { libc::kill(-group, libc::SIGKILL) };
                assert_eq!(sent, 0);
            }
            Self::WithEveryDescendant => kill(&all),
        }
        run.wait().expect("wait");
        all
    }
}

/// The name of the service that is described in this home, if one is.
fn service_in(folder: &Path) -> Option<String> {
    let files = std::fs::read_dir(folder.join("service")).ok()?;
    let mut paths = files.filter_map(|file| Some(file.ok()?.path()));
    let is_whole = |path: &PathBuf| path.extension().is_some_and(|ending| ending != "part");
    let file = paths.find(is_whole)?;
    Some(file.file_stem()?.to_str()?.to_owned())
}

/// Asks the service manager about the service with this name, and answers whether that worked.
fn ask_service(own: &Home, name: &str, mac: &str, linux: &str) -> bool {
    let out = if cfg!(target_os = "macos") {
        let target = format!("{}/{name}", domain());
        own.system("launchctl").args([mac, &target]).output()
    } else {
        let unit = format!("{name}.service");
        own.system("systemctl")
            .args(["--user", linux, &unit])
            .output()
    };
    out.expect("ask for the service").status.success()
}

/// The programs that name something in this folder, such as the server that was installed there.
fn programs_of(folder: &Path) -> Vec<String> {
    let out = Command::new("ps").args(["-axwwo", "command="]).output();
    let inside = format!("{}/", folder.display());
    let of_it = |line: &&str| line.contains(&inside) || line.ends_with(&inside[..inside.len() - 1]);
    let out = String::from_utf8_lossy(&out.expect("run ps").stdout).into_owned();
    out.lines().filter(of_it).map(str::to_owned).collect()
}

#[derive(Debug, Clone, Copy)]
enum When {
    /// As soon as the folder of its home is there.
    HomeAppears,
    /// So long after it said that it is about to install.
    After(Duration),
    Installed,
}

/// A service that is loaded, processes of the run that still run, programs that name its folder, and whether that is
/// there.
type Left = (Option<String>, Vec<u32>, Vec<String>, bool);

/// Kills a run that installs. Answers with what is left, and takes that away.
fn left_by(own: &Home, how: Killed, when: When) -> Left {
    let report = own.path("report");
    let installed = report.with_extension("installed");
    for file in [&report, &installed] {
        let _ = std::fs::remove_file(file);
    }
    let mut run = Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "install::the_run_that_installs"])
        .env(REPORT, &report)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .process_group(0)
        .spawn()
        .expect("start it");
    // The run's first home, which it says once it has all of it.
    let folder = std::env::temp_dir().join(format!("hopper-run-{}-0", run.id()));
    let said = || until("the run's home", || std::fs::read_to_string(&report).ok());
    match when {
        When::HomeAppears => {
            let end = Instant::now() + Duration::from_secs(30);
            while !folder.exists() {
                assert!(Instant::now() < end, "the run's home never came");
            }
        }
        When::After(after) => {
            assert_eq!(Path::new(&said()), folder);
            std::thread::sleep(after);
        }
        When::Installed => until("the installation", || installed.exists().then_some(())),
    }
    let mut service = service_in(&folder);
    let is_installed = matches!(when, When::Installed);
    assert!(!is_installed || service.is_some(), "no service to look for");
    let mut running = how.end(&mut run);

    let end = Instant::now() + Duration::from_secs(60);
    let (mut loaded, mut programs, mut is_there);
    loop {
        // What describes the service goes with the folder, and so does its name.
        service = service_in(&folder).or(service);
        is_there = folder.exists();
        programs = programs_of(&folder);
        running.retain(|pid| is_running(*pid));
        loaded = service
            .clone()
            .filter(|name| ask_service(own, name, "print", "is-active"));
        let is_clean = !is_there && programs.is_empty() && running.is_empty() && loaded.is_none();
        if is_clean || Instant::now() > end {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }

    // A failure leaves nothing behind either.
    if let Some(name) = &loaded {
        ask_service(own, name, "bootout", "stop");
        if cfg!(target_os = "linux") {
            ask_service(own, name, "", "disable");
        }
    }
    if !running.is_empty() {
        kill(&running);
    }
    if is_there {
        let _ = std::fs::remove_dir_all(&folder);
    }
    (loaded, running, programs, is_there)
}

#[test]
fn a_killed_run_that_installs_leaves_no_service_no_program_and_no_folder() {
    if !has_service() {
        return;
    }
    let own = Home::kept();
    let at = |millis| When::After(Duration::from_millis(millis));
    for how in [
        Killed::Alone,
        Killed::WithItsGroup,
        Killed::WithEveryDescendant,
    ] {
        for when in [When::HomeAppears, at(0), at(100), at(300), When::Installed] {
            let left = left_by(&own, how, when);
            assert_eq!(left, (None, vec![], vec![], false), "{how:?}, {when:?}");
        }
    }
}
