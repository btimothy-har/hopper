//! Blueprints as they are kept: one for a job at a time, checked by number, and told to whoever has to know.

mod common;

use common::*;
use hopper_domain::RefusalKind::{Conflict, Forbidden, NotFound};
use hopper_domain::blueprints::{
    Change, Check, Evidence, Finding, Holding, ItemAnswer, ItemId, ItemState, Judged, Outcome,
    Report, Seen, Spent, Stage, StepKind, came_of,
};
use hopper_domain::tickets::{BlueprintChoice, HandIn, TicketNumber, TicketState};
use hopper_domain::{AgentId, Caller::Human, FloorId, JobId, WorksiteKey};
use hopper_protocol::*;
use hopper_store::{Assigned, CopyRecord, Store, StoreError, Told, WriteEntry};

/// Job 1 holds a ticket and has a working copy.
fn start(store: &Store) -> TicketNumber {
    crew(store);
    let copy = CopyRecord {
        path: "/copies/1".into(),
        branch: "job/1".into(),
        base: "refs/heads/main".into(),
        subfolder: None,
    };
    store
        .keep_copy(&JobId::mint(1), &copy, None, 5)
        .expect("a copy");
    let number = ready(store, "work");
    moved(store, &operator(1), number, TicketAction::Claim);
    number
}

/// A store of 0.1.0 in which a check was run, as it was written then.
#[test]
fn a_check_from_before_times_were_kept_has_none() {
    let folder = Folder::new();
    let old = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../hopper/tests/binary/older/store-0.1.0.db"
    );
    std::fs::copy(old, folder.db()).expect("a store");
    let body = r#"{"goals":["g"],"tickets":[1],"steps":[{"kind":"build","goal":"add","criteria":["c"],
        "result":"did","looks":1,"look_due":false,"items":[],"checks":[{"number":1,"used":[]}],
        "ended":{"how":"passed"}}],"stage":"finished","count":1}"#;
    let (floor, job, agent) = (FloorId::mint(1), JobId::mint(1), AgentId::mint(1));
    let (floor, job, agent) = (floor.as_str(), job.as_str(), agent.as_str());
    let db = folder.raw();
    db.execute_batch(&format!(
        "INSERT INTO worksites (key, label, added_at) VALUES ('/work/repo', 'repo', 1);
         INSERT INTO floors (id, worksite, created_at) VALUES ('{floor}', '/work/repo', 1);
         INSERT INTO jobs (id, floor_id, name, created_at) VALUES ('{job}', '{floor}', 'swift', 1);
         INSERT INTO agents (id, kind, floor_id, job_id, created_at)
         VALUES ('{agent}', 'operator', '{floor}', '{job}', 1);
         INSERT INTO blueprints (job_id, stage, body, start_tree, step_tree, created_at, updated_at)
         VALUES ('{job}', 'finished', '{body}', 'a', 'b', 1, 1);"
    ))
    .expect("what it had");
    drop(db);

    let blueprint = folder.open().blueprint(&Human, 1).expect("reads").blueprint;
    let run = &blueprint.steps[0].checks[0];
    assert_eq!(
        (run.started_at, run.ended_at, run.limit_ms),
        (None, None, None)
    );
    let spent: Vec<Spent> = blueprint
        .looks(1_000_000)
        .iter()
        .map(|one| one.spent)
        .collect();
    assert_eq!(spent, [Spent::NotKept]);
}

fn end(store: &Store, tree: &str) -> Blueprint {
    let blueprint = store.blueprint_of(&operator(1), &AgentId::mint(1));
    let open = blueprint.expect("a blueprint").blueprint.open_step();
    let step = open.expect("an open step") + 1;
    let ended = store.end_blueprint_step(&operator(1), (step, "did it"), tree, 40);
    ended.expect("ends").blueprint
}

fn checked(store: &Store, blueprint: &Blueprint, report: Report, tree: &str) -> Blueprint {
    let Stage::Checking { check } = blueprint.blueprint.stage else {
        panic!("not being checked: {:?}", blueprint.blueprint.stage);
    };
    let outcome = Outcome::Reported(report);
    let after = store.blueprint_checked(
        blueprint.id,
        check,
        (&outcome, &[], None),
        tree,
        Told::ByPost,
        50,
    );
    after.expect("takes it").expect("it waits for this check")
}

fn found(what: &str) -> Report {
    Report {
        breaks: vec![Finding {
            wrong: what.into(),
            evidence: Evidence {
                seen: Seen::Reproduced,
                how: "run it".into(),
            },
        }],
        ..all_holds()
    }
}

/// About the only criterion and the only goal.
fn all_holds() -> Report {
    let holds = vec![Judged {
        number: 1,
        holding: Holding::Holds,
        how: "ran it".into(),
    }];
    Report {
        criteria: holds.clone(),
        goals: holds,
        ..Report::default()
    }
}

/// What Hopper told an agent in its direct line.
fn told(store: &Store, agent: &AgentId) -> Vec<String> {
    let line = store.agent(agent).expect("an agent").conversation_id;
    let posts = store.posts(&Human, line, None, None).expect("posts").posts;
    for post in &posts {
        assert_eq!((&post.author, post.receipts.len()), (&Person::Program, 1));
    }
    posts.into_iter().map(|post| post.text).collect()
}

fn hold(blueprint: &Blueprint) -> u32 {
    match blueprint.blueprint.stage {
        Stage::Held { hold, .. } => hold,
        ref other => panic!("not held: {other:?}"),
    }
}

#[test]
fn a_step_is_measured_from_where_it_began_and_a_blueprint_keeps_what_was_found() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let filed = file_blueprint(
        &store,
        1,
        &[ticket],
        &[StepKind::Design, StepKind::Build],
        30,
    );
    let filed = filed.expect("a blueprint");
    assert_eq!(store.due_check(filed.id), Ok(None));

    let design = end(&store, "ignored");
    let due = store.due_check(design.id).expect("reads").expect("due");
    assert_eq!((due.check, due.step_tree.as_str()), (1, "start"));
    assert_eq!(due.copy.path, "/copies/1");
    let after = checked(&store, &design, found("no example"), "seen");
    assert_eq!(after.blueprint.stage, Stage::Working);

    // A step that goes on is measured from the same start.
    let fix = [(
        ItemId::Blocking(1),
        ItemAnswer::Fixed,
        "added one".to_owned(),
    )];
    store
        .answer_blueprint_items(&operator(1), &fix, 45)
        .expect("answers");
    let again = end(&store, "later");
    assert_eq!(store.due_checks().expect("reads")[0].step_tree, "start");
    let report = Report {
        fixes: vec![hopper_domain::blueprints::Fix {
            item: ItemId::Blocking(1),
            fixed: true,
            remark: "yes".into(),
        }],
        ..all_holds()
    };
    let passed = checked(&store, &again, report, "designed");
    assert_eq!(
        passed.blueprint.steps[0].items[0].state,
        ItemState::Resolved
    );
    let build = end(&store, "ignored");
    let due = store.due_check(build.id).expect("reads").expect("due");
    assert_eq!(
        (due.step_tree.as_str(), due.end_tree.as_str()),
        ("designed", "ignored")
    );
    assert_eq!(due.start_tree, "base");

    // All of it is still there for the next server.
    drop(store);
    let store = folder.open();
    assert_eq!(store.due_checks().expect("reads"), [due]);
    assert_eq!(store.blueprint(&Human, build.id), Ok(build));
}

#[test]
fn a_step_is_handed_in_by_its_number() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let steps = [StepKind::Design, StepKind::Build];
    let filed = file_blueprint(&store, 1, &[ticket], &steps, 30).expect("a blueprint");
    let hand_in = |step| store.end_blueprint_step(&operator(1), (step, "did it"), "t", 40);
    // Whether it was new, and what its operator is told. A check that runs has told nothing yet.
    let answer = |step| {
        let done = hand_in(step).expect("an answer");
        (done.is_new, came_of(&done.blueprint.blueprint, step))
    };
    let before = |words: &str| (false, Some(words.to_owned()));
    let says = |step| match hand_in(step) {
        Err(StoreError::Refused(refusal)) => refusal.message,
        other => panic!("not refused: {other:?}"),
    };
    let now = || store.blueprint(&Human, filed.id).expect("reads");

    assert_eq!(says(2), "Step 1 is open, not step 2.");
    for none in [0, 3] {
        assert!(says(none).contains("no step with that number"));
    }
    assert_eq!(now(), filed);

    assert_eq!(answer(1), (true, None));
    let checking = now();
    assert_eq!(answer(1), (false, None));
    assert_eq!(
        says(2),
        "Step 1 is still being checked. Call end_step for step 1 to wait for the result."
    );
    assert_eq!(now(), checking);

    let open = checked(&store, &checking, all_holds(), "t");
    let passed = "Step 1 passed its check. Step 2 is open.";
    assert_eq!(answer(1), before(passed));
    assert_eq!(now(), open);

    assert_eq!(answer(2), (true, None));
    assert_eq!(answer(1), before(passed));
    let finished = checked(&store, &now(), all_holds(), "t");
    let last = "Step 2 passed its check. The blueprint is finished, so finish its tickets.";
    assert_eq!(answer(2), before(last));
    assert_eq!(now(), finished);
}

#[test]
fn a_step_answers_with_what_was_found_until_its_operator_answers_an_item() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    file_blueprint(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a blueprint");
    let hand_in = || store.end_blueprint_step(&operator(1), (1, "did it"), "t", 40);
    let report = Report {
        breaks: [found("this"), found("that")]
            .map(|one| one.breaks[0].clone())
            .into(),
        ..all_holds()
    };
    let after = checked(&store, &end(&store, "t"), report, "t");
    // The answer may have been lost, and then the same call comes again.
    let again = hand_in().expect("an answer");
    assert_eq!((&again.blueprint, again.is_new), (&after, false));
    let words = came_of(&again.blueprint.blueprint, 1).expect("words");
    assert!(words.starts_with("The check of step 1 found something. "));

    let fix = [(ItemId::Blocking(1), ItemAnswer::Fixed, "done".to_owned())];
    let answered = store.answer_blueprint_items(&operator(1), &fix, 45);
    answered.expect("answers");
    let Err(StoreError::Refused(refusal)) = hand_in() else {
        panic!("handed in with an item that is open");
    };
    assert_eq!(refusal.message, "answer B2 first with answer_items");
}

#[test]
fn a_step_is_not_handed_in_while_a_change_waits_and_answers_with_its_own_hold() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let filed = file_blueprint(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a blueprint");
    let hand_in = || store.end_blueprint_step(&operator(1), (1, "did it"), "t", 40);
    let change = Change {
        reason: "other".into(),
        criteria: Some(vec!["else".into()]),
        ..Change::default()
    };
    let asked = store.change_blueprint(&operator(1), &change, 35);
    let asked = asked.expect("held for the change");
    let Err(StoreError::Refused(refusal)) = hand_in() else {
        panic!("handed in while a change waits");
    };
    assert!(refusal.message.contains("held"), "{}", refusal.message);
    assert_eq!(store.blueprint(&Human, filed.id), Ok(asked.clone()));

    let refuse = ActOnBlueprint::Refuse {
        hold: hold(&asked),
        text: "no".into(),
    };
    let refused = store.act_on_blueprint(&Human, filed.id, &refuse, "t", Told::ByPost, 36);
    refused.expect("goes on");
    let checking = hand_in().expect("handed in").blueprint;
    let failed = Outcome::Failed("it took too long".into());
    let held = store.blueprint_checked(checking.id, 2, (&failed, &[], None), "t", Told::ByPost, 50);
    let held = held.expect("takes it").expect("due");
    let again = hand_in().expect("an answer");
    assert_eq!((&again.blueprint, again.is_new), (&held, false));
    let words = came_of(&again.blueprint.blueprint, 1).expect("words");
    assert!(words.starts_with("Step 1 did not pass: "), "{words}");
}

#[test]
fn a_job_has_one_open_blueprint_and_its_tickets_wait_for_it() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let free = ready(&store, "not claimed");
    assert_eq!(
        refused(file_blueprint(&store, 1, &[free], &[StepKind::Build], 30)),
        Conflict
    );
    assert_eq!(
        refused(store.end_blueprint_step(&operator(1), (1, "x"), "t", 30)),
        Conflict
    );
    let blueprint =
        file_blueprint(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a blueprint");
    assert_eq!(
        refused(file_blueprint(&store, 1, &[ticket], &[StepKind::Build], 31)),
        Conflict
    );

    let finish = act(TicketAction::Finish, "done");
    let try_it = || store.act_on_ticket(&operator(1), &repo(), ticket, &finish, 32);
    assert_eq!(refused(try_it()), Conflict);
    checked(&store, &end(&store, "t"), all_holds(), "t");
    assert_eq!(try_it().expect("finished").state, TicketState::Done);

    moved(&store, &operator(1), free, TicketAction::Claim);
    let next =
        file_blueprint(&store, 1, &[free], &[StepKind::Build], 60).expect("another blueprint");
    let ids = |worksite: Option<WorksiteKey>, agent: Option<AgentId>, over| {
        let all = store
            .blueprints(worksite.as_ref(), agent.as_ref(), over)
            .expect("lists");
        all.iter().map(|blueprint| blueprint.id).collect::<Vec<_>>()
    };
    assert_eq!(ids(None, None, false), [next.id]);
    assert_eq!(
        ids(Some(repo()), Some(AgentId::mint(1)), true),
        [next.id, blueprint.id]
    );
    assert_eq!(ids(Some(other()), None, true), [0; 0]);
    assert_eq!(ids(None, Some(AgentId::mint(2)), true), [0; 0]);
    assert_eq!(
        refused(store.blueprints(Some(&key("/nowhere")), None, true)),
        NotFound
    );
}

#[test]
fn a_held_blueprint_waits_for_the_person_or_its_own_foreman() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let blueprint =
        file_blueprint(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a blueprint");
    let checking = end(&store, "t");
    let failed = Outcome::Failed("it took too long".into());
    let held =
        store.blueprint_checked(blueprint.id, 1, (&failed, &[], None), "t", Told::ByPost, 50);
    let held = held.expect("takes it").expect("due");
    assert_eq!(
        store.blueprint_checked(blueprint.id, 1, (&failed, &[], None), "t", Told::ByPost, 51),
        Ok(None)
    );
    let mut steps = checking.blueprint.steps;
    steps[0].checks.push(Check {
        number: 1,
        used: vec![],
        started_at: None,
        ended_at: Some(50),
        limit_ms: None,
    });
    assert_eq!(steps, held.blueprint.steps);
    assert_eq!(told(&store, &AgentId::mint(1)), [""; 0]);
    let heard = told(&store, &floor_agent(1));
    assert!(
        heard.len() == 1 && heard[0].contains("job-1 is held"),
        "{heard:?}"
    );
    assert_eq!(told(&store, &floor_agent(2)), [""; 0]);

    let go_on = ActOnBlueprint::Continue {
        hold: hold(&held),
        text: String::new(),
    };
    let answer = |who: &_, what: &ActOnBlueprint| {
        store.act_on_blueprint(who, blueprint.id, what, "now", Told::ByPost, 60)
    };
    for stranger in [operator(1), operator(2), foreman(2)] {
        assert_eq!(refused(answer(&stranger, &go_on)), Forbidden);
    }
    let again = answer(&foreman(1), &go_on).expect("checked again");
    assert_eq!(again.blueprint.stage, Stage::Checking { check: 3 });
    // A result of the first check comes too late for the third.
    assert_eq!(
        store.blueprint_checked(blueprint.id, 1, (&failed, &[], None), "t", Told::ByPost, 61),
        Ok(None)
    );
    assert_eq!(refused(answer(&Human, &go_on)), Conflict);
    let words = told(&store, &AgentId::mint(1));
    assert!(
        words[0].starts_with("The Foreman had the blueprint go on"),
        "{words:?}"
    );

    let stop = ActOnBlueprint::Stop {
        text: "not needed".into(),
    };
    assert_eq!(refused(answer(&operator(1), &stop)), Forbidden);
    let stopped = answer(&Human, &stop).expect("stops");
    assert!(matches!(stopped.blueprint.stage, Stage::Stopped { .. }));
    assert_eq!(
        store.blueprint_checked(blueprint.id, 3, (&failed, &[], None), "t", Told::ByPost, 70),
        Ok(None)
    );
    let words = told(&store, &AgentId::mint(1));
    assert!(words[1].contains("not needed"), "{words:?}");
    assert_eq!(refused(answer(&Human, &stop)), Conflict);
}

#[test]
fn a_blueprint_is_read_by_those_who_work_with_it() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let one = AgentId::mint(1);
    assert_eq!(refused(store.blueprint_of(&operator(1), &one)), NotFound);
    let blueprint =
        file_blueprint(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a blueprint");
    for (who, may) in [
        (Human, true),
        (foreman(1), true),
        (operator(1), true),
        (operator(2), false),
        (foreman(2), false),
    ] {
        assert_eq!(store.blueprint(&who, blueprint.id).is_ok(), may, "{who:?}");
        assert_eq!(store.blueprint_of(&who, &one).is_ok(), may, "{who:?}");
    }
    assert_eq!(refused(store.blueprint(&Human, 99)), NotFound);
    let change = Change {
        reason: "why".into(),
        later_steps: Some(vec![]),
        ..Change::default()
    };
    assert_eq!(
        refused(store.change_blueprint(&Human, &change, 31)),
        Forbidden
    );
}

#[test]
fn a_blueprint_ends_with_its_job() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let blueprint =
        file_blueprint(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a blueprint");
    end(&store, "t");
    let before = store.changes_after(None).expect("feed").cursor;
    let closed = store.close_agent(&Human, &AgentId::mint(1), None, 60);
    closed.expect("closes");
    let after = store.blueprint(&Human, blueprint.id).expect("reads");
    assert!(matches!(after.blueprint.stage, Stage::Stopped { .. }));
    assert_eq!(store.due_checks(), Ok(vec![]));
    let feed = store.changes_after(Some(before)).expect("feed").changes;
    let told = ChangeBody::BlueprintChanged {
        blueprint_id: blueprint.id,
    };
    assert_eq!(feed.iter().filter(|c| c.body == told).count(), 1);
}

#[test]
fn a_later_blueprint_is_measured_from_what_the_last_checker_saw() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    let filed =
        |now| file_blueprint(&store, 1, &[ticket], &[StepKind::Build], now).expect("a blueprint");
    let from = |blueprint: &Blueprint| {
        let due = store.due_check(blueprint.id).expect("reads");
        due.expect("due").start_tree
    };
    filed(30);
    let first = end(&store, "built");
    assert_eq!(from(&first), "base");
    checked(&store, &first, all_holds(), "built");

    // What a stopped blueprint left behind was checked by nobody, so the one after it starts at the same place.
    let second = filed(60);
    store
        .act_on_blueprint(
            &Human,
            second.id,
            &ActOnBlueprint::Stop { text: "no".into() },
            "half",
            Told::ByPost,
            61,
        )
        .expect("stops");
    filed(70);
    assert_eq!(from(&end(&store, "rebuilt")), "built");
}

#[test]
fn a_blueprint_that_was_stored_before_findings_had_evidence_still_opens_and_goes_on() {
    let folder = Folder::new();
    let store = folder.open();
    let ticket = start(&store);
    file_blueprint(&store, 1, &[ticket], &[StepKind::Build], 30).expect("a blueprint");
    let ended = end(&store, "built");
    checked(&store, &ended, found("no example"), "built");
    let raw = folder.raw();
    let item = "$.steps[0].items[0].evidence";
    let had = raw.query_row(
        "SELECT json_type(body, ?1) FROM blueprints",
        [item],
        |row| row.get::<_, String>(0),
    );
    assert_eq!(had.expect("reads"), "object");
    raw.execute("UPDATE blueprints SET body = json_remove(body, ?1)", [item])
        .expect("writes");

    let old = store.blueprint(&Human, ended.id).expect("opens");
    let fault = &old.blueprint.steps[0].items[0];
    assert_eq!(
        (fault.text.as_str(), &fault.evidence),
        ("no example", &None)
    );
    let fix = [(ItemId::Blocking(1), ItemAnswer::Fixed, "done".to_owned())];
    let gone_on = store.answer_blueprint_items(&operator(1), &fix, 45);
    gone_on.expect("answers");
    assert!(matches!(
        end(&store, "again").blueprint.stage,
        Stage::Checking { .. }
    ));
}

fn assign(store: &Store, number: TicketNumber, wanted: &AssignTicket) -> Assigned {
    let done = store.assign_ticket(&foreman(1), &repo(), number, wanted, HandIn::Commit, 45);
    done.expect("assign")
}

fn to_job_one(note: &str, blueprint: BlueprintChoice) -> AssignTicket {
    AssignTicket {
        job_id: JobId::mint(1),
        text: Some(note.into()),
        rules: vec![],
        limits: vec![],
        blueprint: Some(blueprint),
        seen_holder: None,
        key: None,
    }
}

fn newest_post(store: &Store, assigned: &Assigned) -> String {
    let conversation = assigned.response.ticket.conversation_id;
    let page = store
        .posts(&Human, conversation, None, None)
        .expect("posts");
    page.posts.last().expect("a post").text.clone()
}

#[test]
fn a_blueprint_that_is_needed_has_to_be_filed_before_the_ticket_is_finished() {
    let folder = Folder::new();
    let store = folder.open();
    start(&store);
    let number = ready(&store, "more");
    let finish = || {
        let finish = act(TicketAction::Finish, "done");
        store.act_on_ticket(&operator(1), &repo(), number, &finish, 60)
    };
    let needed = to_job_one("Start here.", BlueprintChoice::Needed);
    for round in 1..=2 {
        // The blueprint of the first round does not do for the second.
        assign(&store, number, &needed);
        moved(&store, &operator(1), number, TicketAction::Claim);
        assert_eq!(refused(finish()), Conflict, "round {round}");
        file_blueprint(&store, 1, &[number], &[StepKind::Build], 46).expect("a blueprint");
        assert_eq!(refused(finish()), Conflict, "round {round}: it is open");
        let ended = end(&store, &format!("end {round}"));
        checked(&store, &ended, all_holds(), &format!("end {round}"));
        assert_eq!(finish().expect("finishes").state, TicketState::Done);
    }
    let without = to_job_one("A typo.", BlueprintChoice::NotNeeded);
    assign(&store, number, &without);
    moved(&store, &operator(1), number, TicketAction::Claim);
    assert_eq!(finish().expect("finishes").state, TicketState::Done);
}

#[test]
fn a_job_gets_the_whole_message_once_and_then_only_the_note() {
    let folder = Folder::new();
    let store = folder.open();
    start(&store);
    let number = ready(&store, "more");
    let note = |text: &str, standing_rule: bool| {
        let note = WriteEntry {
            text: text.into(),
            evidence: None,
            standing_rule,
            key: None,
        };
        let floor = hopper_domain::FloorId::mint(1);
        let written = store.write_entry(&foreman(1), &floor, &note, 40);
        written.expect("a note").id
    };
    let (rule, other, no_rule) = (
        note("Tests first.", true),
        note("Never on Fridays.", true),
        note("It is slow.", false),
    );
    let mut wanted = to_job_one("Start here.", BlueprintChoice::NotNeeded);
    wanted.rules = vec![no_rule];
    let try_it = |wanted: &AssignTicket| {
        store.assign_ticket(&foreman(1), &repo(), number, wanted, HandIn::Commit, 45)
    };
    assert_eq!(
        refused(try_it(&wanted)),
        hopper_domain::RefusalKind::Invalid
    );
    wanted.rules = vec![999];
    assert_eq!(refused(try_it(&wanted)), NotFound);

    wanted.rules = vec![rule];
    wanted.limits = vec!["Leave the API alone.".into()];
    // Until the job has taken the ticket, a new assignment tells it everything again.
    for _ in 1..=2 {
        let first = assign(&store, number, &wanted);
        assert!(!first.sent_back);
        let said = newest_post(&store, &first);
        assert!(said.starts_with(&format!("Please take ticket {number}, \"more\".")));
        let start = "on branch job/1. Change files only there and in the temporary folder: what is outside never \
                     reaches your branch or your pull request, and may be the person's own files.\n\n\
                     ## Where to start\nStart here.\n\n";
        assert!(said.contains(start), "{said}");
        assert!(
            said.contains("- Tests first.\n- Leave the API alone.\n\n"),
            "{said}"
        );
        assert!(!said.contains("Fridays"));
    }
    let struck = store.strike_entry(
        &foreman(1),
        &hopper_domain::FloorId::mint(1),
        other,
        "over",
        46,
    );
    struck.expect("strikes");
    wanted.rules = vec![other];
    assert_eq!(refused(try_it(&wanted)), Conflict);

    moved(&store, &operator(1), number, TicketAction::Claim);
    moved(&store, &operator(1), number, TicketAction::Finish);
    let again = to_job_one("The test is missing.", BlueprintChoice::NotNeeded);
    let again = assign(&store, number, &again);
    assert!(again.sent_back);
    assert_eq!(newest_post(&store, &again), "The test is missing.");
    // To another job the same ticket is new.
    let mut elsewhere = to_job_one("Go on from job 1.", BlueprintChoice::NotNeeded);
    elsewhere.job_id = JobId::mint(2);
    assert!(newest_post(&store, &assign(&store, number, &elsewhere)).starts_with("Please take"));
}
