//! A store in a folder of its own, with two floors in one worksite and a third in another.

#![allow(dead_code)]

use hopper_domain::blueprints::{NewStep, StepKind};
use hopper_domain::outbox::{Answered, Content, OutboxNumber, Remark};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::walkthroughs::{
    ChangeKind, Compared, File, FileChange, Part, Place, Side, WalkthroughNumber,
};
use hopper_domain::{AgentId, Caller, FloorId, JobId, RefusalKind, WorksiteKey};
use hopper_protocol::{
    ActOnText, ActOnTicket, AddWorksite, Blueprint, FileTicket, KeepComment, OutboxDetail, Ticket,
    TicketAction, read_draft,
};
use hopper_store::{NewText, NewWalkthrough, Store, StoreError};
use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("hopper-store-{}-{n}", std::process::id()));
        std::fs::create_dir(&path).expect("make a folder");
        Self(path)
    }

    pub fn db(&self) -> PathBuf {
        self.0.join("hopper.db")
    }

    pub fn open(&self) -> Store {
        Store::open(&self.db()).expect("open")
    }

    /// Reads or changes the file behind the store's back.
    pub fn raw(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.db()).expect("open")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn key(raw: &str) -> WorksiteKey {
    WorksiteKey::parse(raw).expect("a worksite")
}

pub fn repo() -> WorksiteKey {
    key("/work/repo")
}

pub fn other() -> WorksiteKey {
    key("/work/other")
}

pub fn floor_agent(floor: u64) -> AgentId {
    AgentId::mint(0xd0 + floor)
}

pub fn foreman(floor: u64) -> Caller {
    Caller::Foreman {
        agent: floor_agent(floor),
        floor: FloorId::mint(floor),
    }
}

fn floor_of(job: u64) -> u64 {
    job.div_ceil(2)
}

/// Jobs 1 and 2 belong to floor 1, 3 and 4 to floor 2, and 5 and 6 to floor 3, which works in the other worksite.
pub fn operator(n: u64) -> Caller {
    Caller::Operator {
        agent: AgentId::mint(n),
        job: JobId::mint(n),
        floor: FloorId::mint(floor_of(n)),
        worksite: if floor_of(n) == 3 { other() } else { repo() },
    }
}

pub fn crew(store: &Store) {
    for worksite in [repo(), other()] {
        let wanted = AddWorksite {
            key: worksite,
            label: None,
        };
        store
            .add_worksite(&Caller::Human, &wanted, 1)
            .expect("worksite");
    }
    for floor in 1..=3 {
        let worksite = if floor == 3 { other() } else { repo() };
        store
            .record_floor(&FloorId::mint(floor), &worksite, &floor_agent(floor), 1)
            .expect("floor");
    }
    for job in 1..=6 {
        store
            .record_job(
                &JobId::mint(job),
                &FloorId::mint(floor_of(job)),
                &format!("job-{job}"),
                &AgentId::mint(job),
                1,
            )
            .expect("job");
    }
}

pub fn wanted(title: &str) -> FileTicket {
    FileTicket {
        worksite: repo(),
        title: title.into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    }
}

pub fn file(store: &Store, title: &str) -> TicketNumber {
    store
        .file_ticket(&Caller::Human, &wanted(title), 0, 10)
        .expect("file")
        .number
}

pub fn act(action: TicketAction, text: &str) -> ActOnTicket {
    ActOnTicket {
        action,
        text: text.into(),
        branch: None,
        pull: None,
    }
}

pub fn moved(store: &Store, caller: &Caller, number: TicketNumber, action: TicketAction) -> Ticket {
    store
        .act_on_ticket(caller, &repo(), number, &act(action, "why"), 20)
        .unwrap_or_else(|e| panic!("{number} {action:?}: {e}"))
}

pub fn ready(store: &Store, title: &str) -> TicketNumber {
    let number = file(store, title);
    // Last in the queue, so that the order of the calls is the order of the queue.
    moved(
        store,
        &Caller::Human,
        number,
        TicketAction::Promote { rank: Some(99) },
    );
    number
}

/// The numbers and ranks of the queue, in order.
pub fn queue(store: &Store) -> Vec<(u32, u32)> {
    let filter = hopper_store::TicketFilter {
        worksite: Some(repo()),
        states: vec![hopper_domain::tickets::TicketState::Ready],
        ..Default::default()
    };
    let tickets = store
        .tickets(&Caller::Human, &filter)
        .expect("list")
        .tickets;
    tickets
        .iter()
        .map(|t| (t.number.0, t.rank.expect("ready")))
        .collect()
}

pub fn refused<T: Debug>(result: Result<T, StoreError>) -> RefusalKind {
    match result {
        Err(StoreError::Refused(refusal)) => refusal.kind,
        other => panic!("this should be refused: {other:?}"),
    }
}

/// A payload with all eight kinds of things. The tidy form of it is the same.
pub fn payload() -> serde_json::Value {
    let thing = |kind: &str, versions: serde_json::Value| serde_json::json!({"kind": kind, "name": format!("the {kind}"), "from": "", "versions": versions});
    let text = |text: &str| serde_json::json!([{"name": "", "text": text, "points": {}}]);
    let mut chart = thing("chart", text("visit,ms\nfirst,820\nsecond,31"));
    chart["draw"] = "lines".into();
    serde_json::json!({"title": "Thumbnails are made once", "stops": [
        {"title": "The second visit is fast", "words": "(A) Now a thumbnail is kept.", "show": [
            thing("code", serde_json::json!([{"name": "", "file": "src/thumbs.py", "lines": "1-2",
                "points": {"A": "return sha256"}}])),
            thing("text", serde_json::json!([{"name": "Before", "file": "out/log.txt", "points": {}},
                {"name": "Now", "text": "31 ms", "points": {}}])),
            thing("table", text("visit,ms\nfirst,820\nsecond,31")),
            chart,
        ]},
        {"title": "Nothing else is different", "words": "", "show": [
            thing("diagram", text("flowchart LR\n  a --> b")),
            thing("pictures", serde_json::json!([{"name": "", "points": {}, "steps": [
                {"file": "one.png", "text": "First"}, {"file": "two.svg", "text": ""}]}])),
            thing("link", serde_json::json!([{"name": "", "url": "https://example.com/", "points": {}}])),
            thing("page", serde_json::json!([{"name": "", "file": "try.html", "points": {}}])),
        ]},
    ]})
}

pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\xff and\nmore\n";

pub fn files() -> Vec<File> {
    let file = |name: &str, content: &[u8]| File {
        name: name.into(),
        content: content.into(),
    };
    vec![
        file("one.png", PNG),
        file("out/log.txt", b"820 ms\n"),
        file("try.html", b"<script>alert(1)</script>"),
        file("two.svg", b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
    ]
}

pub fn diff() -> Vec<FileChange> {
    let file = |path: &str, kind, lines: &[&str]| {
        let count = |sign| lines.iter().filter(|line| line.starts_with(sign)).count() as u32;
        FileChange {
            path: path.into(),
            was: None,
            kind,
            added: count('+'),
            removed: count('-'),
            cut: None,
            parts: vec![Part {
                now: 1,
                before: 1,
                lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            }],
        }
    };
    let lines = [" def key(p):", "-    return name", "+    return sha256(p)"];
    vec![
        file("README.md", ChangeKind::New, &["+Read me"]),
        file("src/thumbs.py", ChangeKind::Changed, &lines),
    ]
}

/// The pull request of that diff, and the commits that it was taken from.
pub fn shows() -> Compared {
    Compared::Commits {
        pulls: vec!["https://git.example/pulls/12".into()],
        from: Some("5".repeat(40)),
        to: "7".repeat(40),
    }
}

/// Makes a walkthrough of all that, and answers with its number.
pub fn walk(store: &Store, by: &Caller, ticket: TicketNumber) -> WalkthroughNumber {
    let draft = read_draft(&payload().to_string()).expect("a draft");
    let new = NewWalkthrough {
        ticket,
        draft: &draft,
        files: &files(),
        changes: diff(),
        shows: Some(shows()),
        key: None,
    };
    let (made, told) = store.make_walkthrough(by, new, 30).expect("made");
    assert_eq!(told, Vec::<String>::new());
    made.number
}

pub fn about(place: Place, text: &str) -> KeepComment {
    KeepComment {
        place,
        text: text.into(),
        key: None,
    }
}

/// A blueprint of job `n`, filed with the files as they are in the tree `start`.
pub fn file_blueprint(
    store: &Store,
    n: u64,
    tickets: &[TicketNumber],
    kinds: &[StepKind],
    now: i64,
) -> Result<Blueprint, StoreError> {
    let steps: Vec<NewStep> = kinds
        .iter()
        .map(|kind| NewStep {
            kind: *kind,
            goal: format!("a {kind}"),
            criteria: vec!["it holds".into()],
        })
        .collect();
    let wanted = (&["a goal".to_owned()][..], tickets, &steps[..]);
    store.file_blueprint(&operator(n), wanted, ("start", "base"), now)
}

/// A text as the rules make it, with remarks: one on a removed line, and one that answers a comment at another commit.
pub fn content(text: &str) -> Content {
    let remark = |side, first, last, code: &[&str], commit: &str, answers| Remark {
        path: "src/thumbs.py".into(),
        side,
        first,
        last,
        commit: commit.repeat(40),
        code: code.iter().map(|line| (*line).to_owned()).collect(),
        text: format!("About line {first}."),
        answers,
    };
    let question = Answered {
        id: "T_1".into(),
        who: "Nora Lind".into(),
        text: "Why not md5?\n\nIt is shorter.".into(),
    };
    let now = ["+    return sha256(p)", "+", "     pass"];
    Content {
        title: "Review of pull request 63".into(),
        to: "Tomas Reed".into(),
        context: "It asks for **one** change. He wrote it in two days.".into(),
        text: text.into(),
        remarks: vec![
            remark(Side::Before, 2, 2, &["-    return name"], "5", None),
            remark(Side::Now, 2, 4, &now, "7", Some(question)),
        ],
        evidence: Some("- [the run](https://git.example/runs/1)".into()),
        command: "set -eu\njq .text | send --to 63".into(),
        last_line: true,
    }
}

/// Files that text, and answers with its number.
pub fn put_out(store: &Store, by: &Caller, ticket: TicketNumber, text: &str) -> OutboxNumber {
    let new = NewText {
        ticket,
        content: &content(text),
        key: None,
    };
    store.file_text(by, &new, 30).expect("filed").number
}

/// Does what the person wants with a text of the first worksite.
pub fn decided(
    store: &Store,
    number: OutboxNumber,
    wanted: &ActOnText,
    now: i64,
) -> Result<OutboxDetail, StoreError> {
    store.act_on_text(&Caller::Human, &repo(), number, wanted, now)
}

/// Runs `work` on two connections at the same moment: each waits for a lock that is held until both are on their way.
pub fn at_once<T: Send>(folder: &Folder, work: [&(dyn Fn(&Store) -> T + Sync); 2]) -> [T; 2] {
    let stores = [folder.open(), folder.open()];
    let held = folder.raw();
    held.execute_batch("BEGIN IMMEDIATE").expect("held");
    let ready = std::sync::Barrier::new(3);
    std::thread::scope(|scope| {
        let [one, two] = [0, 1].map(|n| {
            let (ready, store, work) = (&ready, &stores[n], work[n]);
            scope.spawn(move || {
                ready.wait();
                work(store)
            })
        });
        ready.wait();
        std::thread::sleep(std::time::Duration::from_millis(50));
        held.execute_batch("COMMIT").expect("let go");
        [one, two].map(|thread| thread.join().expect("no panic"))
    })
}
