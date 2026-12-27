//! Installing, upgrading and uninstalling, with the system's own login service.
//!
//! Skipped where the user has none, such as in most containers. `HOPPER_REQUIRE_SERVICE=1` makes that a failure
//! instead. Everything is in a temporary `HOPPER_HOME`, and the service has a name made from it.

use crate::machine::{Answer, Home, example, send};
use serde_json::json;
use std::path::{Path, PathBuf};

fn has_service() -> bool {
    let home = Home::new();
    let asked = if cfg!(target_os = "macos") {
        // SAFETY: `getuid` takes nothing, always succeeds and touches no memory.
        #[allow(unsafe_code)]
        let user = unsafe { libc::getuid() };
        home.system("launchctl")
            .args(["print", &format!("gui/{user}")])
            .output()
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

/// Takes the service away again, whatever became of the test.
struct Installed(Home);

impl Installed {
    fn new() -> Self {
        let home = Self(Home::new());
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

impl Drop for Installed {
    fn drop(&mut self) {
        let _ = self.0.run(&["uninstall", "--stop-agents"]);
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
    let out = home.0.command_of(&newer, &["install"]).output();
    let out = out.expect("run");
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

#[test]
fn an_upgrade_that_fails_puts_the_old_version_and_the_store_back() {
    if !has_service() {
        return;
    }
    let home = Installed::new();
    home.file("Before");
    let old = home.0.path("old");
    std::fs::copy(home.program(), &old).expect("copy");
    for (how, why) in [
        ("store", "could not be brought up to date"),
        ("serve", "does not answer"),
    ] {
        let mut upgrade = home.0.command_of(&example("broken-hopper"), &["install"]);
        upgrade.env("HOPPER_BROKEN", how);
        let out = upgrade.output().expect("run");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success());
        assert!(said.contains(why) && said.contains("is back"), "{said}");
        assert!(same(&home.program(), &old));
        assert_eq!(home.titles(), ["Before"]);
    }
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
    let packed = home
        .system("/bin/sh")
        .args(["-c", pack])
        .current_dir(&folder)
        .output();
    assert!(packed.expect("run sh").status.success());
}

#[test]
fn an_upgrade_takes_a_newer_release_and_nothing_else() {
    let home = Home::new();
    let folder = home.path("releases");
    let upgrade = || {
        let mut command = home.command(&["upgrade"]);
        command.env("HOPPER_RELEASES", format!("file://{}", folder.display()));
        let out = command.output().expect("run");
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
