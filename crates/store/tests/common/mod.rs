//! A store in a folder of its own, with two floors in one worksite and a third in another.

#![allow(dead_code)]

use hopper_domain::blueprints::{NewStep, StepKind};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::{AgentId, Caller, FloorId, JobId, RefusalKind, WorksiteKey};
use hopper_protocol::{ActOnTicket, AddWorksite, Blueprint, FileTicket, Ticket, TicketAction};
use hopper_store::{Store, StoreError};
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
