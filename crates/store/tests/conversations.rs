//! Channels, posts and read marks.

mod common;

use common::*;
use hopper_domain::AgentId;
use hopper_domain::Caller::{self, Human};
use hopper_domain::RefusalKind::{Conflict, Forbidden, Invalid, NotFound};
use hopper_domain::tickets::{CloseReason, TicketNumber};
use hopper_protocol::*;
use hopper_store::Store;

fn say(text: &str, key: Option<&str>) -> WritePost {
    WritePost {
        text: text.into(),
        key: key.map(str::to_owned),
        mentions: vec![],
        attachments: vec![],
    }
}

fn channel(name: &str) -> OpenChannel {
    OpenChannel {
        worksite: repo(),
        name: name.into(),
        description: String::new(),
    }
}

fn general(store: &Store) -> Conversation {
    store
        .conversations(&Human, Some(&repo()), false)
        .expect("list")
        .remove(0)
}

fn names(store: &Store, archived: bool) -> Vec<String> {
    let found = store
        .conversations(&Human, Some(&repo()), archived)
        .expect("list");
    found
        .into_iter()
        .filter_map(|c| match c.about {
            ConversationKind::Channel { name, .. } => Some(name),
            ConversationKind::Ticket { number, .. } => Some(number.to_string()),
            // Every agent has one, and `sessions.rs` tests them.
            ConversationKind::Direct { .. } => None,
        })
        .collect()
}

#[test]
fn a_post_sent_twice_is_written_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    let first = store
        .write_post(&Human, id, &say(" hello ", Some("k")), 5)
        .expect("post");
    assert_eq!((first.text.as_str(), first.at), ("hello", 5));
    assert_eq!(
        store.write_post(&Human, id, &say("hello", Some("k")), 9),
        Ok(first.clone())
    );
    let page = store.posts(&Human, id, None, None).expect("read");
    assert_eq!(page.posts, [first]);
    assert_eq!(
        refused(store.write_post(&foreman(1), id, &say("x", Some("k")), 9)),
        Conflict
    );
    let release = store
        .open_channel(&Human, &channel("release"), 6)
        .expect("open");
    assert_eq!(
        refused(store.write_post(&Human, release.id, &say("x", Some("k")), 9)),
        Conflict
    );
}

#[test]
fn pages_go_back_to_the_first_post() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    for n in 1..=7 {
        store
            .write_post(&Human, id, &say(&n.to_string(), None), n)
            .expect("post");
    }
    let mut before = None;
    let mut seen = Vec::new();
    for (texts, older) in [("567", true), ("234", true), ("1", false)] {
        let page = store.posts(&Human, id, before, Some(3)).expect("read");
        let found: String = page.posts.iter().map(|p| p.text.as_str()).collect();
        assert_eq!((found.as_str(), page.older), (texts, older));
        before = Some(page.posts[0].id);
        seen.push(found);
    }
    assert_eq!(
        store
            .posts(&Human, id, None, Some(7))
            .expect("read")
            .posts
            .len(),
        7
    );
}

#[test]
fn read_marks_only_move_forward_and_only_to_what_is_there() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    let posts: Vec<i64> = ["a", "b"]
        .iter()
        .map(|t| {
            store
                .write_post(&foreman(1), id, &say(t, None), 5)
                .expect("post")
                .id
        })
        .collect();
    store
        .write_post(&Human, id, &say("mine", None), 6)
        .expect("post");
    let elsewhere = file(&store, "makes an id in another conversation");
    assert!(elsewhere.0 > 0);
    assert_eq!(general(&store).unread, 2);

    store.mark_read(&Human, id, posts[0], 7).expect("mark");
    assert_eq!(
        (general(&store).unread, general(&store).read_through),
        (1, posts[0])
    );
    store.mark_read(&Human, id, i64::MAX, 7).expect("mark");
    assert_eq!(
        general(&store).read_through,
        posts[1] + 1,
        "the newest post here"
    );
    let cursor = store.changes_after(None).expect("start").cursor;
    store.mark_read(&Human, id, posts[0], 8).expect("mark");
    assert_eq!(general(&store).unread, 0);
    assert_eq!(store.changes_after(None).expect("start").cursor, cursor);
    assert_eq!(refused(store.mark_read(&foreman(1), id, 1, 9)), Forbidden);
}

#[test]
fn channels_open_archive_and_come_back() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let refused_to = |by: &Caller| {
        assert_eq!(
            refused(store.open_channel(by, &channel("release"), 5)),
            Forbidden
        );
        let id = general(&store).id;
        assert_eq!(refused(store.archive_channel(by, id, false, 5)), Forbidden);
    };
    refused_to(&foreman(1));
    refused_to(&operator(1));
    let release = store
        .open_channel(&Human, &channel("#Release"), 5)
        .expect("open");
    assert_eq!(
        store.open_channel(&Human, &channel("release"), 6),
        Ok(release.clone())
    );
    assert_eq!(names(&store, false), ["general", "release"]);
    store
        .archive_channel(&Human, release.id, true, 7)
        .expect("archive");
    assert_eq!(names(&store, false), ["general"]);
    assert_eq!(names(&store, true), ["general", "release"]);
    assert_eq!(
        refused(store.write_post(&Human, release.id, &say("x", None), 8)),
        Conflict
    );
    assert_eq!(
        refused(store.open_channel(&Human, &channel("release"), 8)),
        Conflict
    );
    store
        .archive_channel(&Human, release.id, false, 9)
        .expect("back");
    store
        .write_post(&Human, release.id, &say("x", None), 10)
        .expect("post");
    assert_eq!(
        refused(store.archive_channel(&Human, general(&store).id, true, 11)),
        Conflict
    );
    let ticket = file(&store, "t");
    let ticket = store.ticket(&Human, &repo(), ticket).expect("get").ticket;
    assert_eq!(
        refused(store.archive_channel(&Human, ticket.conversation_id, true, 11)),
        NotFound
    );
}

fn edit(name: Option<&str>, description: Option<&str>) -> EditChannel {
    EditChannel {
        archived: None,
        name: name.map(str::to_owned),
        description: description.map(str::to_owned),
    }
}

/// The name and the description of a channel, as the person is shown them.
fn shown(conversation: &Conversation) -> (&str, &str) {
    match &conversation.about {
        ConversationKind::Channel {
            name, description, ..
        } => (name, description),
        other => panic!("no channel: {other:?}"),
    }
}

#[test]
fn a_channel_is_renamed_unless_the_name_is_taken() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let open = |worksite, name: &str| {
        let wanted = OpenChannel {
            worksite,
            ..channel(name)
        };
        store.open_channel(&Human, &wanted, 5).expect("open").id
    };
    let design = open(repo(), "design");
    let release = open(repo(), "release");
    open(other(), "shipping");
    let rename = |id, name: &str| store.edit_channel(&Human, id, &edit(Some(name), None), 6);

    let renamed = rename(release, "#Shipping").expect("a name of another worksite is free here");
    assert_eq!(shown(&renamed), ("shipping", ""));
    assert_eq!(names(&store, false), ["design", "general", "shipping"]);
    for taken in ["design", "general"] {
        assert_eq!(refused(rename(release, taken)), Conflict, "{taken}");
    }
    let general = store.channel(&Human, &repo(), "general").expect("general");
    assert_eq!(refused(rename(general, "talk")), Conflict);
    assert_eq!(refused(rename(release, "two words")), Invalid);

    store
        .archive_channel(&Human, design, true, 7)
        .expect("away");
    assert_eq!(refused(rename(release, "design")), Conflict);
    assert_eq!(
        shown(&rename(design, "drawing").expect("archived")).0,
        "drawing"
    );
    assert_eq!(
        shown(&rename(release, "design").expect("freed")).0,
        "design"
    );
}

#[test]
fn a_description_is_set_changed_and_emptied() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let wanted = OpenChannel {
        description: " What ships ".into(),
        ..channel("release")
    };
    let opened = store.open_channel(&Human, &wanted, 5).expect("open");
    assert_eq!(shown(&opened), ("release", "What ships"));
    // Opening it again answers with it as it is.
    assert_eq!(
        store.open_channel(&Human, &channel("release"), 6),
        Ok(opened)
    );

    let general = general(&store).id;
    for text in ["Whatever else", "The rest", ""] {
        let edited = store
            .edit_channel(&Human, general, &edit(Some("general"), Some(text)), 7)
            .expect("edit");
        assert_eq!(shown(&edited), ("general", text));
    }
    let long = "a".repeat(201);
    let refusal = store.edit_channel(&Human, general, &edit(None, Some(&long)), 8);
    assert_eq!(refused(refusal), Invalid);
}

#[test]
fn only_the_person_edits_a_channel_and_a_refused_edit_changes_nothing() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    for by in [foreman(1), operator(1)] {
        let refusal = store.edit_channel(&by, id, &edit(None, Some("mine")), 5);
        assert_eq!(refused(refusal), Forbidden);
    }
    let both = edit(Some("talk"), Some("Not kept"));
    assert_eq!(refused(store.edit_channel(&Human, id, &both, 5)), Conflict);
    assert_eq!(shown(&general(&store)), ("general", ""));
}

#[test]
fn a_foreman_is_told_the_open_channels_of_its_worksite_and_nothing_else() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    file(&store, "has a conversation too");
    let open = |worksite, name: &str| {
        let wanted = OpenChannel {
            worksite,
            name: name.into(),
            description: String::new(),
        };
        store.open_channel(&Human, &wanted, 5).expect("open").id
    };
    open(repo(), "release");
    let design = open(repo(), "design");
    open(other(), "elsewhere");
    let described = EditChannel {
        archived: None,
        name: None,
        description: Some("What to build".into()),
    };
    store
        .edit_channel(&Human, design, &described, 5)
        .expect("described");
    let listed = |floor, worksite| {
        let found = store.open_channels(&foreman(floor), &worksite)?;
        Ok::<_, hopper_store::StoreError>(found.into_iter().map(|one| one.name).collect::<Vec<_>>())
    };
    let archive = |archived| {
        store
            .archive_channel(&Human, design, archived, 6)
            .expect("archive");
    };
    let told = store.open_channels(&foreman(1), &repo()).expect("told");
    let told: Vec<_> = told.iter().map(|one| one.description.as_str()).collect();
    assert_eq!(told, ["What to build", "", ""]);
    let all = Ok(["design", "general", "release"].map(String::from).to_vec());
    assert_eq!(listed(1, repo()), all);
    archive(true);
    assert_eq!(
        listed(1, repo()),
        Ok(["general", "release"].map(String::from).to_vec())
    );
    archive(false);
    assert_eq!(listed(1, repo()), all);
    assert_eq!(
        listed(3, other()),
        Ok(["elsewhere", "general"].map(String::from).to_vec())
    );
    assert_eq!(
        refused(store.open_channels(&operator(1), &repo())),
        Forbidden
    );
}

#[test]
fn an_operator_sees_and_uses_its_own_line_and_its_worksites_tickets_only() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = file(&store, "t");
    let id = store
        .ticket(&Human, &repo(), number)
        .expect("get")
        .ticket
        .conversation_id;
    let seen = store
        .conversations(&operator(1), None, false)
        .expect("list");
    let [line, ticket] = seen.as_slice() else {
        panic!("{seen:?}");
    };
    assert_eq!(ticket.id, id);
    let own = AgentId::mint(1);
    assert!(matches!(
        &line.about,
        ConversationKind::Direct { agent: Person::Operator { agent_id, .. } } if *agent_id == own
    ));
    store
        .write_post(&operator(1), id, &say("on it", None), 5)
        .expect("post");
    for (caller, conversation) in [(operator(1), general(&store).id), (operator(5), id)] {
        assert_eq!(
            refused(store.posts(&caller, conversation, None, None)),
            Forbidden
        );
        assert_eq!(
            refused(store.write_post(&caller, conversation, &say("x", None), 6)),
            Forbidden
        );
    }
    assert_eq!(refused(store.posts(&Human, 999, None, None)), NotFound);
}

#[test]
fn a_closed_ticket_stays_listed_while_something_agents_said_is_unread() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = file(&store, "t");
    let line = line_of(&store, number).id;
    store
        .write_post(&foreman(1), line, &say("a word", None), 5)
        .expect("post");
    // The close is a change of state, which does not count as unread: it is the talk that keeps the ticket listed.
    let close = TicketAction::Close {
        reason: CloseReason::Dropped,
    };
    let ticket = moved(&store, &foreman(1), number, close);
    assert_eq!(names(&store, false), ["general", "#1"]);
    store
        .mark_read(&Human, ticket.conversation_id, i64::MAX, 9)
        .expect("mark");
    assert_eq!(names(&store, false), ["general"]);
}

#[test]
fn a_question_is_a_post_and_so_is_its_answer() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let ticket = ready(&store, "t");
    let here = moved(&store, &operator(1), ticket, TicketAction::Claim).conversation_id;
    let hears = |post: &Post| -> Vec<Person> {
        let receipts = post.receipts.iter();
        receipts.map(|receipt| receipt.agent.clone()).collect()
    };
    let is_boss = |all: &[Person]| matches!(all, [Person::Foreman { agent_id, .. }] if *agent_id == floor_agent(1));
    let question = WritePost {
        mentions: vec![floor_agent(1)],
        ..say("Which?", None)
    };
    let asked = store.write_post(&operator(1), here, &question, 5);
    assert!(is_boss(&hears(&asked.expect("post"))));
    let answer = store.write_post(&foreman(1), here, &say("The first.", None), 6);
    assert!(matches!(
        hears(&answer.expect("post"))[..],
        [Person::Operator { .. }]
    ));

    // What only the person can decide goes to them in a channel, and so comes their answer.
    let general = general(&store).id;
    let asked = store.write_post(&foreman(1), general, &say("Which?", None), 7);
    assert_eq!(hears(&asked.expect("post")), []);
    let answer = store.write_post(&Human, general, &say("The second.", None), 8);
    assert!(is_boss(&hears(&answer.expect("post"))));
}

#[test]
fn a_summary_takes_the_place_of_the_one_it_was_made_from_and_of_no_other() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let id = general(&store).id;
    let fill = || {
        let long = "é".repeat(8000);
        let ids = (0..12).map(|_| store.write_post(&Human, id, &say(&long, None), 5));
        ids.map(|post| post.expect("post").id).collect::<Vec<_>>()
    };
    assert_eq!(store.due_fold(&[]), Ok(None));
    let ids = fill();
    let due = store.due_fold(&[]).expect("reads").expect("due");
    let folded: Vec<i64> = due.posts.iter().map(|post| post.id).collect();
    assert_eq!((folded, due.summary.clone()), (ids[..2].to_vec(), None));
    assert_eq!(
        (due.worksite.clone(), due.channel.as_str()),
        (repo(), "general")
    );
    assert_eq!(store.due_fold(&[id]), Ok(None), "left alone");

    store.fold(&due, "First.", 6).expect("fold");
    assert_eq!(store.due_fold(&[]), Ok(None));
    fill();
    let next = store.due_fold(&[]).expect("reads").expect("due");
    assert_eq!(next.posts[0].id, ids[2]);
    assert_eq!(next.summary.as_ref().map(|s| s.through), Some(ids[1]));
    store.fold(&next, "Second.", 7).expect("fold");
    // These came too late: another summary stands there by now.
    store.fold(&due, "First again.", 8).expect("fold");
    store.fold(&next, "Second again.", 8).expect("fold");
    let all = store.summaries(&repo()).expect("reads");
    let all: Vec<_> = all
        .iter()
        .map(|(at, s)| (at.as_str(), s.text.as_str()))
        .collect();
    assert_eq!(all, [("general", "Second.")]);
    assert_eq!(store.summaries(&other()), Ok(vec![]));
    let page = store.posts(&Human, id, None, None).expect("posts");
    assert_eq!(
        (page.posts.len(), page.older),
        (24, false),
        "every post stays"
    );
}

/// The line of a ticket, as the list gives it, with its unread count.
fn line_of(store: &Store, number: TicketNumber) -> Conversation {
    store
        .conversations(&Human, Some(&repo()), false)
        .expect("list")
        .into_iter()
        .find(|c| matches!(c.about, ConversationKind::Ticket { number: n, .. } if n == number))
        .expect("the ticket's line")
}

#[test]
fn a_ticket_is_unread_for_what_agents_said_and_not_for_its_changes() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = ready(&store, "t");
    let id = line_of(&store, number).id;
    // A claim carries words of its own, which do not count.
    moved(&store, &operator(1), number, TicketAction::Claim);
    assert_eq!(line_of(&store, number).unread, 0);
    store
        .write_post(&foreman(1), id, &say("a word", None), 5)
        .expect("post");
    store
        .write_post(&Human, id, &say("mine", None), 6)
        .expect("post");
    assert_eq!(
        line_of(&store, number).unread,
        1,
        "the agent's word, not the person's"
    );
    moved(&store, &operator(1), number, TicketAction::Finish);
    assert_eq!(line_of(&store, number).unread, 1, "a finish adds nothing");
}

#[test]
fn tickets_that_exist_when_the_dot_comes_start_as_read_and_a_channel_does_not_move() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let talked = ready(&store, "talked");
    let read = ready(&store, "read");
    let talked_id = line_of(&store, talked).id;
    let read_id = line_of(&store, read).id;
    let chat = general(&store).id;
    let unread = store
        .write_post(&foreman(1), talked_id, &say("unread", None), 5)
        .expect("post");
    store
        .write_post(&foreman(1), read_id, &say("seen", None), 5)
        .expect("post");
    store.mark_read(&Human, read_id, i64::MAX, 6).expect("mark");
    store
        .write_post(&foreman(1), chat, &say("chat", None), 5)
        .expect("post");
    let channel_before = general(&store);
    assert_eq!(channel_before.unread, 1);
    // A read point that is already past the newest post must not come back: the file is changed behind the store.
    let raw = folder.raw();
    raw.execute(
        "UPDATE conversations SET read_through = read_through + 50 WHERE id = ?1",
        [read_id],
    )
    .expect("ahead");
    let ahead = line_of(&store, read).read_through;
    // The store as it stood before the dot came: the migration runs on it.
    raw.execute_batch(include_str!("../migrations/0013_ticket_dots.sql"))
        .expect("the migration");
    let talked_after = line_of(&store, talked);
    assert_eq!(
        talked_after.read_through, unread.id,
        "moved to its newest post"
    );
    assert_eq!(
        talked_after.unread, 0,
        "what was said before the dot is read"
    );
    assert_eq!(
        line_of(&store, read).read_through,
        ahead,
        "never moved back"
    );
    let channel_after = general(&store);
    assert_eq!(
        (channel_after.unread, channel_after.read_through),
        (channel_before.unread, channel_before.read_through),
        "a channel does not move"
    );
}

#[test]
fn a_ticket_line_says_the_ticket_it_is_under() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let parent = file(&store, "whole");
    let child = store
        .file_ticket(
            &Human,
            &FileTicket {
                parent: Some(parent),
                ..wanted("part")
            },
            0,
            1,
        )
        .expect("file")
        .number;
    let line = |number: TicketNumber| {
        store
            .conversations(&Human, Some(&repo()), true)
            .expect("list")
            .into_iter()
            .find(|c| matches!(c.about, ConversationKind::Ticket { number: n, .. } if n == number))
            .expect("the ticket's line")
    };
    let parent_of = |c: &Conversation| match &c.about {
        ConversationKind::Ticket { parent, .. } => *parent,
        _ => panic!("a ticket's line"),
    };
    assert_eq!(parent_of(&line(child)), Some(parent));
    assert_eq!(parent_of(&line(parent)), None);
}

#[test]
fn posts_are_numbered_by_worksite_and_found_by_number() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let there = store
        .channel(&Human, &other(), "general")
        .expect("a channel");
    let here = general(&store).id;
    let write = |id, text: &str| {
        store
            .write_post(&Human, id, &say(text, None), 5)
            .expect("post")
    };
    // The other worksite writes first, so that no id here is the number.
    for text in ["x", "y", "z"] {
        write(there, text);
    }
    let first = write(here, "a");
    file(&store, "t");
    let last = write(here, "b");
    assert_eq!(
        (first.number, last.number),
        (1, 3),
        "filing a ticket is a post too"
    );
    assert!(first.id > 3 && last.id > first.id);
    assert_eq!(write(there, "again").number, 4);

    let read = |worksite, number| store.post(&foreman(1), &worksite, number);
    assert_eq!(read(repo(), 1).expect("the post"), first);
    assert_eq!(read(repo(), 3).expect("the post"), last);
    assert_eq!(
        refused(read(repo(), 4)),
        NotFound,
        "only the other worksite has it"
    );
    assert_eq!(refused(store.post(&operator(1), &other(), 4)), Forbidden);

    let before = |number| {
        let page = store.posts_before_number(&foreman(1), here, number, None);
        let posts = page.expect("read").posts;
        posts.iter().map(|post| post.number).collect::<Vec<_>>()
    };
    assert_eq!(
        [before(None), before(Some(3)), before(Some(1))],
        [vec![1, 3], vec![1], vec![]]
    );
    // One that is in another conversation still says where to go on from.
    assert_eq!([before(Some(2)), before(Some(99))], [vec![1], vec![1, 3]]);
}

#[test]
fn posts_written_at_the_same_moment_get_a_number_each() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let line = |worksite, name| store.channel(&Human, &worksite, name).expect("a channel");
    let (here, there) = (line(repo(), "general"), line(other(), "general"));
    let ticket = line_of(&store, file(&store, "t")).id;
    // Each has the file open for itself, as two programs would.
    let together = std::sync::Barrier::new(6);
    std::thread::scope(|scope| {
        for conversation in [here, ticket, there].repeat(2) {
            let (together, store) = (&together, folder.open());
            scope.spawn(move || {
                together.wait();
                for _ in 0..20 {
                    let post = store.write_post(&Human, conversation, &say("hi", None), 5);
                    post.expect("post");
                }
            });
        }
    });
    let numbers = |worksite: &str| -> Vec<i64> {
        let db = folder.raw();
        let sql = "SELECT s.number FROM posts s JOIN conversations c ON c.id = s.conversation_id
                   WHERE c.worksite = ?1 ORDER BY s.id";
        let mut query = db.prepare(sql).expect("a query");
        let found = query.query_map([worksite], |r| r.get(0)).expect("reads");
        found.collect::<Result<_, _>>().expect("numbers")
    };
    assert_eq!(numbers("/work/repo"), (1..=81).collect::<Vec<_>>());
    assert_eq!(numbers("/work/other"), (1..=40).collect::<Vec<_>>());
}
