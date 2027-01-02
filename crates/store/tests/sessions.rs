//! Posts on their way to agents: handed out until taken, answered once, whatever is sent twice.

mod common;

use common::*;
use hopper_domain::RefusalKind::{Conflict, Forbidden};
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::deliveries::{COUNT_EVERY_MS, Ending, READ_AT_ONCE, count_line};
use hopper_domain::tickets::{CloseReason, HandIn, TicketNumber};
use hopper_domain::{AgentId, Caller, FloorId, JobId, SessionId, TokenId};
use hopper_protocol::*;
use hopper_store::{Ended, NewToken, Next, Store, StoreError, Talk, TokenKind};

fn start(store: &Store, session: u64, agent: &AgentId) -> Result<SessionId, StoreError> {
    let id = SessionId::mint(session);
    let secret = format!("session {session}");
    let token = NewToken {
        id: TokenId::mint(session),
        secret: &secret,
    };
    store
        .start_session(&id, agent, "one", &token, 100)
        .map(|()| id)
}

fn post(store: &Store, by: &Caller, conversation: i64, text: &str, to: &[AgentId]) -> i64 {
    let wanted = WritePost {
        text: text.into(),
        key: None,
        mentions: to.to_vec(),
        attachments: vec![],
    };
    store
        .write_post(by, conversation, &wanted, 200)
        .expect("post")
        .id
}

/// Hands out the next post under a mark of its own. Nothing is counted for an operator.
fn next(
    store: &Store,
    session: &SessionId,
    holding: &[&str],
    mark: &str,
) -> Option<(String, String)> {
    let holding: Vec<String> = holding.iter().map(|m| (*m).to_owned()).collect();
    match store.next_post(session, &holding, mark, 250).expect("next") {
        Next::Post(handed) => Some((handed.mark, handed.text)),
        Next::Nothing => None,
        other => panic!("{other:?}"),
    }
}

fn pair(mark: &str, text: &str) -> Option<(String, String)> {
    Some((mark.into(), text.into()))
}

fn end(store: &Store, session: &SessionId, posts: &[&str]) {
    ended(store, session, posts, Ending::Finished);
}

fn ended(store: &Store, session: &SessionId, posts: &[&str], how: Ending) {
    let ended = Ended { posts, how };
    store.end_turn(session, &ended, 400).expect("end the turn");
}

fn read(store: &Store, conversation: i64) -> Vec<Post> {
    store
        .posts(&Caller::Human, conversation, None, None)
        .expect("posts")
        .posts
}

/// The text of each post, with how far it got with its agents.
fn told(store: &Store, conversation: i64) -> Vec<(String, Vec<Progress>)> {
    read(store, conversation)
        .into_iter()
        .map(|p| (p.text, p.receipts.iter().map(|r| r.progress).collect()))
        .collect()
}

/// The person's line to an agent.
fn line(store: &Store, agent: &AgentId) -> i64 {
    let all = store
        .conversations(&Caller::Human, None, false)
        .expect("list");
    let of = |c: &Conversation| match &c.about {
        ConversationKind::Direct {
            agent: Person::Operator { agent_id, .. } | Person::Foreman { agent_id, .. },
        } => agent_id == agent,
        _ => false,
    };
    all.iter().find(|c| of(c)).expect("a line").id
}

/// A ticket held by the operator of job 1, with its conversation.
fn held(store: &Store) -> (TicketNumber, i64) {
    let number = ready(store, "work");
    let ticket = moved(store, &operator(1), number, TicketAction::Claim);
    (number, ticket.conversation_id)
}

#[test]
fn a_post_is_handed_out_until_it_is_taken_and_then_never_again() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let line = line(&store, &agent);
    let one = start(&store, 1, &agent).expect("start");
    assert_eq!(next(&store, &one, &[], "m0"), None);
    post(&store, &Caller::Human, line, "first", &[]);
    post(&store, &Caller::Human, line, "second", &[]);

    // Asking again gives the same post under the same mark, unless the session says that it holds it.
    assert_eq!(next(&store, &one, &[], "m1"), pair("m1", "first"));
    assert_eq!(next(&store, &one, &[], "m2"), pair("m1", "first"));
    assert_eq!(next(&store, &one, &["m1"], "m2"), pair("m2", "second"));
    assert_eq!(next(&store, &one, &["m1", "m2"], "m3"), None);
    assert_eq!(told(&store, line)[0].1, [Progress::Posted]);

    store.take(&one, "m1", 300).expect("take");
    store.take(&one, "m1", 999).expect("take it again");
    assert_eq!(told(&store, line)[0].1, [Progress::Taken { at: 300 }]);

    // The session dies. The next one gets what was not taken, still under its mark, and nothing else.
    store
        .agent_ended(&agent, "it stopped", (ProgramEnd::Exited(0), 310), 310)
        .expect("end");
    assert_eq!(refused(store.next_post(&one, &[], "m4", 1)), Forbidden);
    let two = start(&store, 2, &agent).expect("start again");
    assert_eq!(next(&store, &two, &[], "m5"), pair("m2", "second"));
    store.take(&two, "m2", 320).expect("take");
    assert_eq!(next(&store, &two, &[], "m6"), None);
}

/// What Hopper told an agent, in its direct line.
fn hopper_told(store: &Store, agent: &AgentId) -> Vec<String> {
    let said = read(store, line(store, agent)).into_iter();
    said.filter(|post| post.author == Person::Program)
        .map(|post| post.text)
        .collect()
}

#[test]
fn a_turn_without_a_post_leaves_the_ticket_as_it_was_and_the_agent_hears_of_it_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let (number, conversation) = held(&store);
    let session = start(&store, 1, &agent).expect("start");
    post(&store, &foreman(1), conversation, "How far?", &[]);
    post(&store, &Caller::Human, conversation, "And when?", &[]);
    for mark in ["m1", "m2"] {
        assert!(next(&store, &session, &[], mark).is_some());
        store.take(&session, mark, 300).expect("take");
    }
    let before = read(&store, conversation);
    for _ in 0..2 {
        end(&store, &session, &["m1", "m2"]);
    }

    assert_eq!(read(&store, conversation), before);
    let said = hopper_told(&store, &agent);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains(&format!("ticket {number},")) && said[0].contains("with post"));

    // It has nothing to add. That ends it.
    assert_eq!(next(&store, &session, &[], "m3"), pair("m3", &said[0]));
    store.take(&session, "m3", 310).expect("take");
    end(&store, &session, &["m3"]);
    assert_eq!(hopper_told(&store, &agent).len(), 1);
    assert_eq!(next(&store, &session, &[], "m4"), None);

    // The next time is another one.
    post(&store, &foreman(1), conversation, "And now?", &[]);
    next(&store, &session, &[], "m5");
    store.take(&session, "m5", 320).expect("take");
    end(&store, &session, &["m5"]);
    assert_eq!(hopper_told(&store, &agent).len(), 2);
}

#[test]
fn a_foreman_that_the_person_wrote_to_in_a_ticket_hears_of_its_silence_too() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let boss = floor_agent(1);
    let (_, conversation) = held(&store);
    let session = start(&store, 2, &boss).expect("start");
    let to = [boss.clone()];
    post(&store, &Caller::Human, conversation, "look", &to);
    assert_eq!(next(&store, &session, &[], "d1"), pair("d1", "look"));
    store.take(&session, "d1", 400).expect("take");
    let before = read(&store, conversation).len();
    end(&store, &session, &["d1"]);
    assert_eq!(read(&store, conversation).len(), before);
    assert_eq!(hopper_told(&store, &boss).len(), 1);
}

#[test]
fn nobody_is_told_of_silence_where_no_answer_is_due() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let line = line(&store, &agent);
    let (number, ticket) = held(&store);
    let session = start(&store, 1, &agent).expect("start");
    let takes = |by: &Caller, conversation: i64, mark: &str| {
        post(&store, by, conversation, mark, std::slice::from_ref(&agent));
        assert_eq!(next(&store, &session, &[], mark), pair(mark, mark));
        store.take(&session, mark, 300).expect("take");
    };
    // Who wrote in its direct line is at its terminal, and sees what it says.
    takes(&Caller::Human, line, "typed");
    let before = read(&store, line);
    end(&store, &session, &["typed"]);
    assert_eq!(read(&store, line), before);
    assert_eq!(unanswered(&store, line), 0);
    // Somebody cut the turn off, or it broke.
    for how in [Ending::Stopped, Ending::Failed] {
        let mark = format!("{how:?}");
        takes(&foreman(1), ticket, &mark);
        ended(&store, &session, &[&mark], how);
    }
    // It answered itself.
    takes(&foreman(1), ticket, "How far?");
    post(&store, &operator(1), ticket, "Half way.", &[]);
    end(&store, &session, &["How far?"]);
    // The ticket is over.
    takes(&foreman(1), ticket, "Thanks.");
    let close = TicketAction::Close {
        reason: CloseReason::Dropped,
    };
    moved(&store, &foreman(1), number, close);
    end(&store, &session, &["Thanks."]);
    assert_eq!(hopper_told(&store, &agent), Vec::<String>::new());
}

#[test]
fn an_answer_after_the_message_about_silence_answers_the_post() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let (_, ticket) = held(&store);
    let session = start(&store, 1, &agent).expect("start");
    post(&store, &Caller::Human, ticket, "How far?", &[]);
    next(&store, &session, &[], "m1");
    store.take(&session, "m1", 300).expect("take");
    end(&store, &session, &["m1"]);
    assert_eq!(unanswered(&store, ticket), 1);

    // The turn that it writes in began with the message, and names no other post.
    next(&store, &session, &[], "m2").expect("the message");
    store.take(&session, "m2", 300).expect("take");
    let by = post(&store, &operator(1), ticket, "Half way.", &[]);
    end(&store, &session, &["m2"]);
    let asked = told(&store, ticket).into_iter().find(|p| p.0 == "How far?");
    let progress = asked.expect("the post").1;
    assert!(
        progress.contains(&Progress::Answered { at: 300, by }),
        "{progress:?}"
    );
    assert_eq!(unanswered(&store, ticket), 0);
    assert_eq!(hopper_told(&store, &agent).len(), 1);
}

#[test]
fn an_operator_that_is_asked_back_after_the_message_hears_of_its_silence_too() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agents = [1, 2].map(AgentId::mint);
    let (_, ticket) = held(&store);
    let sessions = [1, 2].map(|n| start(&store, n, &agents[n as usize - 1]).expect("start"));
    let turn = |who: usize, mark: &str, answer: Option<&str>| {
        let read = next(&store, &sessions[who], &[], mark).expect("a post").1;
        store.take(&sessions[who], mark, 300).expect("take");
        if let Some(text) = answer {
            let by = operator(who as u64 + 1);
            post(&store, &by, ticket, text, &agents[1 - who..2 - who]);
        }
        end(&store, &sessions[who], &[mark]);
        read
    };

    post(&store, &operator(2), ticket, "Which port?", &[]);
    assert_eq!(turn(0, "a1", None), "Which port?");
    assert!(turn(0, "a2", Some("The API's or the web's?")).contains("without a word"));
    assert_eq!(turn(1, "b1", None), "The API's or the web's?");
    assert!(turn(1, "b2", Some("The API's.")).contains("without a word"));
    assert_eq!(turn(0, "a3", Some("7430.")), "The API's.");
}

#[test]
fn two_operators_are_not_told_of_their_silence_for_ever() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agents = [1, 2].map(AgentId::mint);
    let (_, ticket) = held(&store);
    let sessions = [1, 2].map(|n| start(&store, n, &agents[n as usize - 1]).expect("start"));
    // Each reads all there is, says nothing, and writes two posts to the other whenever it is told of that.
    let goes_on = |round: &str| {
        for n in 0..40 {
            for who in [0, 1] {
                let mut marks = Vec::new();
                loop {
                    let mark = format!("{round}-{n}-{who}-{}", marks.len());
                    let Some((_, text)) = next(&store, &sessions[who], &[], &mark) else {
                        break;
                    };
                    store.take(&sessions[who], &mark, 300).expect("take");
                    if text.contains("without a word in ticket") {
                        for text in ["One.", "Two."] {
                            let by = operator(who as u64 + 1);
                            post(&store, &by, ticket, text, &agents[1 - who..2 - who]);
                        }
                    }
                    marks.push(mark);
                }
                let marks: Vec<&str> = marks.iter().map(String::as_str).collect();
                end(&store, &sessions[who], &marks);
            }
        }
        agents
            .each_ref()
            .map(|agent| hopper_told(&store, agent).len())
    };

    post(&store, &operator(2), ticket, "Which port?", &[]);
    assert_eq!(goes_on("first"), [3, 3]);
    // Somebody looked in, and may have asked them to go on.
    post(&store, &foreman(1), ticket, "Settle it.", &agents);
    // One message more for that post itself, and three for theirs.
    assert_eq!(goes_on("second"), [3 + 1 + 3; 2]);
}

#[test]
fn a_post_answers_every_post_that_was_read_there_before_it() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let (_, ticket) = held(&store);
    let session = start(&store, 1, &agent).expect("start");
    let marks = ["How far?", "And when?", "And then?"];
    for mark in &marks[..2] {
        post(&store, &foreman(1), ticket, mark, &[]);
        next(&store, &session, &[], mark);
        store.take(&session, mark, 300).expect("take");
    }
    post(&store, &operator(1), ticket, "Half way.", &[]);
    // This one it takes later, so that is no answer to it.
    post(&store, &foreman(1), ticket, marks[2], &[]);
    next(&store, &session, &[], marks[2]);
    store.take(&session, marks[2], 300).expect("take");
    for _ in 0..2 {
        end(&store, &session, &marks);
    }

    let posts = read(&store, ticket);
    let find = |text: &str| posts.iter().find(|p| p.text == text).expect("the post");
    let by = find("Half way.").id;
    for asked in &marks[..2] {
        let progress = Progress::Answered { at: 300, by };
        assert_eq!(find(asked).receipts[0].progress, progress);
    }
    let progress = Progress::Taken { at: 300 };
    assert_eq!(find(marks[2]).receipts[0].progress, progress);
    assert_eq!(hopper_told(&store, &agent).len(), 1);
}

#[test]
fn an_agent_that_posted_itself_is_not_repeated() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (number, conversation) = held(&store);
    let session = start(&store, 1, &AgentId::mint(1)).expect("start");
    // What it wrote before it took the post is no answer to it.
    post(&store, &operator(1), conversation, "Starting.", &[]);
    post(&store, &Caller::Human, conversation, "Finish it", &[]);
    next(&store, &session, &[], "m1");
    store.take(&session, "m1", 300).expect("take");
    moved(&store, &operator(1), number, TicketAction::Finish);
    end(&store, &session, &["m1"]);
    let posts = read(&store, conversation);
    let last = posts.last().expect("posts");
    assert_eq!(last.text, "why", "the words it finished with");
    let asked = &posts[posts.len() - 2];
    let progress = Progress::Answered {
        at: 300,
        by: last.id,
    };
    assert_eq!(asked.receipts[0].progress, progress);
}

#[test]
fn a_turn_that_was_cut_off_answers_nothing() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let line = line(&store, &agent);
    let session = start(&store, 1, &agent).expect("start");
    post(&store, &Caller::Human, line, "long work", &[]);
    next(&store, &session, &[], "m1");
    store.take(&session, "m1", 300).expect("take");
    ended(&store, &session, &["m1"], Ending::Stopped);
    // Nor does a turn that a person started at the terminal, or one whose mark a restored store does not know.
    end(&store, &session, &[]);
    end(&store, &session, &["m9"]);
    store.take(&session, "m9", 300).expect("passed over");
    assert_eq!(
        told(&store, line),
        [("long work".into(), vec![Progress::Taken { at: 300 }])]
    );

    // The next post still lands.
    post(&store, &Caller::Human, line, "stop that", &[]);
    assert_eq!(next(&store, &session, &[], "m2"), pair("m2", "stop that"));
}

#[test]
fn a_post_is_for_the_holder_the_named_and_the_assigned() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (number, conversation) = held(&store);
    let receipts = |id: i64| -> Vec<AgentId> {
        let posts = read(&store, conversation);
        let post = posts.into_iter().find(|p| p.id == id).expect("the post");
        let agent = |r: Receipt| match r.agent {
            Person::Operator { agent_id, .. } | Person::Foreman { agent_id, .. } => agent_id,
            other => panic!("{other:?}"),
        };
        let all: Vec<AgentId> = post.receipts.into_iter().map(agent).collect();
        // The foreman hears of everything in a ticket, which has its own test.
        assert!(all.contains(&floor_agent(1)));
        all.into_iter().filter(|a| *a != floor_agent(1)).collect()
    };
    let [one, two] = [1, 2].map(AgentId::mint);
    let named = post(
        &store,
        &Caller::Human,
        conversation,
        "both",
        &[two.clone(), two.clone()],
    );
    assert_eq!(receipts(named), [one.clone(), two.clone()]);
    let own = post(&store, &operator(1), conversation, "to myself", &[]);
    assert!(receipts(own).is_empty());

    // Somebody else takes the ticket away: the one who held it has to hear.
    let reason = CloseReason::Dropped;
    moved(
        &store,
        &Caller::Human,
        number,
        TicketAction::Close { reason },
    );
    let last = read(&store, conversation).last().expect("posts").id;
    assert_eq!(receipts(last), [one]);

    let number = ready(&store, "more");
    let to = AssignTicket {
        job_id: JobId::mint(2),
        text: Some("Yours.".into()),
        rules: vec![],
        limits: vec![],
        blueprint: None,
        seen_holder: None,
        key: None,
    };
    let done = store.assign_ticket(&foreman(1), &repo(), number, &to, HandIn::Commit, 50);
    let conversation = done.expect("assign").response.ticket.conversation_id;
    let post = read(&store, conversation).pop().expect("a post");
    assert!(post.text.contains("\n\n## Where to start\nYours.\n\n"));
    assert!(
        matches!(&post.receipts[0].agent, Person::Operator { agent_id, .. } if *agent_id == two)
    );
}

#[test]
fn only_somebody_who_can_read_a_post_can_be_named_in_it() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (_, ticket) = held(&store);
    let general = 1;
    let write = |conversation, agent: u64| {
        let wanted = WritePost {
            text: "hi".into(),
            key: None,
            mentions: vec![AgentId::mint(agent)],
            attachments: vec![],
        };
        store.write_post(&Caller::Human, conversation, &wanted, 50)
    };
    assert_eq!(
        refused(write(general, 1)),
        Forbidden,
        "an operator in a channel"
    );
    assert_eq!(
        refused(write(ticket, 5)),
        Forbidden,
        "an operator of another worksite"
    );
    write(ticket, 2).expect("one of this worksite");
    store
        .close_agent(&Caller::Human, &AgentId::mint(2), None, 60)
        .expect("close");
    assert_eq!(refused(write(ticket, 2)), Forbidden, "its job is closed");
}

#[test]
fn a_direct_line_is_between_the_person_and_one_agent() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let line = line(&store, &AgentId::mint(1));
    post(&store, &operator(1), line, "hello", &[]);
    for other in [operator(2), foreman(1)] {
        assert_eq!(refused(store.posts(&other, line, None, None)), Forbidden);
        let own = store.conversations(&other, None, false).expect("list");
        let lines = own
            .iter()
            .filter(|c| matches!(c.about, ConversationKind::Direct { .. }));
        assert_eq!(lines.count(), 1);
        assert!(own.iter().all(|c| c.id != line));
    }
    // Once the job is closed the line stays while something in it is unread.
    let listed = || {
        let all = store
            .conversations(&Caller::Human, None, false)
            .expect("list");
        all.iter().any(|c| c.id == line)
    };
    store
        .close_agent(&Caller::Human, &AgentId::mint(1), None, 60)
        .expect("close");
    assert!(listed());
    let last = read(&store, line)[0].id;
    store
        .mark_read(&Caller::Human, line, last, 70)
        .expect("read");
    assert!(!listed());
    let late = WritePost {
        text: "too late".into(),
        key: None,
        mentions: vec![],
        attachments: vec![],
    };
    assert_eq!(
        refused(store.write_post(&Caller::Human, line, &late, 80)),
        Forbidden
    );
}

#[test]
fn an_agent_runs_once_at_a_time_and_its_credential_ends_with_the_run() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let kind = |secret: &str| {
        let found = store.identify(secret, 500).expect("look up");
        found.map(|credential| (credential.kind, credential.caller))
    };
    let last = || store.last_talk(&agent).expect("look");
    assert_eq!(last(), None);
    let one = start(&store, 1, &agent).expect("start");
    assert_eq!(refused(start(&store, 2, &agent)), Conflict);
    let own = Some((TokenKind::Session(one.clone()), operator(1)));
    assert_eq!(kind("session 1"), own);
    store.open_session(&one, "talk-1", 110).expect("open");
    store.open_session(&one, "talk-2", 120).expect("moved on");
    store
        .agent_ended(&agent, "it stopped", (ProgramEnd::Exited(0), 130), 130)
        .expect("end");
    store
        .agent_ended(&agent, "it stopped", (ProgramEnd::Exited(0), 140), 140)
        .expect("end it again");
    assert_eq!(kind("session 1"), None);

    let two = start(&store, 2, &agent).expect("start again");
    let talk = Talk {
        engine: "one".into(),
        reference: "talk-2".into(),
    };
    assert_eq!(last(), Some(talk));
    assert_eq!(
        kind("session 2"),
        Some((TokenKind::Session(two), operator(1)))
    );
    store
        .close_agent(&Caller::Human, &AgentId::mint(1), None, 150)
        .expect("close");
    assert_eq!(kind("session 2"), None);
    assert_eq!(refused(start(&store, 3, &agent)), Forbidden);
}

/// What a foreman's session is told next: under which mark, and what waits. Or when to look again.
fn count(
    store: &Store,
    session: &SessionId,
    holding: &[&str],
    mark: &str,
    now: i64,
) -> Result<(String, String), Option<i64>> {
    let holding: Vec<String> = holding.iter().map(|m| (*m).to_owned()).collect();
    match store.next_post(session, &holding, mark, now).expect("next") {
        Next::Waiting { mark, about } => Ok((mark, count_line(&about))),
        Next::At(at) => Err(Some(at)),
        Next::Nothing => Err(None),
        Next::Post(post) => panic!("{post:?}"),
    }
}

fn line_of(mark: &str, line: &str) -> Result<(String, String), Option<i64>> {
    Ok((mark.into(), line.into()))
}

#[test]
fn a_foreman_is_told_how_many_updates_wait_and_takes_them_by_reading() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let session = start(&store, 1, &floor_agent(1)).expect("start");
    assert_eq!(count(&store, &session, &[], "c0", 0), Err(None));
    // What it does itself is no news to it.
    let own = store.file_ticket(&foreman(1), &wanted("mine"), 0, 1);
    own.expect("file");
    assert_eq!(count(&store, &session, &[], "c0", 1), Err(None));

    let (number, conversation) = held(&store);
    let first = "3 updates: 1 ticket filed, 1 put into the queue, 1 claimed";
    assert_eq!(
        count(&store, &session, &[], "c1", 1000),
        line_of("c1", first)
    );
    // The answer was lost, so the same line comes again, with what came since.
    store
        .file_ticket(&operator(1), &wanted("found it"), 0, 10)
        .expect("file");
    let first = "4 updates: 2 tickets filed, 1 put into the queue, 1 claimed";
    assert_eq!(
        count(&store, &session, &[], "c2", 1001),
        line_of("c1", first)
    );
    // While the session holds it, there is no second one.
    let later = Err(Some(1002 + COUNT_EVERY_MS));
    assert_eq!(count(&store, &session, &["c1"], "c2", 1002), later);
    store.take(&session, "c1", 1003).expect("take");
    assert_eq!(count(&store, &session, &[], "c2", 1004), Err(None));
    // To have seen the number is not to have read them.
    assert_eq!(told(&store, conversation)[0].1, [Progress::Posted]);

    // Something new waits for the end of the window, and is counted with what is still there.
    post(&store, &operator(1), conversation, "It is slow.", &[]);
    moved(&store, &operator(1), number, TicketAction::Finish);
    let end = 1000 + COUNT_EVERY_MS;
    assert_eq!(count(&store, &session, &[], "c2", end - 1), Err(Some(end)));
    let all =
        "6 updates: 2 tickets filed, 1 put into the queue, 1 claimed, 1 finished, 1 new message";
    assert_eq!(count(&store, &session, &[], "c2", end), line_of("c2", all));
    store.take(&session, "c2", end).expect("take");

    // A turn that the line started answers nobody.
    let before = told(&store, conversation).len();
    end_with(&store, &session, "c2");
    assert_eq!(told(&store, conversation).len(), before);

    let take = |call: &str| store.take_new(&session, call, 20_000).expect("read");
    let (page, left) = take("r1");
    assert_eq!((page.len(), left), (READ_AT_ONCE, 1));
    assert_eq!(take("r1"), (page, left));
    let (page, left) = take("r2");
    assert_eq!((page.len(), left), (1, 0));
    assert_eq!(page[0].text, "why");
    assert_eq!(count(&store, &session, &[], "c3", 99_999), Err(None));
    let taken = Progress::Taken { at: 20_000 };
    assert!(told(&store, conversation).iter().all(|p| p.1 == [taken]));
}

fn end_with(store: &Store, session: &SessionId, mark: &str) {
    end(store, session, &[mark]);
}

#[test]
fn the_next_session_of_a_foreman_hears_of_what_nobody_read() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    held(&store);
    let one = start(&store, 1, &floor_agent(1)).expect("start");
    let line = "3 updates: 1 ticket filed, 1 put into the queue, 1 claimed";
    assert_eq!(count(&store, &one, &[], "c1", 1), line_of("c1", line));
    store.take(&one, "c1", 2).expect("take");
    store
        .agent_ended(&floor_agent(1), "it stopped", (ProgramEnd::Exited(0), 3), 3)
        .expect("end");
    let two = start(&store, 2, &floor_agent(1)).expect("start");
    assert_eq!(count(&store, &two, &[], "c2", 4), line_of("c2", line));
}

#[test]
fn what_the_person_says_to_a_foreman_is_not_counted() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let boss = floor_agent(1);
    let session = start(&store, 1, &boss).expect("start");
    let (_, conversation) = held(&store);
    post(&store, &Caller::Human, conversation, "aside", &[]);
    let own = line(&store, &boss);
    post(&store, &Caller::Human, own, "hello", &[]);
    let to = [boss];
    post(&store, &Caller::Human, conversation, "and you?", &to);
    assert_eq!(next(&store, &session, &[], "m1"), pair("m1", "hello"));
    let held = &["m1"];
    assert_eq!(next(&store, &session, held, "m2"), pair("m2", "and you?"));
    // An operator that names it is counted, like everybody else.
    post(&store, &operator(1), conversation, "look", &to);
    let line = "1 from the person, 4 updates: 1 ticket filed, 1 put into the queue, 1 claimed, 1 new message";
    let holding = &["m1", "m2"];
    assert_eq!(
        count(&store, &session, holding, "c1", 1),
        line_of("c1", line)
    );
}

fn channel(store: &Store, name: &str) -> i64 {
    let found = store.channel(&Caller::Human, &other(), name);
    found.expect("a channel")
}

/// How many posts of the person nobody has answered there.
fn unanswered(store: &Store, conversation: i64) -> u32 {
    let page = store.posts(&Caller::Human, conversation, None, None);
    page.expect("posts").conversation.unanswered
}

#[test]
fn what_the_person_writes_in_a_channel_comes_first_and_stays_open_until_it_is_answered() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let boss = floor_agent(3);
    let session = start(&store, 1, &boss).expect("start");
    for title in ["a", "b", "c", "d", "e"] {
        let wanted = FileTicket {
            worksite: other(),
            ..wanted(title)
        };
        store
            .file_ticket(&operator(5), &wanted, 0, 10)
            .expect("file");
    }
    let general = channel(&store, "general");
    post(&store, &Caller::Human, general, "plain", &[]);
    post(&store, &Caller::Human, general, "named", &[boss]);
    let line = "2 from the person, 5 updates: 5 tickets filed";
    assert_eq!(
        count(&store, &session, &[], "c1", 1),
        line_of("c1", line),
        "neither cuts in"
    );
    assert_eq!(unanswered(&store, general), 2);

    let (page, left) = store.take_new(&session, "r1", 300).expect("read");
    let texts: Vec<&str> = page.iter().map(|post| post.text.as_str()).collect();
    assert_eq!((&texts[..2], left), (&["plain", "named"][..], 2));
    assert_eq!(unanswered(&store, general), 2, "to read is not to answer");

    // One that it has not read yet stays open.
    post(&store, &Caller::Human, general, "later", &[]);
    let by = post(&store, &foreman(3), general, "Will do.", &[]);
    let answered = Progress::Answered { at: 300, by };
    let expected = [
        ("plain", vec![answered]),
        ("named", vec![answered]),
        ("later", vec![Progress::Posted]),
        ("Will do.", vec![]),
    ];
    assert_eq!(
        told(&store, general),
        expected.map(|(text, got)| (text.to_owned(), got))
    );
    assert_eq!(unanswered(&store, general), 1);
}

#[test]
fn a_new_floor_hears_of_what_no_foreman_has_read_in_the_channels() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let boss = floor_agent(3);
    let general = channel(&store, "general");
    let wanted = OpenChannel {
        worksite: other(),
        name: "release".into(),
        description: String::new(),
    };
    let release = store.open_channel(&Caller::Human, &wanted, 5);
    let release = release.expect("open").id;
    let say = |at, text| post(&store, &Caller::Human, at, text, &[]);

    let session = start(&store, 1, &boss).expect("start");
    say(general, "read");
    store.take_new(&session, "r1", 300).expect("read");
    say(general, "left");
    for agent in [AgentId::mint(5), AgentId::mint(6), boss] {
        store
            .close_agent(&Caller::Human, &agent, None, 310)
            .expect("end");
    }
    say(general, "nobody there");
    say(release, "put away");
    let archive = |archived, now| {
        store
            .archive_channel(&Caller::Human, release, archived, now)
            .expect("archive")
    };
    archive(true, 320);
    assert_eq!(unanswered(&store, general), 3);

    let (floor, next) = (FloorId::mint(9), floor_agent(9));
    store
        .open_floor(&Caller::Human, &other(), (&floor, &next), 330)
        .expect("open");
    let session = start(&store, 2, &next).expect("start");
    let reads = |call| {
        let (page, left) = store.take_new(&session, call, 340).expect("read");
        assert_eq!(left, 0);
        page.into_iter().map(|post| post.text).collect::<Vec<_>>()
    };
    assert_eq!(reads("r1"), ["left", "nobody there"]);
    archive(false, 350);
    assert_eq!(reads("r2"), ["put away"]);
    let receipts = |text: &str| {
        let all = told(&store, general);
        all.into_iter().find(|p| p.0 == text).expect("it").1.len()
    };
    assert_eq!(receipts("left"), 1, "the one that never read it is gone");
}

#[test]
fn a_new_floor_hears_of_what_the_person_wrote_in_a_ticket_while_no_foreman_was_there() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let boss = floor_agent(3);
    let wanted = FileTicket {
        worksite: other(),
        ..wanted("t")
    };
    let filed = store.file_ticket(&Caller::Human, &wanted, 7, 200);
    let filed = filed.expect("file");
    let line = filed.conversation_id;
    let say = |text, to: &[AgentId]| post(&store, &Caller::Human, line, text, to);
    let session = start(&store, 1, &boss).expect("start");
    store.take_new(&session, "r1", 300).expect("read");
    say("read", &[]);
    store.take_new(&session, "r2", 300).expect("read");
    say("left", &[]);
    say("left for you", std::slice::from_ref(&boss));
    for agent in [AgentId::mint(5), AgentId::mint(6), boss] {
        store
            .close_agent(&Caller::Human, &agent, None, 310)
            .expect("end");
    }
    say("nobody there", &[]);
    // What it did to the ticket is on the board, for whoever looks.
    let promote = act(TicketAction::Promote { rank: None }, "Go on.");
    store
        .act_on_ticket(&Caller::Human, &other(), filed.number, &promote, 320)
        .expect("promote");
    assert_eq!(unanswered(&store, line), 4);

    let next_boss = floor_agent(9);
    store
        .open_floor(
            &Caller::Human,
            &other(),
            (&FloorId::mint(9), &next_boss),
            330,
        )
        .expect("open");
    let session = start(&store, 2, &next_boss).expect("start");
    // It was said to the foreman itself, so it comes whole.
    assert_eq!(
        next(&store, &session, &[], "m1"),
        pair("m1", "left for you")
    );
    let (page, left) = store.take_new(&session, "r3", 340).expect("read");
    let texts: Vec<_> = page.into_iter().map(|post| post.text).collect();
    assert_eq!(
        (texts, left),
        (vec!["left".into(), "nobody there".into()], 0)
    );
}

#[test]
fn a_post_reaches_whoever_finished_the_ticket_until_it_is_closed() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (number, conversation) = held(&store);
    let session = start(&store, 1, &AgentId::mint(1)).expect("start");
    moved(&store, &operator(1), number, TicketAction::Finish);
    let by = &foreman(1);
    post(&store, by, conversation, "one more thing", &[]);
    let hears = pair("m1", "one more thing");
    assert_eq!(next(&store, &session, &[], "m1"), hears);
    store.take(&session, "m1", 300).expect("take");
    let close = TicketAction::Close {
        reason: CloseReason::Merged,
    };
    moved(&store, by, number, close);
    post(&store, by, conversation, "for the record", &[]);
    assert_eq!(next(&store, &session, &[], "m2"), None);
}

#[test]
fn an_assignment_that_is_sent_twice_tells_the_operator_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = ready(&store, "t");
    let to = AssignTicket {
        job_id: JobId::mint(1),
        text: Some("Yours.".into()),
        rules: vec![],
        limits: vec![],
        blueprint: None,
        seen_holder: None,
        key: Some("k".into()),
    };
    let assign = |by: &Caller| store.assign_ticket(by, &repo(), number, &to, HandIn::Commit, 50);
    let first = assign(&foreman(1)).expect("assign").response;
    let again = assign(&foreman(1)).expect("again").response;
    assert_eq!(first, again);
    let said = read(&store, first.ticket.conversation_id);
    assert_eq!(said.iter().filter(|p| p.text.contains("Yours.")).count(), 1);
    assert_eq!(refused(assign(&Caller::Human)), Conflict);
}

#[test]
fn a_foreman_hears_what_an_operator_answers_in_a_ticket_and_not_what_it_says_itself() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (_, conversation) = held(&store);
    let hearers = |by: &Caller, text: &str| {
        let id = post(&store, by, conversation, text, &[]);
        let posts = read(&store, conversation);
        let post = posts.into_iter().find(|p| p.id == id).expect("the post");
        let who = post
            .receipts
            .into_iter()
            .map(|receipt| match receipt.agent {
                Person::Operator { agent_id, .. } | Person::Foreman { agent_id, .. } => agent_id,
                other => panic!("{other:?}"),
            });
        who.collect::<Vec<_>>()
    };
    assert_eq!(hearers(&operator(1), "It is merged."), [floor_agent(1)]);
    assert_eq!(hearers(&foreman(1), "Good."), [AgentId::mint(1)]);
}

#[test]
fn sessions_from_before_engines_had_names_get_one_and_keep_it() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let agent = AgentId::mint(1);
    let session = start(&store, 1, &agent).expect("start");
    store.open_session(&session, "talk", 110).expect("opens");
    let old = "UPDATE sessions SET engine = NULL";
    folder.raw().execute(old, []).expect("writes");
    assert!(store.last_talk(&agent).is_err());
    for engine in ["first", "another"] {
        store.name_engine(engine).expect("writes");
        let last = store.last_talk(&agent).expect("look");
        assert_eq!(last.expect("a talk").engine, "first");
    }
}
