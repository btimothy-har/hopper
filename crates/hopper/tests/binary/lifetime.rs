//! Starting, stopping, crashing and coming back.

use crate::machine::{Feed, Home, Server, send, until};
use hopper_host::terminals::APP_PROGRAM;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Names a stand-in for the app's program.
const APP: &str = "HOPPER_TEST_APP";
const POSTS: &str = "/api/v1/conversations/1/posts";

fn texts(server: &Server) -> Vec<String> {
    let mut found = Vec::new();
    let mut before = String::new();
    loop {
        let page = server.get(&format!("{POSTS}?limit=200{before}"));
        let posts = page["posts"].as_array().expect("a list");
        let text = |post: &Value| post["text"].as_str().expect("text").to_owned();
        found.extend(posts.iter().map(text));
        if page["older"] == false {
            return found;
        }
        before = format!("&before={}", posts[0]["id"]);
    }
}

fn titles(server: &Server) -> Vec<String> {
    let found = server.get("/api/v1/tickets?limit=1000");
    assert_eq!(found["more"], false);
    let tickets = found["tickets"].as_array().expect("a list");
    let title = |t: &Value| t["title"].as_str().expect("a title").to_owned();
    tickets.iter().map(title).collect()
}

/// What one writer sends as its `n`th request. It has the same key whenever it is sent.
fn request(writer: usize, n: usize) -> (&'static str, Value) {
    let name = format!("{writer}-{n}");
    if n.is_multiple_of(2) {
        (POSTS, json!({"text": name, "key": name}))
    } else {
        let ticket =
            json!({"worksite": "/work/repo", "title": name, "body": "Do it.", "key": name});
        ("/api/v1/tickets", ticket)
    }
}

#[test]
fn a_crash_in_the_middle_of_writing_loses_and_doubles_nothing() {
    const WRITERS: usize = 8;
    let home = Home::new();
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    let mut server = Some(server);
    // How many requests of each writer were answered.
    let mut done = [0_usize; WRITERS];
    for _ in 0..3 {
        let running = server.take().expect("a server");
        let (host, key) = (running.host.clone(), running.key.clone());
        let answered = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            let mut writers = Vec::new();
            for (writer, done) in done.iter_mut().enumerate() {
                let (host, key, answered) = (&host, &key, &answered);
                writers.push(scope.spawn(move || {
                    let key = format!("Authorization: Bearer {key}");
                    loop {
                        // The one that got no answer before the crash is sent again first.
                        let (path, body) = request(writer, *done);
                        let Ok(answer) = send(host, "POST", path, &[&key], Some(&body)) else {
                            return;
                        };
                        assert_eq!(answer.status, 200, "{}", answer.body);
                        *done += 1;
                        answered.fetch_add(1, Ordering::Relaxed);
                    }
                }));
            }
            let waiting = Instant::now();
            while answered.load(Ordering::Relaxed) < 40 {
                let stuck = writers.iter().any(|writer| writer.is_finished())
                    || waiting.elapsed() > Duration::from_secs(10);
                assert!(!stuck, "the writers gave up before the crash");
                std::thread::sleep(Duration::from_millis(1));
            }
            running.kill();
        });
        server = Some(home.serve());
    }

    let server = server.expect("a server");
    for (writer, done) in done.iter().enumerate() {
        let (path, body) = request(writer, *done);
        server.post(path, &body);
    }
    let sent: HashSet<String> = done
        .iter()
        .enumerate()
        .flat_map(|(writer, done)| (0..=*done).map(move |n| format!("{writer}-{n}")))
        .collect();
    let mut found = texts(&server);
    found.extend(titles(&server));
    assert_eq!(found.len(), sent.len(), "nothing is there twice");
    assert_eq!(found.into_iter().collect::<HashSet<_>>(), sent);
}

#[test]
fn stopping_ends_open_feeds_and_leaves_nothing_behind() {
    let home = Home::new();
    let server = home.serve();
    let running = home.say(&["status"]);
    assert_eq!(running.trim(), format!("running at http://{}", server.host));
    let key = format!("Authorization: Bearer {}", server.key);
    let mut feed = Feed::open(&server, "/api/v1/changes", &[&key]);
    feed.expect("ready");
    let asked = Instant::now();
    assert!(server.stop());
    assert!(
        asked.elapsed() < Duration::from_secs(4),
        "it waited for the feed"
    );
    assert_eq!(feed.next(), None);
    assert!(!home.path("state/server.url").exists());
    for args in [&["status"][..], &["link"]] {
        assert!(home.fail(args).contains("not running"));
    }
}

#[test]
fn one_server_has_the_store_at_a_time() {
    let home = Home::new();
    let server = home.serve();
    assert!(home.fail(&["serve"]).contains("already running"));
    assert!(
        home.fail(&["restore", "2026-01-01"])
            .contains("already running")
    );
    assert_eq!(server.plain("GET", "/api/v1/health", &[]).status, 204);
    assert!(home.say(&["status"]).contains(&server.host));
}

/// A server that is killed while it starts a program leaves a fork of itself, which has the lock until it becomes that
/// program. No test can hit that moment at will, so another program is given the same open file here.
#[test]
fn a_server_starts_although_what_a_killed_one_left_has_the_lock_for_a_moment() {
    let home = Home::new();
    home.serve().kill();
    let lock = std::fs::File::open(home.path("state/server.lock")).expect("the lock's file");
    until("the lock of the killed server", || lock.try_lock().ok());
    let mut left = Command::new("sleep")
        .arg("0.5")
        .stdin(lock)
        .spawn()
        .expect("run sleep");
    let server = home.serve();
    assert_eq!(server.plain("GET", "/api/v1/health", &[]).status, 204);
    assert!(left.wait().expect("wait").success());
}

/// `hopper uninstall` deletes the lock's file. A server that waited for that very file would keep nobody out.
#[test]
fn a_server_that_waited_for_a_deleted_lock_still_keeps_others_out() {
    let home = Home::new();
    home.serve().kill();
    let path = home.path("state/server.lock");
    let lock = std::fs::File::open(&path).expect("the lock's file");
    until("the lock of the killed server", || lock.try_lock().ok());
    let deleting = std::thread::spawn({
        let path = path.clone();
        move || {
            std::thread::sleep(Duration::from_millis(500));
            std::fs::remove_file(path).expect("delete it");
            drop(lock);
        }
    });
    let server = home.serve();
    deleting.join().expect("deleted");
    let now = std::fs::File::open(&path).expect("a new file for the lock");
    assert!(now.try_lock().is_err(), "another server could start");
    assert_eq!(server.plain("GET", "/api/v1/health", &[]).status, 204);
}

#[test]
fn a_sign_in_outlives_a_restart() {
    let home = Home::new();
    let server = home.serve();
    let cookie = format!("Cookie: {}", server.browser(&home));
    server.kill();
    let server = home.serve();
    assert_eq!(server.plain("GET", "/api/v1/me", &[&cookie]).status, 200);
}

#[test]
fn only_the_owner_can_read_the_files() {
    let home = Home::new();
    let server = home.serve();
    server.ask("GET", "/api/v1/me", None);
    let mode = |name: &str| {
        let about = std::fs::metadata(home.path(name)).expect(name);
        about.permissions().mode() & 0o777
    };
    assert_eq!(mode("state"), 0o700);
    assert_eq!(mode("state/logs"), 0o700);
    assert_eq!(mode("config/key"), 0o600);
    assert_eq!(mode("state/hopper.db"), 0o600);
}

/// The daily backup is made in the background after the start.
fn todays_backup(home: &Home) -> String {
    let waiting = Instant::now();
    loop {
        let done = home.run(&["restore"]);
        if done.status.success() {
            let days = String::from_utf8(done.stdout).expect("text");
            return days.trim().to_owned();
        }
        assert!(
            waiting.elapsed() < Duration::from_secs(10),
            "no backup was made"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn yesterdays_backup_can_be_put_back() {
    let home = Home::new();
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    server.post(POSTS, &json!({"text": "kept"}));
    let today = todays_backup(&home);
    assert!(server.stop());

    // The first backup may be older than what was just written, so another one is made in its place.
    let backup = |day: &str| home.path(&format!("state/backups/{day}.db"));
    std::fs::remove_file(backup(&today)).expect("remove");
    let server = home.serve();
    assert_eq!(todays_backup(&home), today);
    std::fs::rename(backup(&today), backup("2026-01-01")).expect("make it an old one");
    server.post(POSTS, &json!({"text": "lost"}));
    let cookie = format!("Cookie: {}", server.browser(&home));
    let key = format!("Authorization: Bearer {}", server.key);
    let seen = Feed::open(&server, "/api/v1/changes", &[&key])
        .expect("ready")
        .id;
    assert!(server.stop());

    assert!(home.fail(&["restore", "2025-01-01"]).contains("no backup"));
    let said = home.say(&["restore", "2026-01-01"]);
    assert!(said.contains("is kept as"), "{said}");

    let server = home.serve();
    assert_eq!(texts(&server), ["kept"]);
    server
        .plain("GET", "/api/v1/me", &[&cookie])
        .refused(401, "unauthorized");
    // A page that was open before must not believe that it missed nothing.
    let mut feed = Feed::open(&server, &format!("/api/v1/changes?after={seen}"), &[&key]);
    feed.expect("resync");
    server.post(POSTS, &json!({"text": "and on"}));
    feed.expect("change");
}

#[test]
fn a_restore_whose_output_is_closed_early_still_puts_the_store_back() {
    let home = Home::new();
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    server.post(POSTS, &json!({"text": "kept"}));
    let today = todays_backup(&home);
    assert!(server.stop());

    // As above: the first backup may be older than what was just written, so another one is made in its place.
    std::fs::remove_file(home.path(&format!("state/backups/{today}.db"))).expect("remove");
    let server = home.serve();
    assert_eq!(todays_backup(&home), today);
    server.post(POSTS, &json!({"text": "lost"}));
    assert!(server.stop());

    // Nobody reads what the restore prints, so its line about the restored store already fails.
    let mut restore = home.command(&["restore", today.as_str()]);
    let mut child = restore
        .stdout(Stdio::piped())
        .spawn()
        .expect("start the restore");
    drop(child.stdout.take());
    let status = child.wait().expect("wait for the restore");
    assert!(status.success(), "the restore ended with {status}");

    let server = home.serve();
    assert_eq!(texts(&server), ["kept"]);
}

#[test]
fn the_command_line_explains_itself() {
    let home = Home::new();
    assert!(home.say(&["help"]).contains("hopper serve"));
    assert!(home.say(&["version"]).contains(env!("CARGO_PKG_VERSION")));
    assert_eq!(home.run(&["sail"]).status.code(), Some(2));
    assert!(home.fail(&["link", "box.example.net"]).contains("https://"));
    assert!(home.fail(&["restore"]).contains("no backups"));
}

#[test]
fn commands_for_the_terminal_say_what_to_do_when_they_cannot() {
    let home = Home::new();
    // From the test below, which looks whether it is called.
    if let Some(app) = std::env::var_os(APP) {
        std::fs::copy(app, home.path("tools").join(APP_PROGRAM)).expect("copy");
    }
    let said = home.fail(&["jobs"]);
    assert!(said.contains("run `hopper install`"), "{said}");
    let _server = home.serve();
    // From a folder of its own, since opening makes it a worksite.
    let mut command = home.command(&["open"]);
    let refused = command
        .current_dir(home.path(""))
        .output()
        .expect("run hopper");
    assert!(!refused.status.success());
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(said.contains("run it in a terminal"), "{said}");
    let said = home.say(&["jobs"]);
    assert_eq!(
        said,
        "No Job is open. The Foreman opens them: `hopper open`\n"
    );
}

/// Whoever runs the tests may do it in a terminal of the app. The test above is run once more in one, and both that
/// terminal and the app are stand-ins.
#[test]
fn a_test_opens_nothing_in_the_app_of_the_person_who_runs_it() {
    let temporary = hopper_host::PrivateFolder::new().expect("a folder");
    let folder = temporary.path().to_owned();
    let called = folder.join("called");
    let app = folder.join(APP_PROGRAM);
    let shown =
        json!({"spaces": [{"id": "s", "tabs": [{"id": "t", "terminals": [{"terminal": "one"}]}]}]});
    let script = format!(
        "#!/bin/sh\necho \"$@\" >>'{}'\necho '{shown}'\n",
        called.display()
    );
    std::fs::write(&app, script).expect("write a program");
    std::fs::set_permissions(&app, PermissionsExt::from_mode(0o755)).expect("make it run");
    let socket = folder.join("s");
    let listener = UnixListener::bind(&socket).expect("listen");
    listener.set_nonblocking(true).expect("no waiting");
    let path = std::env::var("PATH").expect("a PATH");
    let out = Command::new(std::env::current_exe().expect("this test"))
        .args([
            "--exact",
            "lifetime::commands_for_the_terminal_say_what_to_do_when_they_cannot",
        ])
        .env(APP, &app)
        .env("HC_TERMINAL_SOCKET", &socket)
        .env("HC_TERMINAL_ID", "one")
        .env("PATH", format!("{}:{path}", folder.display()))
        .output()
        .expect("run it");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let calls = std::fs::read_to_string(&called).unwrap_or_default();
    let is_contacted = listener.accept().is_ok();
    assert_eq!((calls.as_str(), is_contacted), ("", false), "{said}");
    assert!(out.status.success() && said.contains("1 passed"), "{said}");
}
