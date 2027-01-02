//! Texts in the outbox: their versions, what happens to them, and that each goes out at most once.

mod common;

use common::*;
use hopper_domain::Caller::{self, Human};
use hopper_domain::deliveries::Ending;
use hopper_domain::outbox::{
    Content, LATE, NOT_KNOWN, OutboxNumber, Outcome, Place, STOP_FOR, Stage, Told, Unsure,
};
use hopper_domain::walkthroughs::MAX_UNSENT;
use hopper_domain::{AgentId, RefusalKind, SessionId, TokenId, tickets::TicketNumber};
use hopper_protocol::{
    ActOnText, ChangeBody, FileTicket, KeepTextComment, OutboxText, Person, RemarkWords,
    TextComment, TicketAction, WritePost,
};
use hopper_store::{
    Ended, Handed, NewText, NewToken, NewVersion, Next, OutboxFilter, Store, StoreError, ToSend,
};
use rusqlite::types::Value;
use std::sync::atomic::{AtomicUsize, Ordering};

const O1: OutboxNumber = OutboxNumber(1);
const YES: ActOnText = ActOnText::Approve {
    version: 1,
    approvals: 0,
};

fn started() -> (Folder, Store, TicketNumber) {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let ticket = ready(&store, "Make thumbnails once");
    moved(&store, &operator(1), ticket, TicketAction::Claim);
    (folder, store, ticket)
}

/// With one text, which waits.
fn waiting() -> (Folder, Store, TicketNumber) {
    let (folder, store, ticket) = started();
    assert_eq!(put_out(&store, &operator(1), ticket, "Thank you."), O1);
    (folder, store, ticket)
}

fn next(
    store: &Store,
    by: &Caller,
    on: u32,
    text: &str,
    key: Option<&str>,
) -> Result<OutboxText, StoreError> {
    let content = content(text);
    let new = NewVersion {
        on,
        content: &content,
        key,
    };
    store.file_next_version(by, &repo(), O1, &new, 40)
}

fn edit(on: u32, text: &str) -> ActOnText {
    ActOnText::Edit {
        on,
        text: text.into(),
        remarks: vec![],
    }
}

fn refuse(why: &str) -> ActOnText {
    ActOnText::Refuse { why: why.into() }
}

fn stage(store: &Store) -> Stage {
    let one = store.outbox_text(&Human, &repo(), O1, 50).expect("reads");
    one.text.standing.stage
}

/// Starts what is due at `now`, and answers with the row of the text, its approval and what to run.
fn start(store: &Store, now: i64) -> (i64, u32, Option<ToSend>) {
    let due = store.due_texts().expect("due");
    let [one] = due.as_slice() else {
        panic!("not one: {due:?}");
    };
    let sent = store.start_sending(one.text, one.approval, now);
    (one.text, one.approval, sent.expect("starts"))
}

fn ended(code: i32) -> Outcome {
    Outcome::Ended {
        code,
        said: "kestrel".into(),
    }
}

fn run(store: &Store, agent: &AgentId, n: u64) -> SessionId {
    let session = SessionId::mint(n);
    let secret = format!("secret of {n}");
    let token = NewToken {
        id: TokenId::mint(n),
        secret: &secret,
    };
    store
        .start_session(&session, agent, "one", &token, 40)
        .expect("a session");
    session
}

/// Everything that is pushed to an agent, each once.
fn pushed(store: &Store, session: &SessionId) -> Vec<Handed> {
    static MARKS: AtomicUsize = AtomicUsize::new(0);
    let mut found = Vec::new();
    loop {
        let mark = format!("mark-{}", MARKS.fetch_add(1, Ordering::Relaxed));
        let Next::Post(post) = store.next_post(session, &[], &mark, 50).expect("next") else {
            return found;
        };
        store.take(session, &post.mark, 50).expect("taken");
        found.push(*post);
    }
}

fn rows(folder: &Folder, sql: &str) -> Vec<Vec<Value>> {
    let db = folder.raw();
    let mut query = db.prepare(sql).expect("query");
    let width = query.column_count();
    query
        .query_map([], |r| (0..width).map(|i| r.get(i)).collect())
        .and_then(Iterator::collect)
        .expect("rows")
}

fn count(folder: &Folder, of: &str) -> usize {
    rows(folder, &format!("SELECT 1 FROM {of}")).len()
}

#[test]
fn a_text_with_remarks_comes_back_as_it_went_in() {
    let (folder, store, ticket) = waiting();
    // Another connection has nothing but the file.
    let there = folder.open();
    for caller in [Human, foreman(1), operator(3)] {
        let one = there.outbox_text(&caller, &repo(), O1, 50).expect("reads");
        let [version] = one.versions.as_slice() else {
            panic!("not one version: {one:?}");
        };
        assert_eq!(version.content, content("Thank you."));
        assert_eq!((version.number, version.at), (1, 30));
        assert_eq!(version.author, one.text.author);
        assert_eq!(one.text.ticket.number, ticket);
        assert_eq!(one.text.purpose, "It asks for one change.");
        assert_eq!(
            (one.text.title.as_str(), one.text.to.as_str()),
            ("Review of pull request 63", "Tomas Reed")
        );
        assert_eq!((one.text.at, one.text.version_at), (30, 30));
        assert_eq!(one.text.standing.stage, Stage::Waiting);
        assert_eq!(one.text.stop_within, None);
    }
    let next_door = store.outbox_text(&operator(5), &repo(), O1, 50);
    assert_eq!(refused(next_door), RefusalKind::Forbidden);
    let none = store.outbox_text(&Human, &repo(), OutboxNumber(9), 50);
    assert_eq!(refused(none), RefusalKind::NotFound);
}

#[test]
fn what_the_rules_would_not_have_made_is_not_kept_and_uses_up_no_number() {
    let (folder, store, ticket) = started();
    let bad = [
        Content {
            title: " a title ".into(),
            ..content("x")
        },
        Content {
            command: "send\u{202e}".into(),
            ..content("x")
        },
        Content {
            remarks: vec![],
            ..content("")
        },
    ];
    let file = |content: &Content, ticket| {
        let new = NewText {
            ticket,
            content,
            key: None,
        };
        store.file_text(&operator(1), &new, 30)
    };
    for content in &bad {
        assert_eq!(refused(file(content, ticket)), RefusalKind::Invalid);
    }
    let nowhere = file(&content("x"), TicketNumber(99));
    assert_eq!(refused(nowhere), RefusalKind::NotFound);
    assert_eq!(count(&folder, "outbox_texts"), 0);
    assert_eq!(count(&folder, "changes WHERE body LIKE '%outbox%'"), 0);

    assert_eq!(put_out(&store, &operator(1), ticket, "x"), O1);
    for content in &bad {
        let new = NewVersion {
            on: 1,
            content,
            key: None,
        };
        let result = store.file_next_version(&operator(1), &repo(), O1, &new, 40);
        assert_eq!(refused(result), RefusalKind::Invalid);
    }
    assert_eq!(count(&folder, "outbox_versions"), 1);
    assert_eq!(stage(&store), Stage::Waiting);
}

#[test]
fn a_version_stays_as_it_was_filed_whatever_happens() {
    let (folder, store, _) = waiting();
    let version = |n: u32| {
        let sql = format!("SELECT * FROM outbox_versions WHERE number = {n}");
        rows(&folder, &sql)
    };
    let first = version(1);
    assert_eq!(first.len(), 1);

    let words = ActOnText::Edit {
        on: 1,
        text: "Thanks a lot.".into(),
        remarks: vec![RemarkWords {
            number: 1,
            text: String::new(),
        }],
    };
    let edited = decided(&store, O1, &words, 41).expect("edited");
    let theirs = &edited.versions[1];
    assert_eq!((theirs.number, &theirs.author), (2, &Person::Human));
    assert_eq!(theirs.content.text, "Thanks a lot.");
    assert_eq!(theirs.content.remarks, content("").remarks[1..]);
    assert_eq!(theirs.content.command, content("").command);
    let second = version(2);

    next(&store, &operator(1), 2, "Third.", None).expect("filed");
    let yes = ActOnText::Approve {
        version: 3,
        approvals: 0,
    };
    decided(&store, O1, &yes, 100).expect("approved");
    let (text, approval, _) = start(&store, 100 + STOP_FOR);
    store
        .end_sending(text, approval, ended(1), 9000)
        .expect("ends");
    assert_eq!((version(1), version(2)), (first, second));
    assert_eq!(count(&folder, "outbox_versions"), 3);
}

#[test]
fn an_edit_that_changes_nothing_makes_no_version() {
    let (folder, store, _) = waiting();
    let same = decided(&store, O1, &edit(1, "Thank you."), 41).expect("taken");
    assert_eq!(same.versions.len(), 1);
    assert_eq!(count(&folder, "changes WHERE body LIKE '%outbox%'"), 1);
    // It is about what the person saw, also when nothing would change.
    next(&store, &operator(1), 1, "Second.", None).expect("filed");
    let late = decided(&store, O1, &edit(1, "Second."), 42);
    assert_eq!(refused(late), RefusalKind::Conflict);
}

#[test]
fn a_yes_meets_only_the_newest_version_in_either_order() {
    let (_folder, store, _) = waiting();
    next(&store, &operator(1), 1, "Second.", None).expect("filed");
    assert_eq!(
        refused(decided(&store, O1, &YES, 41)),
        RefusalKind::Conflict
    );
    assert_eq!(store.due_texts(), Ok(vec![]));

    let (_folder, store, _) = waiting();
    decided(&store, O1, &YES, 41).expect("approved");
    for late in [
        next(&store, &operator(1), 1, "Second.", None).map(drop),
        decided(&store, O1, &edit(1, "Mine."), 42).map(drop),
    ] {
        assert_eq!(refused(late), RefusalKind::Conflict);
    }
}

#[test]
fn of_a_yes_and_a_new_version_at_the_same_moment_one_is_refused() {
    let yes = |store: &Store| decided(store, O1, &YES, 41).is_ok();
    let new = |store: &Store| next(store, &operator(1), 1, "Second.", None).is_ok();
    for turn in 0..6 {
        let (folder, store, _) = waiting();
        let (approved, filed) = if turn % 2 == 0 {
            let [approved, filed] = at_once(&folder, [&yes, &new]);
            (approved, filed)
        } else {
            let [filed, approved] = at_once(&folder, [&new, &yes]);
            (approved, filed)
        };
        assert_ne!(approved, filed);
        let one = store.outbox_text(&Human, &repo(), O1, 50).expect("reads");
        assert_eq!(one.versions.len(), 1 + usize::from(filed));
        assert_eq!(one.text.standing.version as usize, one.versions.len());
        assert_eq!(store.due_texts().expect("due").len(), usize::from(approved));
    }
}

#[test]
fn two_approvals_and_two_starts_at_the_same_moment_send_once() {
    let (folder, store, _) = waiting();
    let yes = |store: &Store| decided(store, O1, &YES, 100).is_ok();
    let took = at_once(&folder, [&yes, &yes]);
    assert_eq!(took.iter().filter(|took| **took).count(), 1);

    let due = store.due_texts().expect("due");
    assert_eq!(due.len(), 1);
    assert_eq!((due[0].approval, due[0].at), (1, 100 + STOP_FOR));
    let go = |store: &Store| store.start_sending(due[0].text, due[0].approval, due[0].at);
    let started = at_once(&folder, [&go, &go]);
    let given = started.iter().filter(|one| matches!(one, Ok(Some(_))));
    assert_eq!(given.count(), 1);
    assert!(started.iter().any(|one| one.is_err()), "{started:?}");
    assert_eq!(refused(go(&store)), RefusalKind::Conflict);
    assert_eq!(store.due_texts(), Ok(vec![]));
}

#[test]
fn what_to_send_is_given_out_once_it_is_kept_that_it_is_being_sent() {
    let (folder, store, _) = waiting();
    let approved = decided(&store, O1, &YES, 100).expect("approved");
    assert_eq!(approved.text.stop_within, Some(STOP_FOR as u32));
    let due = store.due_texts().expect("due").remove(0);
    let early = store.start_sending(due.text, due.approval, due.at - 1);
    assert_eq!(refused(early), RefusalKind::Conflict);

    let (text, approval, sent) = start(&store, due.at);
    assert_eq!(stage(&folder.open()), Stage::Sending { at: due.at });
    let sent = sent.expect("something to send");
    assert_eq!(sent.command, content("").command);
    let input: serde_json::Value = serde_json::from_str(&sent.input).expect("JSON");
    assert_eq!(
        input["text"],
        "Thank you.\n\n[posted by an AI agent, after human review]"
    );
    assert_eq!(input["remarks"].as_array().map(Vec::len), Some(2));
    let stop = decided(&store, O1, &ActOnText::Stop, 6000);
    assert_eq!(refused(stop), RefusalKind::Conflict);

    store
        .end_sending(text, approval, ended(0), 7000)
        .expect("ends");
    let told = Told::Command {
        said: "kestrel".into(),
    };
    assert_eq!(stage(&store), Stage::Sent { at: 7000, told });
    let twice = store.end_sending(text, approval, ended(1), 7001);
    assert_eq!(refused(twice), RefusalKind::Conflict);
}

#[test]
fn what_the_person_edited_goes_out_as_edited() {
    let (_folder, store, _) = waiting();
    decided(&store, O1, &edit(1, "Mine."), 41).expect("edited");
    let yes = ActOnText::Approve {
        version: 2,
        approvals: 0,
    };
    decided(&store, O1, &yes, 100).expect("approved");
    let (_, _, sent) = start(&store, 100 + STOP_FOR);
    let input = sent.expect("something").input;
    assert!(
        input.contains(r"Mine.\n\n[posted by an AI agent, after human edits]"),
        "{input}"
    );
}

#[test]
fn a_start_that_is_too_late_or_stopped_sends_nothing() {
    let (_folder, store, _) = waiting();
    decided(&store, O1, &YES, 100).expect("approved");
    let (_, _, sent) = start(&store, 100 + STOP_FOR + LATE + 1);
    assert_eq!((sent, stage(&store)), (None, Stage::Waiting));

    let again = ActOnText::Approve {
        version: 1,
        approvals: 1,
    };
    decided(&store, O1, &again, 200).expect("approved");
    let due = store.due_texts().expect("due").remove(0);
    decided(&store, O1, &ActOnText::Stop, 300).expect("stopped");
    let stopped = store.start_sending(due.text, due.approval, due.at);
    assert_eq!(refused(stopped), RefusalKind::Conflict);
    // The press that led there arrives once more.
    assert_eq!(
        refused(decided(&store, O1, &again, 301)),
        RefusalKind::Conflict
    );
}

#[test]
fn after_a_restart_nobody_knows_of_a_started_one_and_an_approved_one_waits() {
    let (folder, store, ticket) = waiting();
    decided(&store, O1, &YES, 100).expect("approved");
    start(&store, 100 + STOP_FOR);
    let second = put_out(&store, &operator(1), ticket, "Two.");
    decided(&store, second, &YES, 5200).expect("approved");
    let third = put_out(&store, &operator(1), ticket, "Three.");
    drop(store);

    let store = folder.open();
    let posts = count(&folder, "posts");
    for now in [9000, 9001] {
        store.interrupt_sendings(now).expect("interrupted");
    }
    let unknown = Stage::Unknown {
        at: 9000,
        because: Unsure::CutOff,
        said: String::new(),
    };
    assert_eq!(stage(&store), unknown);
    for number in [second, third] {
        let one = store
            .outbox_text(&Human, &repo(), number, 9002)
            .expect("reads");
        assert_eq!(one.text.standing.stage, Stage::Waiting);
    }
    assert_eq!(store.due_texts(), Ok(vec![]));
    assert_eq!(count(&folder, "posts"), posts + 1);
}

/// Words, and what makes Hopper or the person say them.
type Way = (&'static str, fn(&Store));

/// The words of the posts that say how a text stands, with each way that it can end.
fn ways() -> Vec<Way> {
    fn sends(store: &Store, outcome: Outcome) {
        decided(store, O1, &YES, 100).expect("approved");
        let (text, approval, _) = start(store, 100 + STOP_FOR);
        store
            .end_sending(text, approval, outcome, 6000)
            .expect("ends");
    }
    vec![
        ("O1 was sent.", |s| sends(s, ended(0))),
        (
            "The command of O1 failed, which is no proof that nothing was sent. Do not send it in another way: file its next \
             version if the command was wrong, or leave it to the person. What it printed is with the text.",
            |s| sends(s, ended(1)),
        ),
        (
            "Nobody knows whether O1 was sent. Do not send it in another way: the person looks there first.",
            |s| sends(s, ended(NOT_KNOWN)),
        ),
        ("O1 is not to be sent: Too long.", |s| {
            decided(s, O1, &refuse("Too long."), 41).expect("refused");
        }),
        ("O1 is not to be sent.", |s| {
            decided(s, O1, &refuse(""), 41).expect("refused");
        }),
    ]
}

#[test]
fn the_agent_that_filed_it_hears_once_what_came_of_it() {
    for (words, happens) in ways() {
        let (folder, store, ticket) = waiting();
        // Somebody else has the ticket by now.
        let release = TicketAction::Release { rank: None };
        moved(&store, &operator(1), ticket, release);
        let maker = run(&store, &AgentId::mint(1), 1);
        pushed(&store, &maker);
        let posts = count(&folder, "posts");
        happens(&store);
        let heard = pushed(&store, &maker);
        let heard: Vec<_> = heard.iter().map(|post| post.text.as_str()).collect();
        assert_eq!(heard, [words]);
        assert_eq!(count(&folder, "posts"), posts + 1);
        let printed = "posts WHERE text LIKE '%kestrel%'";
        assert_eq!(count(&folder, printed), 0);
    }
}

#[test]
fn once_its_job_is_closed_the_foreman_alone_hears_what_came_of_it() {
    for (words, happens) in ways() {
        let (folder, store, ticket) = waiting();
        store
            .close_agent(&Human, &AgentId::mint(1), Some("done"), 35)
            .expect("closed");
        let claim = act(TicketAction::Claim, "");
        store
            .act_on_ticket(&operator(2), &repo(), ticket, &claim, 36)
            .expect("claimed");
        happens(&store);
        let heard = format!(
            "SELECT d.agent_id FROM deliveries d JOIN posts s ON s.id = d.post_id WHERE s.text = '{words}'"
        );
        let boss = Value::Text(floor_agent(1).to_string());
        assert_eq!(rows(&folder, &heard), [[boss]], "{words}");
    }
}

#[test]
fn the_persons_word_settles_what_nobody_knew() {
    for (was_sent, words) in [
        (true, "O1 was sent."),
        (
            false,
            "O1 was not sent, and can still be sent from the outbox.",
        ),
    ] {
        let (folder, store, _) = waiting();
        decided(&store, O1, &YES, 100).expect("approved");
        let (text, approval, _) = start(&store, 100 + STOP_FOR);
        let lost = Outcome::Lost {
            because: Unsure::TookTooLong,
            said: String::new(),
        };
        store.end_sending(text, approval, lost, 6000).expect("ends");
        let blind = next(&store, &operator(1), 1, "Again.", None);
        assert_eq!(refused(blind), RefusalKind::Conflict);
        let settle = ActOnText::Settle {
            approvals: 1,
            was_sent,
        };
        let one = decided(&store, O1, &settle, 7000).expect("settled");
        assert_eq!(one.text.standing.stage.is_over(), was_sent);
        let said = format!("posts WHERE author_kind = 'human' AND text = '{words}'");
        assert_eq!(count(&folder, &said), 1);
    }
}

#[test]
fn each_does_only_what_is_theirs() {
    let (_folder, store, ticket) = waiting();
    let by_person = NewText {
        ticket,
        content: &content("x"),
        key: None,
    };
    assert_eq!(
        refused(store.file_text(&Human, &by_person, 30)),
        RefusalKind::Forbidden
    );
    assert_eq!(
        refused(next(&store, &Human, 1, "x", None)),
        RefusalKind::Forbidden
    );
    for agent in [operator(1), operator(2), foreman(1), operator(5)] {
        for wanted in [
            YES,
            ActOnText::Stop,
            ActOnText::SendBack,
            refuse("no"),
            edit(1, "x"),
        ] {
            let result = store.act_on_text(&agent, &repo(), O1, &wanted, 41);
            assert_eq!(refused(result), RefusalKind::Forbidden, "{wanted:?}");
        }
    }
    for stranger in [operator(2), operator(5)] {
        let back = store.take_back_text(&stranger, &repo(), O1, 41);
        assert_eq!(refused(back), RefusalKind::Forbidden);
        assert_eq!(
            refused(next(&store, &stranger, 1, "x", None)),
            RefusalKind::Forbidden
        );
    }
    let by_person = store.take_back_text(&Human, &repo(), O1, 41);
    assert_eq!(refused(by_person), RefusalKind::Forbidden);
    // A Foreman goes on with what its Operator filed.
    next(&store, &foreman(1), 1, "Second.", None).expect("filed");
    let back = store
        .take_back_text(&operator(1), &repo(), O1, 42)
        .expect("taken back");
    assert_eq!(back.standing.stage, Stage::TakenBack { at: 42 });
}

#[test]
fn a_foreman_of_another_worksite_changes_nothing() {
    let (folder, store, _) = waiting();
    let all = || {
        ["outbox_texts", "outbox_versions", "posts", "changes"]
            .map(|table| rows(&folder, &format!("SELECT * FROM {table}")))
    };
    let before = all();
    let filed = next(&store, &foreman(3), 1, "Another command.", None);
    assert_eq!(refused(filed), RefusalKind::Forbidden);
    let back = store.take_back_text(&foreman(3), &repo(), O1, 41);
    assert_eq!(refused(back), RefusalKind::Forbidden);
    assert_eq!(all(), before);
}

#[test]
fn an_operator_hears_once_what_its_foreman_did_with_its_text() {
    let (folder, store, _) = waiting();
    let maker = run(&store, &AgentId::mint(1), 1);
    let other = run(&store, &AgentId::mint(2), 2);
    pushed(&store, &maker);
    pushed(&store, &other);
    let heard = || {
        let posts = pushed(&store, &maker).into_iter();
        posts.map(|post| post.text).collect::<Vec<_>>()
    };
    let posts = count(&folder, "posts");
    next(&store, &operator(1), 1, "Second.", None).expect("filed");
    assert_eq!(heard(), [""; 0]);
    assert_eq!(count(&folder, "posts"), posts, "it did so itself");

    // The second is the same call once more.
    for _ in 0..2 {
        next(&store, &foreman(1), 2, "Third.", Some("k-3")).expect("filed");
    }
    assert_eq!(heard(), ["Version 3 of O1 is from the Foreman."]);
    store
        .take_back_text(&foreman(1), &repo(), O1, 42)
        .expect("taken back");
    assert_eq!(heard(), ["O1 was taken back by the Foreman."]);
    assert_eq!(count(&folder, "posts"), posts + 2);
    assert!(pushed(&store, &other).is_empty());

    let (folder, store, _) = waiting();
    let posts = count(&folder, "posts");
    store
        .take_back_text(&operator(1), &repo(), O1, 42)
        .expect("taken back");
    assert_eq!(count(&folder, "posts"), posts);
}

/// The post that tells the Operator is no answer to what the Foreman was asked there.
#[test]
fn a_foreman_that_changes_a_text_has_answered_nobody() {
    type Act = fn(&Store);
    let acts: [Act; 2] = [
        |store| {
            next(store, &foreman(1), 1, "Second.", None).expect("filed");
        },
        |store| {
            let back = store.take_back_text(&foreman(1), &repo(), O1, 42);
            back.expect("taken back");
        },
    ];
    for act in acts {
        let (folder, store, ticket) = waiting();
        let boss = run(&store, &floor_agent(1), 1);
        pushed(&store, &boss);
        let asked = WritePost {
            text: "Which region do we serve first?".into(),
            key: None,
            mentions: vec![floor_agent(1)],
            attachments: vec![],
        };
        let conversation = store.ticket(&Human, &repo(), ticket).expect("reads");
        let conversation = conversation.ticket.conversation_id;
        let post = store.write_post(&Human, conversation, &asked, 41);
        post.expect("asked");
        let heard = pushed(&store, &boss);
        act(&store);
        let ended = Ended {
            posts: &[&heard[0].mark],
            how: Ending::Finished,
        };
        store.end_turn(&boss, &ended, 60).expect("ends");
        let told = count(&folder, "posts WHERE text LIKE '%without a word%'");
        assert_eq!(told, 1);
    }
}

/// It only tells, and nobody waits for a word.
#[test]
fn an_operator_need_not_answer_what_only_tells_of_its_foremans_change() {
    let (folder, store, _) = waiting();
    let maker = run(&store, &AgentId::mint(1), 1);
    pushed(&store, &maker);
    next(&store, &foreman(1), 1, "Second.", None).expect("filed");
    store
        .take_back_text(&foreman(1), &repo(), O1, 42)
        .expect("taken back");
    let heard = pushed(&store, &maker);
    assert_eq!(heard.len(), 2);
    for post in &heard {
        let ended = Ended {
            posts: &[&post.mark],
            how: Ending::Finished,
        };
        store.end_turn(&maker, &ended, 60).expect("ends");
    }
    assert_eq!(
        count(&folder, "posts WHERE text LIKE '%without a word%'"),
        0
    );
}

#[test]
fn what_is_sent_again_with_its_key_is_there_once() {
    let (folder, store, ticket) = started();
    let content = content("Thank you.");
    let file = |by: &Caller, ticket, key| {
        let new = NewText {
            ticket,
            content: &content,
            key: Some(key),
        };
        store.file_text(by, &new, 30).map(|one| one.number)
    };
    assert_eq!(file(&operator(1), ticket, "k-1"), Ok(O1));
    next(&store, &operator(1), 1, "Second.", Some("k-2")).expect("filed");
    let changes = count(&folder, "changes");
    assert_eq!(file(&operator(1), ticket, "k-1"), Ok(O1));
    let again = next(&store, &operator(1), 1, "Second.", Some("k-2")).expect("the same");
    assert_eq!(again.standing.version, 2);
    assert_eq!(count(&folder, "changes"), changes);
    assert_eq!(count(&folder, "outbox_versions"), 2);

    let elsewhere = ready(&store, "Another");
    for taken in [
        file(&operator(1), elsewhere, "k-1").map(drop),
        file(&foreman(1), ticket, "k-1").map(drop),
        file(&operator(1), ticket, "k-2").map(drop),
        next(&store, &operator(1), 2, "x", Some("k-2")).map(drop),
        next(&store, &foreman(1), 1, "x", Some("k-2")).map(drop),
        next(&store, &operator(1), 2, "x", Some("k-1")).map(drop),
    ] {
        assert_eq!(refused(taken), RefusalKind::Conflict);
    }
}

#[test]
fn the_feed_tells_of_each_change_once_and_carries_no_words() {
    let (folder, store, ticket) = started();
    let changed = ChangeBody::OutboxChanged { number: O1, ticket };
    let mut cursor = store.changes_after(None).expect("the feed").cursor;
    let mut told = |times: usize, what: &str| {
        let read = store.changes_after(Some(cursor)).expect("the feed");
        cursor = read.cursor;
        let of_it = read.changes.iter().filter(|c| c.body == changed);
        assert_eq!(of_it.count(), times, "{what}");
    };
    put_out(&store, &operator(1), ticket, "kestrel");
    told(1, "filed");
    next(&store, &operator(1), 1, "kestrel two", None).expect("filed");
    told(1, "the next version");
    refused(decided(&store, O1, &YES, 41));
    refused(next(&store, &operator(1), 1, "kestrel", None));
    told(0, "refused");
    decided(&store, O1, &edit(2, "kestrel three"), 42).expect("edited");
    told(1, "edited");
    for approvals in [0, 1] {
        let yes = ActOnText::Approve {
            version: 3,
            approvals,
        };
        decided(&store, O1, &yes, 100).expect("approved");
        told(1, "approved");
        if approvals == 0 {
            decided(&store, O1, &ActOnText::Stop, 101).expect("stopped");
            told(1, "stopped");
        }
    }
    let (text, approval, _) = start(&store, 100 + STOP_FOR);
    told(1, "started");
    store
        .end_sending(text, approval, ended(1), 6000)
        .expect("ends");
    told(1, "ended");
    store
        .take_back_text(&operator(1), &repo(), O1, 6001)
        .expect("taken back");
    told(1, "taken back");
    assert_eq!(count(&folder, "changes WHERE body LIKE '%kestrel%'"), 0);
}

#[test]
fn the_list_has_what_is_not_over_first_and_counts_what_needs_the_person() {
    let (_folder, store, ticket) = started();
    for (n, text) in (1..).zip(["one", "two", "three", "four"]) {
        let new = NewText {
            ticket,
            content: &content(text),
            key: None,
        };
        store.file_text(&operator(1), &new, 30 + n).expect("filed");
    }
    let other_ticket = ready(&store, "Another");
    put_out(&store, &foreman(1), other_ticket, "five");
    decided(&store, OutboxNumber(4), &refuse(""), 41).expect("refused");
    decided(&store, OutboxNumber(3), &YES, 41).expect("approved");
    let next_door = FileTicket {
        worksite: other(),
        ..wanted("theirs")
    };
    let theirs = store.file_ticket(&Human, &next_door, 0, 10).expect("filed");
    let new = NewText {
        ticket: theirs.number,
        content: &content("theirs"),
        key: None,
    };
    store.file_text(&operator(5), &new, 50).expect("filed");

    let list = |caller: &Caller, filter: &OutboxFilter| {
        let found = store.outbox(caller, filter, 41).expect("lists");
        let of = found
            .texts
            .iter()
            .map(|one| (if one.worksite == repo() { "r" } else { "o" }, one.number.0));
        (of.collect::<Vec<_>>(), found.waiting, found.more)
    };
    let all = OutboxFilter::default();
    let here = [("r", 3), ("r", 2), ("r", 1), ("r", 5), ("r", 4)];
    let mut every = here.to_vec();
    every.insert(0, ("o", 1));
    assert_eq!(list(&Human, &all), (every, 4, false));
    assert_eq!(list(&operator(1), &all), (here.to_vec(), 3, false));
    assert_eq!(list(&foreman(3), &all), (vec![("o", 1)], 1, false));
    let first = OutboxFilter {
        limit: Some(1),
        ..all.clone()
    };
    assert_eq!(list(&Human, &first), (vec![("o", 1)], 4, true));
    let of_ticket = OutboxFilter {
        worksite: Some(repo()),
        ticket: Some(other_ticket),
        limit: None,
    };
    assert_eq!(list(&Human, &of_ticket), (vec![("r", 5)], 1, false));
    let nowhere = OutboxFilter {
        worksite: None,
        ..of_ticket
    };
    assert_eq!(
        refused(store.outbox(&Human, &nowhere, 41)),
        RefusalKind::Invalid
    );
    let not_theirs = OutboxFilter {
        worksite: Some(other()),
        ..all.clone()
    };
    assert_eq!(
        refused(store.outbox(&operator(1), &not_theirs, 41)),
        RefusalKind::Forbidden
    );

    store
        .set_worksite_active(&Human, &repo(), false, 50)
        .expect("made inactive");
    assert_eq!(list(&Human, &all), (vec![("o", 1)], 1, false));
    let asked = OutboxFilter {
        worksite: Some(repo()),
        ..all
    };
    assert_eq!(list(&Human, &asked), (here.to_vec(), 3, false));
    // Nothing goes out of it, and what was approved can still be stopped.
    assert_eq!(store.due_texts(), Ok(vec![]));
    assert_eq!(
        refused(decided(&store, O1, &YES, 51)),
        RefusalKind::Conflict
    );
    decided(&store, OutboxNumber(3), &ActOnText::Stop, 52).expect("stopped");
}

fn line(n: u32) -> Place {
    Place::Text { first: n, last: n }
}

fn about_it(version: u32, place: Place, text: &str) -> KeepTextComment {
    KeepTextComment {
        version,
        place,
        text: text.into(),
        key: None,
    }
}

fn keep(store: &Store, place: Place, text: &str) -> TextComment {
    store
        .write_text_comment(&Human, &repo(), O1, &about_it(1, place, text), 40)
        .expect("kept")
}

#[test]
fn no_agent_hears_of_a_comment_before_it_is_sent_and_then_the_one_that_filed_it_does_once() {
    let (folder, store, ticket) = waiting();
    let release = TicketAction::Release { rank: None };
    moved(&store, &operator(1), ticket, release);
    let maker = run(&store, &AgentId::mint(1), 1);
    let boss = run(&store, &floor_agent(1), 2);
    pushed(&store, &maker);
    store.take_new(&boss, "before", 40).expect("reads");
    let line_of = || {
        let ticket = store.ticket(&Human, &repo(), ticket).expect("a ticket");
        ticket.ticket.conversation_id
    };
    let posts = |by: &Caller| store.posts(by, line_of(), None, None).expect("posts").posts;
    let before = posts(&Human);

    keep(&store, line(1), "Say what for.");
    keep(&store, Place::Remark { number: 2 }, "Is that so?");
    for agent in [operator(1), operator(3), foreman(1)] {
        let seen = store.outbox_text(&agent, &repo(), O1, 50).expect("reads");
        assert_eq!((seen.comments, seen.text.unsent), (vec![], 0));
        let list = store
            .outbox(&agent, &OutboxFilter::default(), 50)
            .expect("lists");
        assert_eq!(list.texts[0].unsent, 0);
        assert_eq!(posts(&agent), before);
    }
    assert_eq!(pushed(&store, &maker), []);
    assert_eq!(count(&folder, "changes WHERE body LIKE '%comment%'"), 0);
    let there = folder.open().outbox_text(&Human, &repo(), O1, 50);
    let there = there.expect("reads");
    assert_eq!((there.comments.len(), there.text.unsent), (2, 2));

    let back = decided(&store, O1, &ActOnText::SendBack, 41).expect("sent back");
    assert_eq!(back.text.standing.stage, Stage::Returned { at: 41 });
    assert!(back.comments.iter().all(|one| one.sent_at == Some(41)));
    let again = decided(&store, O1, &ActOnText::SendBack, 42);
    assert_eq!(refused(again), RefusalKind::Conflict);

    let heard = pushed(&store, &maker);
    let [post] = heard.as_slice() else {
        panic!("not one post: {heard:?}");
    };
    assert_eq!(post.text, "Comments 1 and 2 on O1.");
    assert!(post.operator_answers);
    let brought = post.text_comments.as_ref().expect("its comments");
    assert_eq!(brought.text, O1);
    assert_eq!(brought.title, content("").title);
    let said = brought.comments.iter();
    let said: Vec<_> = said
        .map(|one| (one.number, one.label.as_str(), one.text.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (1, r#"Version 1, line 1 "Thank you.""#, "Say what for."),
            (
                2,
                "Version 1, remark 2 at src/thumbs.py, lines 2-4",
                "Is that so?"
            ),
        ]
    );
    let (read, _) = store.take_new(&boss, "after", 50).expect("reads");
    let of_it = read.iter().filter(|post| post.text_comments.is_some());
    assert_eq!(of_it.count(), 1);
    let posts = posts(&operator(1));
    let named = posts.last().and_then(|post| post.text_comments.clone());
    let named = named.expect("names them");
    assert_eq!((named.text, named.comments), (O1, vec![1, 2]));
    assert_eq!(count(&folder, "posts WHERE text LIKE '%Say what%'"), 0);
}

/// The person saw exactly those words, and may change their mind.
#[test]
fn a_text_that_was_sent_back_can_be_approved_as_it_is() {
    let (_folder, store, _) = waiting();
    keep(&store, line(1), "Too short?");
    decided(&store, O1, &ActOnText::SendBack, 41).expect("sent back");
    let one = decided(&store, O1, &YES, 42).expect("approved");
    assert_eq!(one.text.standing.stage, Stage::Approved { at: 42 });
    assert_eq!(one.versions.len(), 1);
}

#[test]
fn once_its_job_is_closed_the_foreman_alone_hears_of_comments() {
    let (folder, store, ticket) = waiting();
    store
        .close_agent(&Human, &AgentId::mint(1), Some("done"), 35)
        .expect("closed");
    moved(&store, &operator(2), ticket, TicketAction::Claim);
    keep(&store, line(1), "Still there?");
    decided(&store, O1, &ActOnText::SendBack, 41).expect("sent back");
    let heard =
        "SELECT agent_id FROM deliveries WHERE post_id = (SELECT post_id FROM outbox_comments)";
    let boss = Value::Text(floor_agent(1).to_string());
    assert_eq!(rows(&folder, heard), [[boss]]);
}

#[test]
fn a_comment_is_changed_and_taken_back_by_the_person_until_it_is_sent() {
    let (_folder, store, _) = waiting();
    for place in [line(2), line(0), Place::Remark { number: 3 }] {
        let nowhere = store.write_text_comment(&Human, &repo(), O1, &about_it(1, place, "x"), 40);
        assert_eq!(refused(nowhere), RefusalKind::Invalid, "{place:?}");
    }
    let no_version = store.write_text_comment(&Human, &repo(), O1, &about_it(2, line(1), "x"), 40);
    assert_eq!(refused(no_version), RefusalKind::NotFound);

    assert_eq!(keep(&store, line(1), "frist").number, 1);
    assert_eq!(keep(&store, line(1), "no").number, 2);
    let edited = store.edit_text_comment(&Human, &repo(), (O1, 1), " first ", 41);
    assert_eq!(edited.expect("changed").text, "first");
    let gone = || store.take_back_text_comment(&Human, &repo(), (O1, 2), 41);
    gone().expect("gone");
    assert_eq!(refused(gone()), RefusalKind::NotFound);
    for agent in [operator(1), foreman(1)] {
        let wanted = about_it(1, line(1), "mine");
        let by_agent = [
            store
                .write_text_comment(&agent, &repo(), O1, &wanted, 41)
                .map(drop),
            store
                .edit_text_comment(&agent, &repo(), (O1, 1), "mine", 41)
                .map(drop),
            store.take_back_text_comment(&agent, &repo(), (O1, 1), 41),
            store
                .act_on_text(&agent, &repo(), O1, &ActOnText::SendBack, 41)
                .map(drop),
        ];
        for result in by_agent {
            assert_eq!(refused(result), RefusalKind::Forbidden);
        }
    }
    decided(&store, O1, &ActOnText::SendBack, 42).expect("sent back");
    let late = store.edit_text_comment(&Human, &repo(), (O1, 1), "other", 43);
    assert_eq!(refused(late), RefusalKind::Conflict);
    let late = store.take_back_text_comment(&Human, &repo(), (O1, 1), 43);
    assert_eq!(refused(late), RefusalKind::Conflict);
    assert_eq!(keep(&store, line(1), "more").number, 3);
}

#[test]
fn comments_that_wait_hold_up_a_yes_and_no_agent() {
    let (_folder, store, _) = waiting();
    keep(&store, line(1), "Hm.");
    assert_eq!(
        refused(decided(&store, O1, &YES, 41)),
        RefusalKind::Conflict
    );
    next(&store, &operator(1), 1, "Second.", None).expect("filed");
    let back = store.take_back_text(&operator(1), &repo(), O1, 42);
    assert_eq!(back.expect("taken back").unsent, 0);
    let over = store.write_text_comment(&Human, &repo(), O1, &about_it(1, line(1), "x"), 43);
    assert_eq!(refused(over), RefusalKind::Conflict);
}

#[test]
fn a_no_takes_the_comments_along_in_its_one_post() {
    let (folder, store, _) = waiting();
    let posts = count(&folder, "posts");
    keep(&store, line(1), "Not like this.");
    let one = decided(&store, O1, &refuse("Too long."), 41).expect("refused");
    assert_eq!(one.comments[0].sent_at, Some(41));
    assert_eq!(count(&folder, "posts"), posts + 1);
    let words = "SELECT s.text FROM posts s JOIN outbox_comments c ON c.post_id = s.id";
    let text = Value::Text("O1 is not to be sent: Too long.\n\nComment 1 on O1.".into());
    assert_eq!(rows(&folder, words), [[text]]);
}

#[test]
fn a_comment_that_is_kept_again_is_there_once_and_not_too_many_wait() {
    let (_folder, store, ticket) = waiting();
    let second = put_out(&store, &operator(1), ticket, "Two.");
    let kept = |text, key: &str| {
        let wanted = KeepTextComment {
            key: Some(key.into()),
            ..about_it(1, line(1), "once")
        };
        store.write_text_comment(&Human, &repo(), text, &wanted, 40)
    };
    assert_eq!(kept(O1, "k-0").expect("kept"), kept(O1, "k-0").expect("it"));
    assert_eq!(refused(kept(second, "k-0")), RefusalKind::Conflict);
    for n in 1..MAX_UNSENT {
        kept(O1, &format!("k-{n}")).expect("kept");
    }
    assert_eq!(refused(kept(O1, "k-last")), RefusalKind::Conflict);
}

/// The next version is the answer. Without one the agent is told of its silence, as in every ticket.
#[test]
fn an_agent_that_files_the_next_version_has_answered() {
    for answers in [true, false] {
        let (folder, store, _) = waiting();
        let maker = run(&store, &AgentId::mint(1), 1);
        pushed(&store, &maker);
        keep(&store, line(1), "Shorter.");
        decided(&store, O1, &ActOnText::SendBack, 41).expect("sent back");
        let heard = pushed(&store, &maker);
        if answers {
            next(&store, &operator(1), 1, "Thanks.", None).expect("filed");
        }
        let ended = Ended {
            posts: &[&heard[0].mark],
            how: Ending::Finished,
        };
        store.end_turn(&maker, &ended, 60).expect("ends");
        let told = count(&folder, "posts WHERE text LIKE '%without a word%'");
        assert_eq!(told, usize::from(!answers));
    }
}

#[test]
fn a_text_is_sent_back_with_its_post_or_not_at_all() {
    for (event, table) in [
        ("UPDATE", "outbox_texts"),
        ("INSERT", "posts"),
        ("INSERT", "deliveries"),
        ("UPDATE", "outbox_comments"),
    ] {
        let (folder, store, _) = waiting();
        keep(&store, line(1), "Shorter.");
        let posts = count(&folder, "posts");
        let brought = "outbox_comments WHERE post_id IS NOT NULL";
        let raw = folder.raw();
        raw.execute_batch(&format!(
            "CREATE TRIGGER fail AFTER {event} ON {table} BEGIN SELECT RAISE(ABORT, 'planted'); END"
        ))
        .expect("plant");
        let failed = decided(&store, O1, &ActOnText::SendBack, 41);
        assert!(matches!(failed, Err(StoreError::Broken(_))), "{table}");
        assert_eq!(stage(&store), Stage::Waiting, "{table}");
        assert_eq!(
            (count(&folder, "posts"), count(&folder, brought)),
            (posts, 0)
        );
        raw.execute_batch("DROP TRIGGER fail").expect("remove");
        decided(&store, O1, &ActOnText::SendBack, 42).expect("sent back");
        assert_eq!(stage(&store), Stage::Returned { at: 42 });
        assert_eq!(
            (count(&folder, "posts"), count(&folder, brought)),
            (posts + 1, 1)
        );
    }
}
