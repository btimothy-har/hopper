//! Walkthroughs and the comments on them: made whole or not at all, and heard of once they are sent.

mod common;

use common::*;
use hopper_domain::Caller::Human;
use hopper_domain::walkthroughs::{
    Draft, File, FileType, Line, MAX_MADE, MAX_UNSENT, Place, Range, Side, Spot, WalkthroughNumber,
};
use hopper_domain::{AgentId, RefusalKind, SessionId, TokenId, tickets::TicketNumber};
use hopper_protocol::{ChangeBody, Comment, read_draft};
use hopper_store::{Handed, NewToken, NewWalkthrough, Next, Store, StoreError, WalkthroughFilter};
use serde_json::json;

const W1: WalkthroughNumber = WalkthroughNumber(1);

fn started() -> (Folder, Store, TicketNumber) {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let ticket = ready(&store, "Make thumbnails once");
    moved(
        &store,
        &operator(1),
        ticket,
        hopper_protocol::TicketAction::Claim,
    );
    (folder, store, ticket)
}

fn make(
    store: &Store,
    ticket: TicketNumber,
    draft: &Draft,
    files: &[File],
    key: Option<&str>,
) -> Result<WalkthroughNumber, StoreError> {
    let new = NewWalkthrough {
        ticket,
        draft,
        files,
        changes: diff(),
        shows: None,
        key,
    };
    let made = store.make_walkthrough(&operator(1), new, 30)?;
    Ok(made.0.number)
}

fn stop(stop: u32) -> Place {
    Place::Stop { stop }
}

fn row() -> Place {
    let second = Spot {
        words: "second".into(),
        number: Some(2),
    };
    Place::Thing {
        stop: 1,
        thing: 3,
        version: 1,
        at: Some(Range {
            first: second.clone(),
            last: second,
        }),
    }
}

fn line() -> Place {
    let line = Line {
        side: Side::Now,
        number: 2,
    };
    Place::File {
        path: "src/thumbs.py".into(),
        stop: Some(1),
        at: Some(Range {
            first: line,
            last: line,
        }),
    }
}

fn keep(store: &Store, place: Place, text: &str) -> Comment {
    store
        .write_comment(&Human, &repo(), W1, &about(place, text), 40)
        .expect("kept")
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
    let mut found = Vec::new();
    while let Next::Post(post) = store
        .next_post(
            session,
            &[],
            &format!("mark-{}-{}", session.as_str(), found.len()),
            50,
        )
        .expect("next")
    {
        store.take(session, &post.mark, 50).expect("taken");
        found.push(*post);
    }
    found
}

fn feed(store: &Store, after: i64) -> (Vec<ChangeBody>, i64) {
    let read = store.changes_after(Some(after)).expect("the feed");
    (
        read.changes.into_iter().map(|c| c.body).collect(),
        read.cursor,
    )
}

fn count(folder: &Folder, of: &str) -> i64 {
    let sql = format!("SELECT COUNT(*) FROM {of}");
    folder
        .raw()
        .query_row(&sql, [], |r| r.get(0))
        .expect("counts")
}

#[test]
fn all_eight_kinds_come_back_as_they_went_in() {
    let (_folder, store, ticket) = started();
    let number = walk(&store, &operator(1), ticket);
    assert_eq!(number, W1);
    for caller in [Human, foreman(1), operator(3)] {
        let one = store.walkthrough(&caller, &repo(), W1).expect("reads");
        assert_eq!(one.walkthrough.title, payload()["title"]);
        assert_eq!(json!(one.stops), payload()["stops"]);
        assert_eq!(one.walkthrough.ticket.number, ticket);
        assert_eq!(
            (one.walkthrough.stop_count, one.walkthrough.newer),
            (2, None)
        );
        let stops: Vec<_> = one
            .changes
            .iter()
            .map(|c| (c.path.as_str(), c.stop))
            .collect();
        assert_eq!(stops, [("README.md", None), ("src/thumbs.py", Some(1))]);
        assert_eq!(one.files.len(), files().len());
        for (file, went_in) in one.files.iter().zip(files()) {
            let (kind, content) = store
                .walkthrough_file(&caller, &repo(), W1, &file.name)
                .expect("a file");
            assert_eq!(
                (&file.name, file.size),
                (&went_in.name, content.len() as u64)
            );
            assert_eq!((file.kind, content), (kind, went_in.content));
        }
        assert_eq!(one.files[0].kind, FileType::Png);
        let all = store
            .walkthrough_diff(&caller, &repo(), W1, None)
            .expect("the diff");
        assert_eq!(all.files, diff());
        let one = store.walkthrough_diff(&caller, &repo(), W1, Some("src/thumbs.py"));
        assert_eq!(one.expect("one file").files, diff()[1..]);
    }
    let none = store.walkthrough_diff(&Human, &repo(), W1, Some("nothing"));
    assert_eq!(refused(none), RefusalKind::NotFound);
    let none = store.walkthrough_file(&Human, &repo(), W1, "nothing");
    assert_eq!(refused(none), RefusalKind::NotFound);
    let next_door = store.walkthrough(&operator(5), &repo(), W1);
    assert_eq!(refused(next_door), RefusalKind::Forbidden);
}

#[test]
fn half_of_one_is_never_there_and_uses_up_no_number() {
    let (folder, store, ticket) = started();
    let whole = read_draft(&payload().to_string()).expect("a draft");
    let (_, before) = feed(&store, 0);
    let without = &files()[1..];
    let mut large = files();
    large[1].content = vec![b'x'; MAX_MADE];
    for bad in [without, &large] {
        let result = make(&store, ticket, &whole, bad, None);
        assert_eq!(refused(result), RefusalKind::Invalid);
    }
    let nowhere = make(&store, TicketNumber(99), &whole, &files(), None);
    assert_eq!(refused(nowhere), RefusalKind::NotFound);
    for table in ["walkthroughs", "walkthrough_files", "walkthrough_changes"] {
        assert_eq!(count(&folder, table), 0, "{table}");
    }
    assert_eq!(feed(&store, before).0, []);
    assert_eq!(make(&store, ticket, &whole, &files(), None), Ok(W1));
}

/// Nobody can put right what is kept, and one that an import refuses would keep its whole worksite from moving.
#[test]
fn nothing_is_kept_that_could_not_move() {
    let (folder, store, ticket) = started();
    let odd = json!({"title": "a", "stops": [{"title": "b", "show": [{"kind": "pictures", "file": "./ a.png"}]}]});
    let odd = read_draft(&odd.to_string()).expect("a draft");
    let file = File {
        name: " a.png".into(),
        content: PNG.into(),
    };
    assert_eq!(
        refused(make(&store, ticket, &odd, &[file], None)),
        RefusalKind::Invalid
    );
    // Lines without their sign are nothing that the rules look at, and an import does.
    let draft = read_draft(&payload().to_string()).expect("a draft");
    let mut changes = diff();
    changes[0].parts[0].lines[0] = "Read me".into();
    let new = NewWalkthrough {
        ticket,
        draft: &draft,
        files: &files(),
        changes,
        shows: None,
        key: None,
    };
    let made = store.make_walkthrough(&operator(1), new, 30);
    assert_eq!(refused(made), RefusalKind::Invalid);
    for table in ["walkthroughs", "walkthrough_files", "walkthrough_changes"] {
        assert_eq!(count(&folder, table), 0, "{table}");
    }
    assert_eq!(walk(&store, &operator(1), ticket), W1);
}

#[test]
fn one_that_is_sent_again_is_made_once_and_a_newer_one_is_told_of() {
    let (_folder, store, ticket) = started();
    let whole = read_draft(&payload().to_string()).expect("a draft");
    let other_ticket = ready(&store, "Rename the button");
    for _ in 0..2 {
        assert_eq!(make(&store, ticket, &whole, &files(), Some("k-1")), Ok(W1));
    }
    let elsewhere = make(&store, other_ticket, &whole, &files(), Some("k-1"));
    assert_eq!(refused(elsewhere), RefusalKind::Conflict);
    let second = walk(&store, &operator(1), ticket);
    let third = walk(&store, &foreman(1), other_ticket);
    let of_next_door = walk(&store, &operator(5), {
        let wanted = hopper_protocol::FileTicket {
            worksite: other(),
            ..wanted("theirs")
        };
        store
            .file_ticket(&Human, &wanted, 0, 10)
            .expect("filed")
            .number
    });
    // Each worksite counts for itself.
    assert_eq!((second.0, third.0, of_next_door.0), (2, 3, 1));

    let list = |filter: WalkthroughFilter| {
        let filter = WalkthroughFilter {
            worksite: Some(repo()),
            ..filter
        };
        let found = store.walkthroughs(&Human, &filter).expect("lists");
        let found = found
            .walkthroughs
            .iter()
            .map(|one| (one.number.0, one.newer.map(|n| n.0)));
        found.collect::<Vec<_>>()
    };
    assert_eq!(
        list(WalkthroughFilter::default()),
        [(3, None), (2, None), (1, Some(2))]
    );
    let of_ticket = WalkthroughFilter {
        ticket: Some(ticket),
        ..Default::default()
    };
    assert_eq!(list(of_ticket), [(2, None), (1, Some(2))]);
    let search = |words: &str| {
        list(WalkthroughFilter {
            search: Some(words.into()),
            ..Default::default()
        })
    };
    assert_eq!(search("w2"), [(2, None)]);
    assert_eq!(search("buton"), [(3, None)]);
    assert_eq!(search("thumbnails").len(), 3);
    // The first one names no change, and with it no pull request.
    let mut of_pull = search("https://git.example/pulls/12");
    of_pull.sort_unstable();
    assert_eq!(of_pull, [(2, None), (3, None)]);
    assert_eq!(search("  ").len(), 3);
    assert_eq!(search("zebra"), []);
    let first = WalkthroughFilter {
        limit: Some(1),
        ..Default::default()
    };
    assert!(store.walkthroughs(&Human, &first).expect("lists").more);
}

#[test]
fn without_a_worksite_the_person_gets_every_walkthrough_and_an_agent_those_of_its_own() {
    let (_folder, store, ticket) = started();
    walk(&store, &operator(1), ticket);
    let next_door = hopper_protocol::FileTicket {
        worksite: other(),
        ..wanted("theirs")
    };
    let theirs = store.file_ticket(&Human, &next_door, 0, 10).expect("filed");
    walk(&store, &operator(5), theirs.number);
    for (by, worksite, comments) in [(1, repo(), 2), (5, other(), 1)] {
        for _ in 0..comments {
            store
                .write_comment(&operator(by), &worksite, W1, &about(stop(1), "See."), 41)
                .expect("said");
        }
    }

    let list = |caller: &hopper_domain::Caller, filter: &WalkthroughFilter| {
        let found = store.walkthroughs(caller, filter).expect("lists");
        let of: Vec<_> = found.walkthroughs.into_iter().map(|w| w.worksite).collect();
        (of, found.unread)
    };
    let all = WalkthroughFilter::default();
    assert_eq!(list(&Human, &all), (vec![other(), repo()], 3));
    assert_eq!(list(&operator(1), &all), (vec![repo()], 2));
    assert_eq!(list(&foreman(3), &all), (vec![other()], 1));
    // What the limit leaves out still counts.
    let first = WalkthroughFilter {
        limit: Some(1),
        ..all.clone()
    };
    assert_eq!(list(&Human, &first), (vec![other()], 3));
    let search = WalkthroughFilter {
        search: Some("theirs".into()),
        ..all.clone()
    };
    assert_eq!(list(&Human, &search), (vec![other()], 1));
    let of_no_worksite = WalkthroughFilter {
        ticket: Some(ticket),
        ..all.clone()
    };
    let asked = store.walkthroughs(&Human, &of_no_worksite);
    assert_eq!(refused(asked), RefusalKind::Invalid);

    store
        .set_worksite_active(&Human, &other(), false, 50)
        .expect("made inactive");
    assert_eq!(list(&Human, &all), (vec![repo()], 2));
}

#[test]
fn only_an_agent_makes_one() {
    let (_folder, store, ticket) = started();
    let draft = read_draft(&payload().to_string()).expect("a draft");
    let new = NewWalkthrough {
        ticket,
        draft: &draft,
        files: &files(),
        changes: diff(),
        shows: None,
        key: None,
    };
    let by_person = store.make_walkthrough(&Human, new, 30);
    assert_eq!(refused(by_person), RefusalKind::Forbidden);
}

#[test]
fn no_agent_hears_of_a_comment_before_it_is_sent_and_then_its_maker_does_once() {
    let (folder, store, ticket) = started();
    walk(&store, &operator(1), ticket);
    // Somebody else holds the ticket by now, and the one who made the walkthrough still hears.
    let release = hopper_protocol::TicketAction::Release { rank: None };
    moved(&store, &operator(1), ticket, release);
    let (maker, floor) = (
        run(&store, &AgentId::mint(1), 1),
        run(&store, &floor_agent(1), 2),
    );
    pushed(&store, &maker);
    store.take_new(&floor, "before", 40).expect("reads");
    let posts = count(&folder, "posts");

    keep(&store, row(), "Is that with an empty disk cache?");
    keep(&store, line(), "Why sha256?");
    for agent in [foreman(1), operator(1), operator(3)] {
        let seen = store.walkthrough(&agent, &repo(), W1).expect("reads");
        assert_eq!((seen.comments, seen.walkthrough.unsent), (vec![], 0));
    }
    // A second connection is what another browser is.
    let there = folder
        .open()
        .walkthrough(&Human, &repo(), W1)
        .expect("reads");
    assert_eq!(there.comments.len(), 2);
    assert_eq!((there.walkthrough.sent, there.walkthrough.unsent), (0, 2));
    assert!(there.comments.iter().all(|one| one.sent_at.is_none()));
    assert_eq!(count(&folder, "posts"), posts);
    assert_eq!(pushed(&store, &maker), []);

    for at in [41, 42] {
        let sent = store
            .send_comments(&Human, &repo(), W1, at)
            .expect("sent")
            .comments;
        assert!(sent.iter().all(|one| one.sent_at == Some(41)), "{sent:?}");
    }
    assert_eq!(count(&folder, "posts"), posts + 1);
    let heard = pushed(&store, &maker);
    let [post] = heard.as_slice() else {
        panic!("not one post: {heard:?}");
    };
    assert_eq!(post.text, "Comments 1 and 2 on W1.");
    let brought = post.comments.as_ref().expect("its comments");
    assert_eq!(brought.walkthrough, W1);
    let said: Vec<_> = brought
        .comments
        .iter()
        .map(|one| (one.number, one.label.as_str(), one.text.as_str()))
        .collect();
    assert_eq!(
        said,
        [
            (
                1,
                r#"Stop 1, "the table", row 2 "second""#,
                "Is that with an empty disk cache?"
            ),
            (2, "Stop 1, src/thumbs.py, line 2", "Why sha256?"),
        ]
    );
    // The Foreman hears of it as of every post in a ticket.
    let (read, _) = store.take_new(&floor, "after", 50).expect("reads");
    assert_eq!(
        read.iter().filter(|post| post.comments.is_some()).count(),
        1
    );
    // The text is with the walkthrough alone, and the post names it.
    let text = "posts WHERE text LIKE '%sha256%'";
    assert_eq!(count(&folder, text), 0);
    let conversation = store
        .ticket(&Human, &repo(), ticket)
        .expect("it")
        .ticket
        .conversation_id;
    let posts = store
        .posts(&Human, conversation, None, None)
        .expect("posts")
        .posts;
    let named = posts
        .last()
        .and_then(|post| post.comments.clone())
        .expect("names them");
    assert_eq!((named.walkthrough, named.comments), (W1, vec![1, 2]));
}

#[test]
fn once_the_job_is_closed_the_foreman_alone_hears() {
    let (folder, store, ticket) = started();
    walk(&store, &operator(1), ticket);
    store
        .close_agent(&Human, &AgentId::mint(1), Some("done"), 35)
        .expect("closed");
    // Somebody else has the ticket by now, and did not make what the comment is about.
    let claim = act(hopper_protocol::TicketAction::Claim, "");
    store
        .act_on_ticket(&operator(2), &repo(), ticket, &claim, 36)
        .expect("claimed");
    keep(&store, stop(1), "Still there?");
    store.send_comments(&Human, &repo(), W1, 41).expect("sent");
    let to = |agent: &AgentId| {
        let post = "(SELECT post_id FROM walkthrough_comments)";
        count(
            &folder,
            &format!(
                "deliveries WHERE post_id = {post} AND agent_id = '{}'",
                agent.as_str()
            ),
        )
    };
    let heard = [&AgentId::mint(1), &AgentId::mint(2), &floor_agent(1)].map(to);
    assert_eq!(heard, [0, 0, 1]);
}

#[test]
fn a_comment_is_changed_and_taken_back_until_it_is_sent() {
    let (_folder, store, ticket) = started();
    walk(&store, &operator(1), ticket);
    let first = keep(&store, stop(1), "frist").number;
    let second = keep(&store, stop(2), "no").number;
    let edited = store
        .edit_comment(&Human, &repo(), (W1, first), " first ", 41)
        .expect("changed");
    assert_eq!(edited.text, "first");
    store
        .take_back_comment(&Human, &repo(), (W1, second), 41)
        .expect("gone");
    let again = store.take_back_comment(&Human, &repo(), (W1, second), 41);
    assert_eq!(refused(again), RefusalKind::NotFound);
    for agent in [foreman(1), operator(1)] {
        let edit = store.edit_comment(&agent, &repo(), (W1, first), "mine", 41);
        assert_eq!(refused(edit), RefusalKind::Forbidden);
        let gone = store.take_back_comment(&agent, &repo(), (W1, first), 41);
        assert_eq!(refused(gone), RefusalKind::Forbidden);
        let send = store.send_comments(&agent, &repo(), W1, 41);
        assert_eq!(refused(send), RefusalKind::Forbidden);
    }
    // It waits, so there is nothing yet that an answer could stand under.
    let early = about(Place::Comment { number: first }, "and");
    let early = store.write_comment(&Human, &repo(), W1, &early, 41);
    assert_eq!(refused(early), RefusalKind::Conflict);

    store.send_comments(&Human, &repo(), W1, 42).expect("sent");
    let late = store.edit_comment(&Human, &repo(), (W1, first), "other", 43);
    assert_eq!(refused(late), RefusalKind::Conflict);
    let late = store.take_back_comment(&Human, &repo(), (W1, first), 43);
    assert_eq!(refused(late), RefusalKind::Conflict);
    // The number of the one that was taken back is not given out again.
    assert_eq!(keep(&store, stop(1), "more").number, 3);
}

#[test]
fn an_agents_answer_is_sent_at_once_and_waits_to_be_read() {
    let (_folder, store, ticket) = started();
    walk(&store, &operator(1), ticket);
    keep(&store, stop(1), "Why?");
    store.send_comments(&Human, &repo(), W1, 41).expect("sent");
    let under = |number| Place::Comment { number };
    let answer = store
        .write_comment(&operator(1), &repo(), W1, &about(under(1), "Because."), 42)
        .expect("answered");
    assert_eq!(
        (answer.sent_at, answer.label.as_str()),
        (Some(42), "Answer to comment 1")
    );
    // An answer to the answer stands under the same comment.
    assert_eq!(keep(&store, under(answer.number), "I see.").place, under(1));

    let unread = || {
        let one = store
            .walkthrough(&Human, &repo(), W1)
            .expect("reads")
            .walkthrough;
        (one.unread, one.read_through)
    };
    assert_eq!(unread(), (1, 0));
    for (through, now) in [(2, (0, 2)), (1, (0, 2)), (99, (0, 3))] {
        store
            .mark_comments_read(&Human, &repo(), W1, through, 43)
            .expect("read");
        assert_eq!(unread(), now);
    }
    let by_agent = store.mark_comments_read(&operator(1), &repo(), W1, 3, 43);
    assert_eq!(refused(by_agent), RefusalKind::Forbidden);
}

#[test]
fn a_comment_that_is_kept_again_is_there_once_and_not_too_many_wait() {
    let (_folder, store, ticket) = started();
    walk(&store, &operator(1), ticket);
    let wanted = |key: &str| hopper_protocol::KeepComment {
        key: Some(key.into()),
        ..about(stop(1), "once")
    };
    let kept = |key: &str| store.write_comment(&Human, &repo(), W1, &wanted(key), 40);
    assert_eq!(kept("k-0").expect("kept"), kept("k-0").expect("the same"));
    let by_other = store.write_comment(&operator(1), &repo(), W1, &wanted("k-0"), 40);
    assert_eq!(refused(by_other), RefusalKind::Conflict);
    for n in 1..MAX_UNSENT {
        kept(&format!("k-{n}")).expect("kept");
    }
    assert_eq!(refused(kept("k-last")), RefusalKind::Conflict);
    let nowhere = store.write_comment(&Human, &repo(), W1, &about(stop(9), "where"), 40);
    // What is wrong with the place is not told as long as nothing more may wait.
    assert_eq!(refused(nowhere), RefusalKind::Conflict);
    store.send_comments(&Human, &repo(), W1, 41).expect("sent");
    let nowhere = store.write_comment(&Human, &repo(), W1, &about(stop(9), "where"), 42);
    assert_eq!(refused(nowhere), RefusalKind::Invalid);
}

#[test]
fn the_feed_tells_of_each_change_and_carries_no_words() {
    let (folder, store, ticket) = started();
    let changed = ChangeBody::WalkthroughChanged { number: W1, ticket };
    let mut cursor = store.changes_after(None).expect("the feed").cursor;
    let mut told = |what: &str| {
        let (changes, next) = feed(&store, cursor);
        cursor = next;
        assert_eq!(
            changes.iter().filter(|c| **c == changed).count(),
            1,
            "{what}: {changes:?}"
        );
    };
    walk(&store, &operator(1), ticket);
    told("made");
    keep(&store, stop(1), "kestrel");
    told("kept");
    store
        .edit_comment(&Human, &repo(), (W1, 1), "kestrel two", 41)
        .expect("changed");
    told("changed");
    keep(&store, stop(1), "kestrel three");
    told("kept");
    store
        .take_back_comment(&Human, &repo(), (W1, 2), 41)
        .expect("gone");
    told("taken back");
    store.send_comments(&Human, &repo(), W1, 41).expect("sent");
    told("sent");
    let answer = about(Place::Comment { number: 1 }, "kestrel four");
    store
        .write_comment(&operator(1), &repo(), W1, &answer, 42)
        .expect("answered");
    told("answered");
    store
        .mark_comments_read(&Human, &repo(), W1, 3, 43)
        .expect("read");
    told("read");
    // Nothing is different, so nothing is told.
    store
        .mark_comments_read(&Human, &repo(), W1, 3, 43)
        .expect("read");
    store
        .send_comments(&Human, &repo(), W1, 43)
        .expect("nothing to send");
    assert_eq!(feed(&store, cursor).0, []);
    assert_eq!(
        count(
            &folder,
            "changes WHERE body LIKE '%kestrel%' OR body LIKE '%humbnail%'"
        ),
        0
    );
}
