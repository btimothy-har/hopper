//! A write that fails half-way leaves nothing behind. Each write here is made to fail at every statement it runs that
//! touches a table, one after the other, and the whole database is compared before and after.

mod common;

use common::*;
use hopper_domain::Caller::Human;
use hopper_domain::blueprints::{Outcome, Stage, StepKind};
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::deliveries::Ending;
use hopper_domain::fleet::JobLevel;
use hopper_domain::fleet::Trouble;
use hopper_domain::leftovers::{Change, Thing, Touch};
use hopper_domain::outbox::{OutboxNumber, Outcome as Ran, Place, STOP_FOR, Unsure};
use hopper_domain::tickets::{CloseReason, HandIn};
use hopper_domain::{AgentId, FloorId, JobId, SessionId};
use hopper_protocol::*;
use hopper_store::{
    AgentRecord, Ended, NewFolder, NewText, NewToken, NewVersion, Run, Store, StoreError, Told,
    WriteEntry,
};
use rusqlite::Connection;
use rusqlite::types::Value;

fn tables(db: &Connection) -> Vec<String> {
    db.prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
        .expect("tables")
}

fn dump(db: &Connection) -> Vec<(String, Vec<Vec<Value>>)> {
    let mut all = tables(db);
    all.push("sqlite_sequence".into());
    all.into_iter()
        .map(|table| {
            let mut query = db
                .prepare(&format!("SELECT * FROM {table}"))
                .expect("query");
            let width = query.column_count();
            let rows = query
                .query_map([], |r| (0..width).map(|i| r.get(i)).collect())
                .and_then(Iterator::collect)
                .expect("rows");
            (table, rows)
        })
        .collect()
}

type Work = (&'static str, fn(&Store) -> Result<(), StoreError>);

const WRITES: &[Work] = &[
    ("file", |s| {
        let new = FileTicket {
            parent: Some(hopper_domain::tickets::TicketNumber(1)),
            waits_for: vec![hopper_domain::tickets::TicketNumber(1)],
            labels: vec!["new-label".into()],
            ..wanted("x")
        };
        s.file_ticket(&Human, &new, 0, 50).map(drop)
    }),
    ("claim", |s| {
        let mut claim = act(TicketAction::Claim, "");
        claim.branch = Some("job/x".into());
        s.act_on_ticket(&operator(1), &repo(), number(2), &claim, 50)
            .map(drop)
    }),
    ("rerank", |s| {
        let rerank = act(TicketAction::Rerank { rank: 1 }, "");
        s.act_on_ticket(&Human, &repo(), number(4), &rerank, 50)
            .map(drop)
    }),
    ("close", |s| {
        let reason = CloseReason::Dropped;
        let close = act(TicketAction::Close { reason }, "no");
        s.act_on_ticket(&Human, &repo(), number(3), &close, 50)
            .map(drop)
    }),
    ("session end", |s| {
        s.release_held_by(&AgentId::mint(2), 50).map(drop)
    }),
    ("edit", |s| {
        let edit = EditTicket {
            title: Some("y".into()),
            body: Some("z".into()),
            parent: Some(Some(number(1))),
            waits_for: Some(vec![number(3)]),
            labels: Some(vec!["another".into()]),
        };
        s.edit_ticket(&Human, &repo(), number(2), &edit, 0, 50)
            .map(drop)
    }),
    ("assign", |s| {
        let to = AssignTicket {
            job_id: JobId::mint(1),
            text: Some("please".into()),
            rules: vec![],
            limits: vec![],
            blueprint: None,
            seen_holder: None,
            key: None,
        };
        s.assign_ticket(&Human, &repo(), number(2), &to, HandIn::Commit, 50)
            .map(drop)
    }),
    ("withdraw", |s| {
        s.withdraw_assignment(&Human, &repo(), number(3), 50)
            .map(drop)
    }),
    ("post", |s| {
        let post = WritePost {
            text: "hi".into(),
            key: None,
            mentions: vec![AgentId::mint(0xd1)],
            attachments: vec![],
        };
        s.write_post(&Human, 1, &post, 50).map(drop)
    }),
    ("start a session", |s| {
        let token = NewToken {
            id: hopper_domain::TokenId::mint(9),
            secret: "a session",
        };
        s.start_session(&SessionId::mint(9), &AgentId::mint(3), "one", &token, 50)
    }),
    ("take a post", |s| s.take(&SessionId::mint(1), "second", 50)),
    ("end a turn", |s| {
        let ended = Ended {
            posts: &["first"],
            how: Ending::Finished,
        };
        s.end_turn(&SessionId::mint(1), &ended, 50)
    }),
    ("tell of an operator that stopped", |s| {
        s.operator_stopped(&AgentId::mint(2), Trouble::Idle, "", 50)
    }),
    ("say how many wait", |s| {
        s.next_post(&SessionId::mint(2), &[], "again", 50).map(drop)
    }),
    ("see how many wait", |s| {
        s.take(&SessionId::mint(2), "count", 50)
    }),
    ("read what waits", |s| {
        s.take_new(&SessionId::mint(2), "call", 50).map(drop)
    }),
    ("open a floor", |s| {
        let ids = (&hopper_domain::FloorId::mint(9), &floor_agent(9));
        s.open_floor(&Human, &key("/work/empty"), ids, 50).map(drop)
    }),
    ("open a job", |s| {
        let ids = (&JobId::mint(9), &AgentId::mint(9));
        s.open_job(&Human, &repo(), ("new", JobLevel::High), ids, 50)
            .map(drop)
    }),
    ("an agent ends", |s| {
        s.agent_ended(
            &AgentId::mint(1),
            "it crashed",
            (ProgramEnd::Exited(0), 50),
            50,
        )
    }),
    ("close an agent", |s| {
        s.close_agent(&Human, &AgentId::mint(2), Some("gone"), 50)
            .map(drop)
    }),
    ("open a channel", |s| {
        let new = OpenChannel {
            worksite: repo(),
            name: "x".into(),
            description: String::new(),
        };
        s.open_channel(&Human, &new, 50).map(drop)
    }),
    ("file a blueprint", |s| {
        file_blueprint(s, 1, &[number(8)], &[StepKind::Build], 50).map(drop)
    }),
    ("end a step", |s| {
        s.end_blueprint_step(&operator(2), (1, "did it"), "tree", 50)
            .map(drop)
    }),
    ("stop a blueprint", |s| {
        let stop = ActOnBlueprint::Stop { text: "no".into() };
        s.act_on_blueprint(&Human, 1, &stop, "", Told::ByPost, 50)
            .map(drop)
    }),
    ("add a worksite", |s| {
        let new = AddWorksite {
            key: key("/work/new"),
            label: None,
        };
        s.add_worksite(&Human, &new, 50).map(drop)
    }),
    ("change a worksite's folder", |s| {
        let runs = |agent: &AgentRecord| matches!(agent.run, Run::Running { .. });
        let open = s.agents(Some(&other()), false)?;
        let open: Vec<_> = open
            .iter()
            .map(|agent| {
                (
                    agent.id.clone(),
                    runs(agent).then(|| "what runs".to_owned()),
                )
            })
            .collect();
        let wanted = NewFolder {
            worksite: &other(),
            folder: &key("/work/renamed"),
            label: Some("Renamed"),
            open: &open,
            repository: Some(("/work/renamed", &["/work/other".to_owned()])),
            left_checkout: None,
        };
        s.change_folder(&Human, &wanted, || Ok(()), 50)?;
        // The restart was noted with the folder: whoever reads one finds the other.
        let asked = s.agents(Some(&key("/work/renamed")), false)?;
        let asked = asked.iter().filter(|agent| agent.asked.is_some()).count();
        assert_eq!(asked, 1);
        Ok(())
    }),
    ("write a note", |s| {
        let new = WriteEntry {
            text: "x".into(),
            evidence: None,
            standing_rule: false,
            key: None,
        };
        s.write_entry(&foreman(1), &FloorId::mint(1), &new, 50)
            .map(drop)
    }),
    ("a check fails", |s| {
        let failed = Outcome::Failed("x".into());
        s.blueprint_checked(2, 1, (&failed, &[], None), "tree", Told::ByPost, 50)
            .map(drop)
    }),
    ("file a text", |s| {
        let new = NewText {
            ticket: number(1),
            content: &content("x"),
            key: None,
        };
        s.file_text(&operator(1), &new, 50).map(drop)
    }),
    ("file its next version", |s| {
        let content = content("x");
        let new = NewVersion {
            on: 1,
            content: &content,
            key: None,
        };
        s.file_next_version(&operator(1), &repo(), OutboxNumber(1), &new, 50)
            .map(drop)
    }),
    ("edit a text", |s| {
        let edit = ActOnText::Edit {
            on: 1,
            text: "x".into(),
            remarks: vec![],
        };
        decided(s, OutboxNumber(1), &edit, 50).map(drop)
    }),
    ("take a text back", |s| {
        s.take_back_text(&operator(1), &repo(), OutboxNumber(1), 50)
            .map(drop)
    }),
    ("comment on a text", |s| {
        s.write_text_comment(&Human, &repo(), OutboxNumber(1), &on_a_text("x"), 50)
            .map(drop)
    }),
    ("change a comment on a text", |s| {
        s.edit_text_comment(&Human, &repo(), (OutboxNumber(1), 1), "x", 50)
            .map(drop)
    }),
    ("take back a comment on a text", |s| {
        s.take_back_text_comment(&Human, &repo(), (OutboxNumber(1), 1), 50)
    }),
    ("send a text back", |s| {
        decided(s, OutboxNumber(1), &ActOnText::SendBack, 50).map(drop)
    }),
    ("say no to a text", |s| {
        let no = ActOnText::Refuse { why: "no".into() };
        decided(s, OutboxNumber(1), &no, 50).map(drop)
    }),
    ("approve a text", |s| {
        let yes = ActOnText::Approve {
            version: 1,
            approvals: 0,
        };
        decided(s, OutboxNumber(4), &yes, 50).map(drop)
    }),
    ("stop a text", |s| {
        decided(s, OutboxNumber(2), &ActOnText::Stop, 50).map(drop)
    }),
    ("start a sending", |s| {
        let due = s.due_texts()?.remove(0);
        let sent = s.start_sending(due.text, due.approval, due.at)?;
        assert!(sent.is_some());
        Ok(())
    }),
    ("end a sending", |s| {
        let outcome = Ran::Ended {
            code: 1,
            said: "x".into(),
        };
        s.end_sending(3, 1, outcome, 50)
    }),
    ("interrupt the sendings", |s| s.interrupt_sendings(50)),
    ("say whether a text was sent", |s| {
        let settle = ActOnText::Settle {
            approvals: 1,
            was_sent: true,
        };
        decided(s, OutboxNumber(5), &settle, 50).map(drop)
    }),
    ("use a link", |s| {
        let browser = NewToken {
            id: hopper_domain::TokenId::mint(8),
            secret: "browser",
        };
        s.use_link("link", &browser, 50)
    }),
];

fn number(n: u32) -> hopper_domain::tickets::TicketNumber {
    hopper_domain::tickets::TicketNumber(n)
}

fn on_a_text(text: &str) -> KeepTextComment {
    KeepTextComment {
        version: 1,
        place: Place::Text { first: 1, last: 1 },
        text: text.into(),
        key: None,
    }
}

/// Text 1 waits with a comment that was not sent, 2 is approved, 3 is being sent, 4 waits, and of 5 nobody knows whether
/// it was sent. The row of each is its number.
fn fill_outbox(store: &Store) {
    for n in 1..=5 {
        let text = put_out(store, &operator(1), number(1), "words");
        assert_eq!(text, OutboxNumber(n));
    }
    store
        .write_text_comment(&Human, &repo(), OutboxNumber(1), &on_a_text("Why?"), 40)
        .expect("a comment");
    for n in [3, 5, 2] {
        let yes = ActOnText::Approve {
            version: 1,
            approvals: 0,
        };
        decided(store, OutboxNumber(n), &yes, 40).expect("approved");
        if n != 2 {
            let started = store.start_sending(n.into(), 1, 40 + STOP_FOR);
            assert!(started.expect("starts").is_some());
        }
    }
    let outcome = Ran::Lost {
        because: Unsure::TookTooLong,
        said: String::new(),
    };
    store.end_sending(5, 1, outcome, 41).expect("ends");
}

/// Ticket 1 is new. 2, 3 and 4 are ready, and 3 is assigned. 5 and 6 are held by job 2, which has a blueprint for them,
/// 7 by job 3, whose blueprint is being checked, and 8 by job 1. One worksite has no floor.
fn fill(store: &Store) {
    crew(store);
    let empty = AddWorksite {
        key: key("/work/empty"),
        label: None,
    };
    store.add_worksite(&Human, &empty, 1).expect("worksite");
    file(store, "parent");
    for title in ["b", "c", "d", "e", "f"] {
        ready(store, title);
    }
    for n in [5, 6] {
        moved(store, &operator(2), number(n), TicketAction::Claim);
    }
    let to = AssignTicket {
        job_id: JobId::mint(1),
        text: None,
        rules: vec![],
        limits: vec![],
        blueprint: None,
        seen_holder: None,
        key: None,
    };
    store
        .assign_ticket(&Human, &repo(), number(3), &to, HandIn::Commit, 40)
        .expect("assign");
    file_blueprint(store, 2, &[number(5), number(6)], &[StepKind::Build], 40).expect("a blueprint");
    for (job, title) in [(3, "g"), (1, "h")] {
        let ticket = ready(store, title);
        moved(store, &operator(job), ticket, TicketAction::Claim);
    }
    file_blueprint(store, 3, &[number(7)], &[StepKind::Build], 40).expect("a blueprint");
    let checking = store.end_blueprint_step(&operator(3), (1, "did it"), "tree", 40);
    assert_eq!(
        checking.expect("ends").blueprint.blueprint.stage,
        Stage::Checking { check: 1 }
    );
    let link = NewToken {
        id: hopper_domain::TokenId::mint(7),
        secret: "link",
    };
    store.add_link(&link, 40).expect("link");
    // Job 2 runs, has asked the person something, has taken one post and was handed another.
    let session = SessionId::mint(1);
    let token = NewToken {
        id: hopper_domain::TokenId::mint(1),
        secret: "running",
    };
    store
        .start_session(&session, &AgentId::mint(2), "one", &token, 40)
        .expect("start");
    let about = store.ticket(&Human, &repo(), number(5)).expect("a ticket");
    for mark in ["first", "second"] {
        let post = WritePost {
            text: mark.into(),
            key: None,
            mentions: vec![],
            attachments: vec![],
        };
        store
            .write_post(&Human, about.ticket.conversation_id, &post, 40)
            .expect("post");
        store.next_post(&session, &[], mark, 40).expect("next");
        if mark == "first" {
            store.take(&session, mark, 40).expect("take");
        }
    }
    // The foreman runs, and was told how many updates wait.
    let session = SessionId::mint(2);
    let token = NewToken {
        id: hopper_domain::TokenId::mint(2),
        secret: "running too",
    };
    store
        .start_session(&session, &floor_agent(1), "one", &token, 40)
        .expect("start");
    store.next_post(&session, &[], "count", 40).expect("next");
    // In the other worksite one job runs, and nobody is being started.
    let token = NewToken {
        id: hopper_domain::TokenId::mint(3),
        secret: "running there",
    };
    store
        .start_session(&SessionId::mint(3), &AgentId::mint(5), "one", &token, 40)
        .expect("start");
    for agent in [AgentId::mint(6), floor_agent(3)] {
        store
            .agent_ended(&agent, "It was cut off", (ProgramEnd::Exited(0), 40), 40)
            .expect("ended");
    }
    let branch = Touch {
        repository: "/work/other".into(),
        thing: Thing::Branch("job/x".into()),
        change: Change::Made,
        job: None,
        session: None,
        at: 40,
    };
    store.touched(&[branch]).expect("noted");
}

#[test]
fn a_write_that_fails_anywhere_leaves_nothing_behind() {
    let folder = Folder::new();
    let store = folder.open();
    fill(&store);
    fill_outbox(&store);
    let raw = folder.raw();
    let before = dump(&raw);
    let mut failures = 0;
    for (name, work) in WRITES {
        let mut failed_here = 0;
        for table in tables(&raw) {
            for event in ["INSERT", "UPDATE", "DELETE"] {
                raw.execute_batch(&format!(
                    "CREATE TRIGGER fail AFTER {event} ON {table} BEGIN SELECT RAISE(ABORT, 'planted'); END"
                ))
                .expect("plant");
                let result = work(&store);
                let after = {
                    raw.execute_batch("DROP TRIGGER fail").expect("remove");
                    dump(&raw)
                };
                match result {
                    Err(StoreError::Broken(why)) => {
                        assert!(why.contains("planted"), "{name}: {why}");
                        assert!(after == before, "{name}: {event} on {table} left something");
                        failed_here += 1;
                    }
                    Err(refused) => panic!("{name}: {refused}"),
                    // It never does this to that table, so it went through. Put the old state back.
                    Ok(()) => rewind(&raw, &before),
                }
            }
        }
        assert!(failed_here > 0, "{name} never failed");
        failures += failed_here;
    }
    assert!(failures > 30, "only {failures} failures were planted");
}

/// Writes a dump back over whatever is there.
fn rewind(db: &Connection, to: &[(String, Vec<Vec<Value>>)]) {
    db.execute_batch("PRAGMA foreign_keys = OFF; BEGIN IMMEDIATE")
        .expect("begin");
    for (table, _) in to {
        db.execute(&format!("DELETE FROM {table}"), [])
            .expect("clear");
    }
    for (table, rows) in to {
        for row in rows {
            let marks = vec!["?"; row.len()].join(", ");
            db.prepare_cached(&format!("INSERT INTO {table} VALUES ({marks})"))
                .and_then(|mut q| q.execute(rusqlite::params_from_iter(row)))
                .expect("refill");
        }
        if table != "sqlite_sequence" {
            // Filling a table moves its sequence, and the dump has the right one, which comes last.
            db.execute("DELETE FROM sqlite_sequence", [])
                .expect("clear");
        }
    }
    db.execute_batch("COMMIT; PRAGMA foreign_keys = ON")
        .expect("commit");
}
