//! A worksite that the person made inactive: out of every list, and nothing of it is due or may start.

mod common;

use common::*;
use hopper_domain::RefusalKind::{Conflict, Forbidden, NotFound};
use hopper_domain::asked::Wish;
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::routines::{Days, TimeOfDay, Weekday, Zones};
use hopper_domain::tickets::TicketState;
use hopper_domain::{AgentId, Caller::Human, FloorId, JobId, SessionId, TokenId};
use hopper_protocol::*;
use hopper_store::{
    CopyRecord, NewToken, Next, SetRoutine, Store, StoreError, Summing, TicketFilter,
};
use std::collections::HashMap;

struct Utc;

impl Zones for Utc {
    fn own(&self) -> Option<String> {
        Some("UTC".into())
    }

    fn find(&self, name: &str) -> Option<String> {
        Some(name.into())
    }

    fn offset(&self, _: &str, _: i64) -> Option<i64> {
        Some(0)
    }
}

const WEEKS: i64 = 30 * 24 * 60 * 60 * 1000;

fn add(raw: &str) -> AddWorksite {
    AddWorksite {
        key: key(raw),
        label: None,
    }
}

fn say(store: &Store, text: &str) -> Result<Post, StoreError> {
    let general = store.channel(&Human, &repo(), "general").expect("general");
    let post = WritePost {
        text: text.into(),
        key: None,
        mentions: vec![],
        attachments: vec![],
    };
    store.write_post(&Human, general, &post, 30)
}

fn session(store: &Store, n: u64, agent: &AgentId) -> SessionId {
    let session = SessionId::mint(n);
    let secret = format!("secret {n}");
    let token = NewToken {
        id: TokenId::mint(n),
        secret: &secret,
    };
    store
        .start_session(&session, agent, "one", &token, 5)
        .expect("a session");
    session
}

/// A worksite with a Foreman that runs, a Job that holds a ticket, a long channel and a routine.
fn used(folder: &Folder) -> Store {
    let store = folder.open();
    store
        .add_worksite(&Human, &add("/work/repo"), 1)
        .expect("add");
    let floor = (&FloorId::mint(1), &floor_agent(1));
    store
        .open_floor(&Human, &repo(), floor, 2)
        .expect("a floor");
    store
        .record_job(
            &JobId::mint(1),
            &FloorId::mint(1),
            "kestrel",
            &AgentId::mint(1),
            3,
        )
        .expect("a job");
    session(&store, 1, &floor_agent(1));
    let copy = CopyRecord {
        path: "/copies/1".into(),
        branch: "job/1".into(),
        base: "refs/heads/main".into(),
        subfolder: None,
    };
    store
        .keep_copy(&JobId::mint(1), &copy, None, 4)
        .expect("a copy");
    let number = ready(&store, "work");
    moved(&store, &operator(1), number, TicketAction::Claim);
    for n in 0..30 {
        say(&store, &format!("{n} {}", "long ".repeat(1000))).expect("a post");
    }
    let routine = SetRoutine {
        name: "Morning look".into(),
        words: "Look at the board.".into(),
        channel: "general".into(),
        days: Days::try_from(Weekday::ALL.to_vec()).expect("days"),
        time: TimeOfDay::parse("08:00").expect("a time"),
        zone: None,
        on: None,
    };
    store
        .set_routine(&Human, &repo(), &routine, &Utc, 10)
        .expect("a routine");
    file_blueprint(
        &store,
        1,
        &[number],
        &[hopper_domain::blueprints::StepKind::Build],
        35,
    )
    .expect("a blueprint");
    store
        .end_blueprint_step(&operator(1), (1, "did it"), "tree", 40)
        .expect("ends");
    store
}

/// What the person's lists hold.
fn lists(
    store: &Store,
) -> (
    Vec<Worksite>,
    Vec<Conversation>,
    Vec<Ticket>,
    Vec<Blueprint>,
) {
    let conversations = store.conversations(&Human, None, false).expect("reads");
    let tickets = store
        .tickets(&Human, &TicketFilter::default())
        .expect("reads");
    (
        store.worksites().expect("reads"),
        conversations,
        tickets.tickets,
        store.blueprints(None, None, false).expect("reads"),
    )
}

fn due(store: &Store) -> [bool; 4] {
    let summary = store.due_summary(&HashMap::new(), WEEKS).expect("reads");
    [
        !store.due_routines(WEEKS).expect("reads").is_empty(),
        store.due_fold(&[]).expect("reads").is_some(),
        matches!(summary, Summing::Now(_)),
        !store.due_checks().expect("reads").is_empty(),
    ]
}

#[test]
fn an_inactive_worksite_is_out_of_the_lists_and_comes_back_as_it_was() {
    let folder = Folder::new();
    let store = used(&folder);
    let before = lists(&store);
    assert!(!before.1.is_empty() && !before.2.is_empty() && !before.3.is_empty());
    assert_eq!(due(&store), [true; 4]);

    let by_foreman = store.set_worksite_active(&foreman(1), &repo(), false, 50);
    assert_eq!(refused(by_foreman), Forbidden);
    let unknown = store.set_worksite_active(&Human, &other(), false, 50);
    assert_eq!(refused(unknown), NotFound);
    for _ in 0..2 {
        store
            .set_worksite_active(&Human, &repo(), false, 50)
            .expect("inactive");
    }
    assert_eq!(lists(&store), (vec![], vec![], vec![], vec![]));
    assert_eq!(store.inactive_worksites().expect("reads"), before.0);
    assert_eq!(due(&store), [false; 4]);

    store
        .set_worksite_active(&Human, &repo(), true, 60)
        .expect("active");
    assert_eq!(lists(&store), before);
    assert_eq!(due(&store), [true; 4]);
    let ticket = &lists(&store).2[0];
    assert_eq!(ticket.state, TicketState::Claimed);
    let job = store.agent(&AgentId::mint(1)).expect("a job");
    assert_eq!(job.copy.expect("its copy").path, "/copies/1");
}

#[test]
fn nothing_starts_in_an_inactive_worksite() {
    let folder = Folder::new();
    let store = used(&folder);
    store
        .set_worksite_active(&Human, &repo(), false, 50)
        .expect("inactive");

    // The Job had no program: it counts as stopped by the person, and the Foreman's is still to be ended.
    let job = AgentId::mint(1);
    let stopped = hopper_store::Run::Stopped { at: 50 };
    assert_eq!(store.agent(&job).expect("a job").run, stopped);
    let floor = (&FloorId::mint(2), &floor_agent(2));
    assert_eq!(
        refused(store.open_floor(&Human, &repo(), floor, 51)),
        Conflict
    );
    let wanted = ("merlin", hopper_domain::fleet::JobLevel::Default);
    let ids = (&JobId::mint(2), &AgentId::mint(2));
    assert_eq!(
        refused(store.open_job(&Human, &repo(), wanted, ids, 51)),
        Conflict
    );
    assert_eq!(refused(store.run_again(&Human, &job, 51)), Conflict);
    assert_eq!(
        refused(store.check_may_ask(&Human, &job, Wish::Restart)),
        Conflict
    );
    let token = NewToken {
        id: TokenId::mint(9),
        secret: "nine",
    };
    let started = store.start_session(&SessionId::mint(9), &job, "one", &token, 51);
    assert_eq!(refused(started), Conflict);
    assert_eq!(refused(say(&store, "hello")), Conflict);
    let next = store.next_post(&SessionId::mint(1), &[], "mark", 51);
    assert_eq!(next, Ok(Next::Nothing));
    let added = store.add_worksite(&Human, &add("/work/repo"), 51);
    let Err(StoreError::Refused(why)) = added else {
        panic!("added: {added:?}");
    };
    assert!(why.message.contains("here and inactive"), "{}", why.message);
    assert!(why.message.contains("Settings, under Worksites"));

    // A program that ends by itself leaves its agent stopped as well.
    store
        .agent_ended(
            &floor_agent(1),
            "It fell over",
            (ProgramEnd::Exited(0), 52),
            52,
        )
        .expect("ended");
    let foreman = store.agent(&floor_agent(1)).expect("a foreman");
    assert_eq!(foreman.run, hopper_store::Run::Stopped { at: 52 });

    store
        .set_worksite_active(&Human, &repo(), true, 60)
        .expect("active");
    assert_eq!(store.agent(&job).expect("a job").run, stopped);
    store.run_again(&Human, &job, 61).expect("restarts");
}

#[test]
fn an_import_of_an_inactive_worksite_says_where_it_is() {
    let folder = Folder::new();
    let store = used(&folder);
    let mut file = Vec::new();
    store
        .export(
            &Human,
            &repo(),
            ("1.2.3", Default::default()),
            |_| None,
            &mut file,
            70,
        )
        .expect("written");
    store
        .set_worksite_active(&Human, &repo(), false, 80)
        .expect("inactive");
    let unpacked_in = Folder::new();
    let unpacked = Store::unpack(&file[..], unpacked_in.0.as_path(), 90).expect("unpacked");
    for at in [repo(), key("/another/clone")] {
        let taken = store.take_in(&Human, &unpacked, &at, || Ok(()), 90);
        let Err(StoreError::Refused(why)) = taken else {
            panic!("taken in at {at}");
        };
        assert!(why.message.contains("here and inactive"), "{}", why.message);
    }
}
