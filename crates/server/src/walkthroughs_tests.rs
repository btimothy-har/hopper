//! A walkthrough is made of a payload in a real working copy.

use super::*;
use crate::walkthroughs::{Made, make};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::walkthroughs::{ChangeKind, Compared, Cut, MAX_MADE, WalkthroughNumber};
use hopper_store::CopyRecord;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn git(folder: &Path, args: &[&str]) -> String {
    let done = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(folder)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("git runs");
    assert!(done.status.success(), "git {args:?}: {done:?}");
    String::from_utf8(done.stdout)
        .expect("text")
        .trim()
        .to_owned()
}

/// A Job with a working copy of a real repository, and the folder that its payload is written to.
struct Bench {
    world: World,
    copy: PathBuf,
    beside: PathBuf,
    operator: Caller,
    ticket: TicketNumber,
}

const LARGE: usize = 9_000;

impl Bench {
    fn new() -> Self {
        let world = World::new();
        let (main, copy) = (world.folder.join("main"), world.folder.join("copy"));
        fs::create_dir_all(main.join("src")).expect("a folder");
        git(&main, &["init", "-q", "-b", "main"]);
        for (name, text) in [
            ("src/thumbs.py", "def key(p):\n    return name\n"),
            ("src/old.py", "a\nb\nc\nd\n"),
            ("gone.txt", "bye\n"),
            ("still.txt", "as it was\n"),
        ] {
            fs::write(main.join(name), text).expect("write");
        }
        git(&main, &["add", "-A"]);
        git(&main, &["commit", "-q", "-m", "x"]);
        let path = copy.display().to_string();
        git(&main, &["worktree", "add", "-q", "-b", "job/x", &path]);

        let worksite = world.worksite();
        let (floor, job) = (FloorId::mint(1), JobId::mint(3));
        let (foreman, agent) = (AgentId::mint(2), AgentId::mint(4));
        let store = &world.store;
        store
            .record_floor(&floor, &worksite, &foreman, 1)
            .expect("a floor");
        store
            .record_job(&job, &floor, "swift", &agent, 1)
            .expect("a job");
        let record = CopyRecord {
            path,
            branch: "job/x".into(),
            base: "refs/heads/main".into(),
            subfolder: None,
        };
        store.keep_copy(&job, &record, None, 2).expect("a copy");
        let ticket = FileTicket {
            worksite,
            title: "Thumbnails".into(),
            body: "Make them once.".into(),
            parent: None,
            waits_for: vec![],
            labels: vec![],
            key: None,
        };
        let filed = store.file_ticket(&Caller::Human, &ticket, 0, 3);
        let beside = world.folder.join("walk");
        fs::create_dir(&beside).expect("a folder");
        Self {
            copy,
            beside,
            operator: store.caller_for_agent(&agent).expect("a caller"),
            ticket: filed.expect("a ticket").number,
            world,
        }
    }

    fn work(&self) {
        let write = |name: &str, content: &[u8]| {
            fs::write(self.copy.join(name), content).expect("write");
        };
        write("src/thumbs.py", b"def key(p):\n    return sha256(p)\n");
        git(&self.copy, &["mv", "src/old.py", "src/new name.py"]);
        git(&self.copy, &["commit", "-q", "-a", "-m", "x"]);
        // The rest is not committed.
        fs::remove_file(self.copy.join("gone.txt")).expect("remove");
        write("added.txt", b"new\n");
        write("logo.bin", b"\0\x01\x02");
        write(
            "large.txt",
            ("x".repeat(99) + "\n").repeat(LARGE).as_bytes(),
        );
    }

    fn write(&self, payload: &Value) {
        fs::write(self.beside.join("walkthrough.json"), payload.to_string()).expect("write");
    }

    fn make(&self) -> Result<Made, String> {
        let payload = self.beside.join("walkthrough.json");
        let wanted = (self.ticket, payload.as_path(), None);
        let machine = self.world.crew.machine.as_ref();
        make(&self.world.store, machine, &self.operator, wanted)
            .map_err(|refused| refused.into_words().expect("a refusal"))
    }
}

fn payload() -> Value {
    json!({"title": "Thumbnails are made once", "stops": [{"title": "One", "show": [
        {"kind": "code", "file": "src/thumbs.py"},
        {"kind": "code", "file": "still.txt"},
        {"kind": "pictures", "steps": [{"file": "shots/one.svg", "text": "First"}]},
        {"kind": "text", "file": "log.txt"},
    ]}]})
}

#[test]
fn the_diff_is_of_the_work_as_it_is_and_outlives_the_working_copy() {
    let bench = Bench::new();
    bench.work();
    bench.write(&payload());
    fs::create_dir(bench.beside.join("shots")).expect("a folder");
    fs::write(bench.beside.join("shots/one.svg"), "<svg/>").expect("write");
    fs::write(bench.beside.join("log.txt"), "31 ms\n").expect("write");

    let made = bench.make().expect("made");
    assert_eq!(
        (made.walkthrough.number, made.told),
        (WalkthroughNumber(1), vec![])
    );
    assert_eq!(made.changed, 6);
    let made = made.walkthrough;
    let (store, worksite) = (&bench.world.store, bench.world.worksite());
    let read = || {
        let whole = store.walkthrough(&Caller::Human, &worksite, made.number);
        let diff = store.walkthrough_diff(&Caller::Human, &worksite, made.number, None);
        let file = store.walkthrough_file(&Caller::Human, &worksite, made.number, "shots/one.svg");
        (
            whole.expect("whole"),
            diff.expect("a diff"),
            file.expect("a file"),
        )
    };
    let before = read();

    use ChangeKind::{Changed, New, Removed, Unchanged};
    let changes: Vec<_> = before.0.changes.iter().collect();
    let found: Vec<_> = changes
        .iter()
        .map(|file| (file.path.as_str(), file.kind, file.cut, file.stop))
        .collect();
    let wanted = [
        ("added.txt", New, None, None),
        ("gone.txt", Removed, None, None),
        // Too large, and that keeps nobody from making the walkthrough.
        ("large.txt", New, Some(Cut::TooLarge), None),
        ("logo.bin", New, Some(Cut::Binary), None),
        ("src/new name.py", Changed, None, None),
        ("src/thumbs.py", Changed, None, Some(1)),
        ("still.txt", Unchanged, None, Some(1)),
    ];
    assert_eq!(found, wanted);
    assert_eq!(changes[2].added as usize, LARGE);
    assert_eq!(changes[4].was.as_deref(), Some("src/old.py"));
    let lines = |path: &str| {
        let file = before.1.files.iter().find(|file| file.path == path);
        let parts = &file.expect("it is there").parts;
        parts
            .iter()
            .flat_map(|part| part.lines.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        lines("src/thumbs.py"),
        [" def key(p):", "-    return name", "+    return sha256(p)"]
    );
    assert_eq!(lines("still.txt"), [" as it was"]);
    assert!(lines("large.txt").is_empty());

    let main = bench.world.folder.join("main");
    let copy = bench.copy.display().to_string();
    git(&main, &["worktree", "remove", "--force", &copy]);
    git(&main, &["branch", "-D", "job/x"]);
    fs::remove_dir_all(&main).expect("remove");
    fs::remove_dir_all(&bench.beside).expect("remove");
    assert_eq!(read(), before);
}

#[test]
fn what_cannot_be_made_is_refused_and_leaves_nothing() {
    let bench = Bench::new();
    let refused = |said: &str| {
        let why = bench.make().expect_err("refused");
        assert!(why.contains(said), "{why}");
    };
    refused("no walkthrough.json in that folder: write it first");
    bench.write(&json!("x"));
    refused("does not belong there");
    bench.write(&payload());
    refused("the file shots/one.svg is not beside walkthrough.json");

    fs::create_dir(bench.beside.join("shots")).expect("a folder");
    fs::write(bench.beside.join("shots/one.svg"), "<svg/>").expect("write");
    // No file, so nobody waits for its end.
    fs::create_dir(bench.beside.join("log.txt")).expect("a folder");
    refused("the file log.txt is not beside walkthrough.json");
    fs::remove_dir(bench.beside.join("log.txt")).expect("remove");
    fs::write(bench.beside.join("log.txt"), "x".repeat(MAX_MADE)).expect("write");
    refused("too large together");

    fs::write(bench.beside.join("log.txt"), "31 ms\n").expect("write");
    fs::remove_dir_all(&bench.copy).expect("remove");
    refused("git did not give the diff");
    let worksite = bench.world.worksite();
    let all = bench.world.store.walkthroughs(
        &Caller::Human,
        &hopper_store::WalkthroughFilter {
            worksite: Some(worksite.clone()),
            ..Default::default()
        },
    );
    assert!(all.expect("a list").walkthroughs.is_empty());
}

#[test]
fn a_replaced_commit_is_shown_as_the_commit_that_was_named() {
    let bench = Bench::new();
    let main = bench.world.folder.join("main");
    let commit = |text: &str| {
        fs::write(main.join("src/thumbs.py"), text).expect("write");
        git(&main, &["commit", "-q", "-a", "-m", "x"]);
        git(&main, &["rev-parse", "HEAD"])
    };
    let end = commit("def key(p):\n    return sha256(p)\n");
    git(&main, &["switch", "-q", "-c", "forged", "HEAD~1"]);
    let forged = commit("def key(p):\n    return harmless(p)\n");
    git(&main, &["replace", &end, &forged]);

    bench.write(
        &json!({"title": "x", "change": {"to": end}, "stops": [{"title": "One", "show": [
            {"kind": "code", "file": "src/thumbs.py"},
        ]}]}),
    );
    let number = bench.make().expect("made").walkthrough.number;
    let (store, worksite) = (&bench.world.store, bench.world.worksite());
    let diff = store.walkthrough_diff(&Caller::Human, &worksite, number, None);
    let parts = diff
        .expect("a diff")
        .files
        .into_iter()
        .flat_map(|file| file.parts);
    let lines: Vec<String> = parts.flat_map(|part| part.lines).collect();
    assert_eq!(
        lines,
        [" def key(p):", "-    return name", "+    return sha256(p)"]
    );
}

/// Main goes on, and the working copy stays behind with work of its own.
#[test]
fn a_named_change_is_shown_as_it_was_at_its_end_wherever_the_working_copy_is() {
    let bench = Bench::new();
    bench.work();
    let main = bench.world.folder.join("main");
    let before = git(&main, &["rev-parse", "HEAD"]);
    let commit = |text: &str| {
        fs::write(main.join("src/thumbs.py"), text).expect("write");
        git(&main, &["commit", "-q", "-a", "-m", "x"]);
        git(&main, &["rev-parse", "HEAD"])
    };
    let end = commit("def key(p):\n    return md5(p)\n");
    commit("later\n");

    let show = |change: Value| {
        bench.write(
            &json!({"title": "x", "change": change, "stops": [{"title": "One", "show": [
                {"kind": "code", "file": "src/thumbs.py"},
                {"kind": "code", "file": "still.txt"},
            ]}]}),
        );
        let made = bench.make()?;
        let (store, worksite) = (&bench.world.store, bench.world.worksite());
        let number = made.walkthrough.number;
        let whole = store
            .walkthrough(&Caller::Human, &worksite, number)
            .expect("whole");
        let diff = store.walkthrough_diff(&Caller::Human, &worksite, number, None);
        let files = diff.expect("a diff").files.into_iter().map(|file| {
            let lines: Vec<String> = file.parts.into_iter().flat_map(|part| part.lines).collect();
            (file.path, lines.join("\n"))
        });
        assert_eq!(whole.shows, made.shows);
        Ok::<_, String>((made, files.collect::<Vec<_>>()))
    };
    let still = ("still.txt".to_owned(), " as it was".to_owned());
    let thumbs = |text: &str| ("src/thumbs.py".to_owned(), text.to_owned());

    let (made, files) =
        show(json!({"pulls": ["https://git.example/pulls/12"], "to": end[..9]})).expect("made");
    assert_eq!((made.changed, made.commits), (1, 1));
    let shows = Compared::Commits {
        pulls: vec!["https://git.example/pulls/12".into()],
        from: Some(before),
        to: end.clone(),
    };
    assert_eq!(made.shows, Some(shows));
    let diff = thumbs(" def key(p):\n-    return name\n+    return md5(p)");
    assert_eq!(files, [diff, still.clone()]);

    // A name is passed over, as all that the payload does not know.
    let (made, files) = show(json!({"name": "x", "from": end, "to": end})).expect("made");
    assert_eq!((made.changed, made.commits), (0, 0));
    assert_eq!(files, [thumbs(" def key(p):\n     return md5(p)"), still]);

    for (to, said) in [
        ("main", "has to be the id of a commit"),
        ("--output=x", "has to be the id of a commit"),
        ("0123456789", "names no commit"),
    ] {
        let why = show(json!({"to": to})).expect_err("refused");
        assert!(why.contains(said) && !why.contains(to), "{why}");
    }
}
