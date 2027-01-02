//! The life of an agent, from opening to closing, with what it leaves behind.

mod common;

use common::*;
use hopper_domain::RefusalKind::{Conflict, Forbidden, Invalid, NotFound};
use hopper_domain::asked::Wish;
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::fleet::{Finding, JobLevel, Known, Unreached};
use hopper_domain::tickets::{HandIn, TicketState};
use hopper_domain::{AgentId, Caller, Caller::Human, FloorId, JobId, SessionId, TokenId};
use hopper_protocol::*;
use hopper_store::{AgentRecord, Asked, CopyRecord, NewToken, Next, Run, Store, StoreError};

fn floor(store: &Store, n: u64) -> Result<(AgentRecord, bool), StoreError> {
    store.open_floor(&Human, &repo(), (&FloorId::mint(n), &floor_agent(n)), 10)
}

fn job(store: &Store, n: u64, name: &str) -> Result<AgentRecord, StoreError> {
    let ids = (&JobId::mint(n), &AgentId::mint(n));
    store.open_job(&Human, &repo(), (name, JobLevel::Default), ids, 20)
}

/// A store with the worksite and nobody in it.
fn worksite(folder: &Folder) -> Store {
    let store = folder.open();
    let wanted = AddWorksite {
        key: repo(),
        label: None,
    };
    store.add_worksite(&Human, &wanted, 1).expect("worksite");
    store
}

fn start(store: &Store, session: u64, agent: &AgentId) -> SessionId {
    let id = SessionId::mint(session);
    let token = NewToken {
        id: TokenId::mint(session),
        secret: &format!("session {session}"),
    };
    store
        .start_session(&id, agent, "one", &token, 30)
        .expect("start");
    id
}

fn agent(store: &Store, n: u64) -> AgentRecord {
    store.agent(&AgentId::mint(n)).expect("the agent")
}

/// How often an agent was announced while `work` ran.
fn announced(store: &Store, agent: &AgentId, work: impl FnOnce()) -> usize {
    let before = store.changes_after(None).expect("feed").cursor;
    work();
    let after = store.changes_after(Some(before)).expect("feed").changes;
    let body = ChangeBody::AgentChanged {
        agent_id: agent.clone(),
    };
    after.iter().filter(|c| c.body == body).count()
}

#[test]
fn a_worksite_has_one_open_floor_and_its_jobs_have_names_of_their_own() {
    let folder = Folder::new();
    let store = worksite(&folder);
    assert_eq!(refused(job(&store, 1, "kestrel")), Conflict, "no floor yet");
    let nowhere = store.open_floor(&Human, &other(), (&FloorId::mint(9), &floor_agent(9)), 10);
    assert_eq!(refused(nowhere), NotFound);

    let (first, new) = floor(&store, 1).expect("open");
    assert!(new && first.run == Run::Preparing);
    let (again, new) = floor(&store, 2).expect("open again");
    assert!(!new);
    assert_eq!(again, first);

    let one = job(&store, 1, " kestrel ").expect("a job");
    assert!(matches!(&one.person, Person::Operator { job, .. } if job.name == "kestrel"));
    assert_eq!(refused(job(&store, 2, "Kestrel")), Conflict);
    assert_eq!(refused(job(&store, 2, "")), Invalid);
    job(&store, 2, "avocet").expect("another");
    let listed = store.agents(Some(&repo()), false).expect("list");
    let ids: Vec<_> = listed.into_iter().map(|a| a.id).collect();
    assert_eq!(ids, [floor_agent(1), AgentId::mint(2), AgentId::mint(1)]);
    assert_eq!(store.agents(Some(&other()), true), Ok(vec![]));

    // A foreman runs the jobs of its own floor, and nobody's floor.
    let own = foreman(1);
    let ids = (&JobId::mint(3), &AgentId::mint(3));
    let opened = store.open_job(&own, &repo(), ("heron", JobLevel::Low), ids, 20);
    let heron = opened.expect("open").id;
    let restarted = store.run_again(&own, &heron, 21).expect("restart");
    assert_eq!(restarted.level, Some(JobLevel::Low), "it keeps its level");
    assert_eq!((one.level, first.level), (Some(JobLevel::Default), None));
    store
        .check_may_ask(&own, &heron, Wish::Close)
        .expect("may close");
    store.close_agent(&own, &heron, None, 22).expect("close");
    let whole = store.run_again(&own, &floor_agent(1), 23);
    assert_eq!(refused(whole), Forbidden);
    let named = |name| store.agent_named(&repo(), name);
    assert_eq!(named("KESTREL").expect("a job").id, AgentId::mint(1));
    assert_eq!(named("foreman").expect("it").id, floor_agent(1));
    assert_eq!(refused(named("heron")), NotFound, "it is closed");

    for caller in [foreman(2), operator(1)] {
        let ids = (&JobId::mint(7), &AgentId::mint(7));
        let opened = store.open_job(&caller, &repo(), ("own", JobLevel::Default), ids, 20);
        assert_eq!(refused(opened), Forbidden);
        assert_eq!(
            refused(store.run_again(&caller, &AgentId::mint(1), 20)),
            Forbidden
        );
        // Asked before the machine takes anything down, so it has to refuse as well.
        let may = store.check_may_ask(&caller, &AgentId::mint(1), Wish::Close);
        assert_eq!(refused(may), Forbidden);
        let closed = store.close_agent(&caller, &AgentId::mint(1), None, 20);
        assert_eq!(refused(closed), Forbidden);
    }
}

#[test]
fn a_copy_that_is_not_kept_leaves_no_word_about_its_remote() {
    let folder = Folder::new();
    let store = worksite(&folder);
    floor(&store, 1).expect("floor");
    job(&store, 1, "kestrel").expect("job");
    let line = agent(&store, 1).conversation_id;
    let told = || store.posts(&Human, line, None, None).expect("posts").posts;
    let copy = CopyRecord {
        path: "/copies/kestrel".into(),
        branch: "job/kestrel".into(),
        base: "refs/remotes/origin/main".into(),
        subfolder: None,
    };
    let unreached = Unreached {
        remote: "origin".into(),
        why: "fatal: no route".into(),
        from: Known::Fetched,
    };
    let found = Finding::Unreached(unreached.clone());
    let keep = || store.keep_copy(&JobId::mint(1), &copy, Some(&found), 25);
    let raw = rusqlite::Connection::open(folder.db()).expect("open");
    // It comes after everything else that is written for a copy.
    let full =
        "CREATE TRIGGER full BEFORE INSERT ON changes BEGIN SELECT RAISE(ABORT, 'full'); END";
    raw.execute_batch(full).expect("a trigger");
    assert!(keep().is_err());
    assert_eq!((agent(&store, 1).copy, told().len()), (None, 0));

    raw.execute_batch("DROP TRIGGER full").expect("dropped");
    keep().expect("keep");
    assert_eq!(agent(&store, 1).copy, Some(copy.clone()));
    let told = told();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].text, unreached.told_operator());
}

#[test]
fn an_agent_runs_ends_and_runs_again_with_its_copy_and_its_tickets() {
    let folder = Folder::new();
    let store = worksite(&folder);
    floor(&store, 1).expect("floor");
    job(&store, 1, "kestrel").expect("job");
    let id = AgentId::mint(1);
    let copy = CopyRecord {
        path: "/copies/kestrel".into(),
        branch: "job/kestrel".into(),
        base: "refs/remotes/origin/main".into(),
        subfolder: Some("web".into()),
    };
    let times = announced(&store, &id, || {
        let kept = store.keep_copy(&JobId::mint(1), &copy, None, 25);
        kept.expect("keep");
    });
    assert_eq!(times, 1);

    let session = start(&store, 1, &id);
    let running = |opened| Run::Running {
        session: session.clone(),
        started_at: 30,
        opened,
    };
    assert_eq!(agent(&store, 1).run, running(false));
    // It says which conversation it is in more than once, and only the first time makes it another state.
    let times = announced(&store, &id, || {
        store.open_session(&session, "talk", 31).expect("open");
        store.open_session(&session, "talk", 32).expect("open");
    });
    assert_eq!(times, 1);
    assert_eq!(agent(&store, 1).run, running(true));

    let number = ready(&store, "work");
    moved(&store, &operator(1), number, TicketAction::Claim);
    store
        .agent_ended(&id, "it crashed", (ProgramEnd::Exited(0), 40), 40)
        .expect("end");
    let ended = agent(&store, 1);
    let why = Run::Ended {
        why: "it crashed".into(),
        at: 40,
    };
    assert_eq!((&ended.run, &ended.copy), (&why, &Some(copy.clone())));
    assert_eq!(ended.holds.len(), 1, "it stopped with open work");
    assert_eq!(store.identify("session 1", 41), Ok(None));

    let again = store.run_again(&Human, &id, 50).expect("again");
    assert_eq!((again.run, again.copy), (Run::Preparing, Some(copy)));
    start(&store, 2, &id);
    let last = store.last_talk(&id).expect("look");
    assert_eq!(last.expect("a talk").reference, "talk");
    // Running again while it runs ends the old run first.
    let again = store.run_again(&Human, &id, 60).expect("again");
    assert_eq!(again.run, Run::Preparing);
    assert_eq!(store.identify("session 2", 61), Ok(None));
}

#[test]
fn an_agent_that_the_person_stopped_stays_so_until_it_runs_again() {
    let folder = Folder::new();
    let store = worksite(&folder);
    floor(&store, 1).expect("floor");
    job(&store, 1, "kestrel").expect("job");
    let id = AgentId::mint(1);
    let refused = |caller: &Caller| match store.stop_agent(caller, &id, 25) {
        Err(StoreError::Refused(refusal)) => refusal.kind,
        other => panic!("not refused: {other:?}"),
    };
    assert_eq!(refused(&Human), Conflict, "it has no session yet");
    start(&store, 1, &id);
    let lead = store.caller_for_agent(&floor_agent(1)).expect("a caller");
    assert_eq!(refused(&lead), Forbidden);
    let number = ready(&store, "work");
    moved(&store, &operator(1), number, TicketAction::Claim);
    let times = announced(&store, &id, || {
        store.stop_agent(&Human, &id, 40).expect("stop");
    });
    assert_eq!(times, 1);
    let stopped = Run::Stopped { at: 40 };
    let now = agent(&store, 1);
    assert_eq!((&now.run, now.holds.len()), (&stopped, 1));
    assert_eq!(store.identify("session 1", 41), Ok(None));
    store
        .agent_ended(&id, "late news", (ProgramEnd::Exited(0), 50), 50)
        .expect("late");
    assert_eq!(agent(&store, 1).run, stopped);
    assert_eq!(refused(&Human), Conflict, "it does not run");

    let again = store.run_again(&Human, &id, 60).expect("again");
    assert_eq!(again.run, Run::Preparing);
    start(&store, 2, &id);
    store
        .agent_ended(&id, "it crashed", (ProgramEnd::Exited(0), 70), 70)
        .expect("end");
    assert!(matches!(agent(&store, 1).run, Run::Ended { .. }));
}

#[test]
fn what_is_asked_of_an_agent_is_kept_until_its_last_word() {
    use Wish::{Close, Restart, Stop};
    let folder = Folder::new();
    let store = worksite(&folder);
    floor(&store, 1).expect("floor");
    job(&store, 1, "kestrel").expect("job");
    let id = AgentId::mint(1);
    let ask = |caller: &Caller, wish, runs| store.ask(caller, &id, wish, Some(runs), 35);
    assert_eq!(refused(ask(&Human, Stop, "x")), Conflict, "it does not run");
    let session = start(&store, 1, &id);
    let lead = store.caller_for_agent(&floor_agent(1)).expect("a caller");
    assert_eq!(refused(ask(&lead, Stop, "x")), Forbidden);
    assert_eq!(refused(ask(&operator(1), Close, "x")), Forbidden);
    assert_eq!(agent(&store, 1).asked, None);

    let its = |wish, runs: Option<&str>| {
        let runs = runs.map(str::to_owned);
        assert_eq!(agent(&store, 1).asked, Some(Asked { wish, runs }));
    };
    // The post waits until nothing is asked any more.
    let wanted = WritePost {
        text: "go on".into(),
        key: None,
        mentions: vec![],
        attachments: vec![],
    };
    let line = agent(&store, 1).conversation_id;
    store.write_post(&Human, line, &wanted, 34).expect("a post");
    let next = || store.next_post(&session, &[], "a mark", 36).expect("next");
    let times = announced(&store, &id, || {
        ask(&Human, Stop, "at first").expect("asked")
    });
    assert_eq!(times, 1);
    its(Stop, Some("at first"));
    assert_eq!(next(), Next::Nothing);
    // What takes its place keeps what ran at first.
    ask(&lead, Close, "later").expect("asked");
    its(Close, Some("at first"));
    ask(&Human, Restart, "later").expect("asked");
    its(Restart, Some("at first"));
    store
        .agent_ended(&id, "late news", (ProgramEnd::Exited(0), 37), 37)
        .expect("late");
    assert!(matches!(agent(&store, 1).run, Run::Running { .. }));
    let times = announced(&store, &id, || {
        store.take_back(&id, 38).expect("taken back")
    });
    assert_eq!((times, agent(&store, 1).asked), (1, None));
    assert!(matches!(next(), Next::Post(_)));

    for (wish, end) in [
        (
            Stop,
            Box::new(|| store.stop_agent(&Human, &id, 40)) as Box<dyn Fn() -> _>,
        ),
        (
            Restart,
            Box::new(|| store.run_again(&Human, &id, 40).map(drop)),
        ),
        (
            Close,
            Box::new(|| store.close_agent(&Human, &id, None, 40).map(drop)),
        ),
    ] {
        if !matches!(agent(&store, 1).run, Run::Running { .. }) {
            store.run_again(&Human, &id, 39).expect("again");
            start(&store, 2 + wish as u64, &id);
        }
        ask(&Human, wish, "it").expect("asked");
        // Only a Close cannot be undone from here on.
        store.all_ended(&id, 39).expect("ended");
        its(wish, (wish != Close).then_some("it"));
        let over = |other| store.check_may_ask(&Human, &id, other).is_ok();
        assert_eq!(
            [Stop, Restart, Close].map(over),
            [wish != Close, wish != Close, true]
        );
        end().expect("the last word");
        assert_eq!(agent(&store, 1).asked, None, "{wish:?}");
    }
    assert_eq!(refused(ask(&Human, Restart, "x")), Conflict, "it is closed");
}

#[test]
fn closing_gives_back_what_a_job_had_and_a_floor_goes_last() {
    let folder = Folder::new();
    let store = worksite(&folder);
    floor(&store, 1).expect("floor");
    job(&store, 1, "kestrel").expect("job");
    let (lead, id) = (floor_agent(1), AgentId::mint(1));
    let (held, assigned) = (ready(&store, "held"), ready(&store, "assigned"));
    let to = AssignTicket {
        job_id: JobId::mint(1),
        text: None,
        rules: vec![],
        limits: vec![],
        blueprint: None,
        seen_holder: None,
        key: None,
    };
    for number in [held, assigned] {
        store
            .assign_ticket(&Human, &repo(), number, &to, HandIn::Commit, 25)
            .expect("assign");
    }
    start(&store, 1, &id);
    moved(&store, &operator(1), held, TicketAction::Claim);

    assert_eq!(
        refused(store.check_may_ask(&Human, &lead, Wish::Close)),
        Conflict
    );
    assert_eq!(
        refused(store.close_agent(&Human, &lead, None, 40)),
        Conflict
    );
    assert_eq!(store.check_may_ask(&Human, &id, Wish::Close), Ok(()));
    let closed = store
        .close_agent(&Human, &id, Some("the copy is gone"), 40)
        .expect("close");
    let run = Run::Closed {
        note: Some("the copy is gone".into()),
        at: 40,
    };
    assert_eq!((&closed.run, closed.holds.len()), (&run, 0));
    assert_eq!(store.identify("session 1", 41), Ok(None));
    for number in [held, assigned] {
        let ticket = store.ticket(&Human, &repo(), number).expect("read").ticket;
        assert_eq!(
            (ticket.state, ticket.assigned_to),
            (TicketState::Ready, None)
        );
    }

    // Closed is the end of it, whatever arrives late.
    let times = announced(&store, &id, || {
        store
            .agent_ended(&id, "late news", (ProgramEnd::Exited(0), 50), 50)
            .expect("late");
    });
    assert_eq!(times, 0);
    let again = store.close_agent(&Human, &id, Some("twice"), 50);
    assert_eq!(again.expect("again").run, run);
    assert_eq!(refused(store.run_again(&Human, &id, 50)), Conflict);
    let open = |closed| store.agents(None, closed).expect("list").len();
    assert_eq!((open(false), open(true)), (1, 2));

    store
        .close_agent(&Human, &lead, None, 60)
        .expect("the floor");
    assert_eq!(open(false), 0);
    let (next, new) = floor(&store, 2).expect("a new floor");
    assert!(new && next.id == floor_agent(2));
    job(&store, 2, "kestrel").expect("the name is free again");
}
