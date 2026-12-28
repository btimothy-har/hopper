//! Tickets through the store. The rules have their own tests in `crates/domain`: these ask whether what they decide is
//! what is stored and read back.

mod common;

use common::*;
use hopper_domain::Caller::Human;
use hopper_domain::RefusalKind::{Conflict, Forbidden, Invalid, NotFound};
use hopper_domain::tickets::{
    CloseReason, HandIn, LinkKind, TicketNumber, TicketState, UpdateKind,
};
use hopper_domain::{AgentId, JobId};
use hopper_protocol::*;
use hopper_store::{Store, TicketFilter};

const CLAIM: TicketAction = TicketAction::Claim;
const CLOSE: TicketAction = TicketAction::Close {
    reason: CloseReason::Merged,
};

fn kinds(store: &Store, ticket: &Ticket) -> Vec<Option<UpdateKind>> {
    let page = store
        .posts(&Human, ticket.conversation_id, None, None)
        .expect("posts");
    page.posts.iter().map(|p| p.change).collect()
}

fn numbers(store: &Store, filter: &TicketFilter) -> Vec<u32> {
    let found = store.tickets(&Human, filter).expect("list").tickets;
    found.iter().map(|t| t.number.0).collect()
}

#[test]
fn a_filed_ticket_reads_back_whole_and_outlives_the_process() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let first = file(&store, "first");
    let mut new = wanted("  second ");
    new.parent = Some(first);
    new.waits_for = vec![first];
    new.labels = vec!["Web".into(), "api".into(), "web".into()];
    let ticket = store
        .file_ticket(&foreman(1), &new, 0x0503, 12)
        .expect("file");
    assert_eq!((ticket.number.0, ticket.title.as_str()), (2, "second"));
    assert_eq!(ticket.state, TicketState::New);
    assert_eq!(
        (ticket.parent, &ticket.open_waits[..]),
        (Some(first), &[first][..])
    );
    let labels: Vec<_> = ticket.labels.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(labels, ["api", "web"]);
    assert_ne!(ticket.labels[0].colour, ticket.labels[1].colour);
    assert!(
        matches!(&ticket.filed_by, Person::Foreman { agent_id, .. } if *agent_id == floor_agent(1))
    );
    assert_eq!(kinds(&store, &ticket), [Some(UpdateKind::Filed)]);
    drop(store);

    let store = folder.open();
    let detail = store.ticket(&Human, &repo(), ticket.number).expect("get");
    assert_eq!(detail.ticket, ticket);
    assert_eq!(detail.parent_ticket.expect("a parent").number, first);
    assert_eq!(detail.waits_for.len(), 1);
    let parent = store.ticket(&Human, &repo(), first).expect("get");
    assert_eq!(parent.child_tickets[0].number, ticket.number);
    assert_eq!(parent.ticket.children, ChildCount { all: 1, closed: 0 });
}

#[test]
fn numbers_count_in_each_worksite_and_links_stay_inside_it() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    file(&store, "here");
    let elsewhere = FileTicket {
        worksite: other(),
        ..wanted("there")
    };
    let there = store.file_ticket(&Human, &elsewhere, 0, 1).expect("file");
    assert_eq!(there.number.0, 1);
    let second = file(&store, "second here");
    assert_eq!(second.0, 2);
    let waits = FileTicket {
        waits_for: vec![second],
        ..elsewhere.clone()
    };
    assert_eq!(refused(store.file_ticket(&Human, &waits, 0, 1)), Invalid);
    let unknown = FileTicket {
        worksite: key("/work/nowhere"),
        ..elsewhere
    };
    assert_eq!(refused(store.file_ticket(&Human, &unknown, 0, 1)), NotFound);
    assert_eq!(
        refused(store.file_ticket(&operator(5), &wanted("x"), 0, 1)),
        Forbidden
    );
    assert_eq!(
        refused(store.ticket(&operator(5), &repo(), second)),
        Forbidden
    );
    assert_eq!(
        refused(store.ticket(&Human, &repo(), TicketNumber(9))),
        NotFound
    );
}

#[test]
fn filing_again_with_the_same_key_files_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let new = FileTicket {
        key: Some("k1".into()),
        ..wanted("once")
    };
    let first = store.file_ticket(&Human, &new, 0, 1).expect("file");
    assert_eq!(store.file_ticket(&Human, &new, 0, 2), Ok(first.clone()));
    assert_eq!(
        refused(store.file_ticket(&foreman(1), &new, 0, 3)),
        Conflict
    );
    let elsewhere = FileTicket {
        worksite: other(),
        ..new
    };
    assert_eq!(
        refused(store.file_ticket(&Human, &elsewhere, 0, 3)),
        Conflict
    );
    let post = WritePost {
        text: "hi".into(),
        key: Some("k1".into()),
        mentions: vec![],
        attachments: vec![],
    };
    assert_eq!(
        refused(store.write_post(&Human, first.conversation_id, &post, 4)),
        Conflict
    );
    assert_eq!(numbers(&store, &TicketFilter::default()), [1]);
}

#[test]
fn the_queue_is_one_list_whatever_moves() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    for title in ["a", "b", "c", "d"] {
        ready(&store, title);
    }
    assert_eq!(queue(&store), [(1, 1), (2, 2), (3, 3), (4, 4)]);
    moved(
        &store,
        &Human,
        TicketNumber(4),
        TicketAction::Rerank { rank: 1 },
    );
    assert_eq!(queue(&store), [(4, 1), (1, 2), (2, 3), (3, 4)]);
    let claimed = moved(&store, &operator(1), TicketNumber(1), CLAIM);
    assert_eq!((claimed.rank, claimed.held_since), (None, Some(20)));
    assert_eq!(queue(&store), [(4, 1), (2, 2), (3, 3)]);
    // A released ticket must not share a rank with the one that has it by then.
    moved(
        &store,
        &operator(1),
        TicketNumber(1),
        TicketAction::Release { rank: None },
    );
    assert_eq!(queue(&store), [(4, 1), (1, 2), (2, 3), (3, 4)]);
    moved(&store, &Human, TicketNumber(2), CLOSE);
    assert_eq!(queue(&store), [(4, 1), (1, 2), (3, 3)]);
}

#[test]
fn reordering_leaves_the_neighbours_change_time_alone() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (a, b) = (ready(&store, "a"), ready(&store, "b"));
    let rerank = act(TicketAction::Rerank { rank: 1 }, "");
    store
        .act_on_ticket(&Human, &repo(), b, &rerank, 99)
        .expect("rerank");
    let at = |n| {
        store
            .ticket(&Human, &repo(), n)
            .expect("get")
            .ticket
            .updated_at
    };
    assert_eq!((at(a), at(b)), (20, 99));
}

#[test]
fn an_action_leaves_its_words_its_links_and_an_entry() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = ready(&store, "work");
    let start = store.changes_after(None).expect("start").cursor;
    let mut claim = act(CLAIM, "");
    claim.branch = Some(" job/one ".into());
    let ticket = store
        .act_on_ticket(&operator(1), &repo(), number, &claim, 30)
        .expect("claim");
    assert_eq!(ticket.branch.as_deref(), Some("job/one"));
    assert!(matches!(&ticket.holder, Some(Person::Operator { job, .. }) if job.name == "job-1"));
    let told: Vec<_> = store
        .changes_after(Some(start))
        .expect("read")
        .changes
        .into_iter()
        .map(|c| c.body)
        .collect();
    assert_eq!(
        told[0],
        ChangeBody::TicketMoved {
            number,
            state: TicketState::Claimed
        }
    );
    assert!(matches!(told[1], ChangeBody::Posted { ticket: Some(n), .. } if n == number));
    assert_eq!(told.len(), 2);

    // Claiming what you hold writes nothing, but a new branch is still kept, and an old one can be the newest again.
    let quiet = store.changes_after(None).expect("start").cursor;
    assert_eq!(
        store.act_on_ticket(&operator(1), &repo(), number, &claim, 40),
        Ok(ticket.clone())
    );
    assert_eq!(store.changes_after(None).expect("start").cursor, quiet);
    for branch in ["job/two", "job/one"] {
        claim.branch = Some(branch.into());
        let ticket = store
            .act_on_ticket(&operator(1), &repo(), number, &claim, 50)
            .expect("claim");
        assert_eq!(ticket.branch.as_deref(), Some(branch));
    }
    let mut finish = act(TicketAction::Finish, "all done");
    finish.pull = Some("https://example.com/pull/1".into());
    let ticket = store
        .act_on_ticket(&operator(1), &repo(), number, &finish, 60)
        .expect("finish");
    assert!(
        matches!(&ticket.done_by, Some(Person::Operator { job, .. }) if job.id == JobId::mint(1))
    );
    assert_eq!((ticket.holder, ticket.held_since), (None, None));
    let detail = store.ticket(&Human, &repo(), number).expect("get");
    let links: Vec<_> = detail
        .links
        .iter()
        .map(|l| (l.kind, l.value.as_str()))
        .collect();
    assert_eq!(
        links,
        [
            (LinkKind::Branch, "job/two"),
            (LinkKind::Branch, "job/one"),
            (LinkKind::Pull, "https://example.com/pull/1")
        ]
    );
    let back = moved(&store, &Human, number, TicketAction::Return { rank: None });
    assert_eq!((back.done_by, back.rank), (None, Some(1)));
}

#[test]
fn a_ticket_does_not_close_over_open_children() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let parent = file(&store, "parent");
    let child = FileTicket {
        parent: Some(parent),
        ..wanted("child")
    };
    let child = store
        .file_ticket(&Human, &child, 0, 1)
        .expect("file")
        .number;
    let close = act(CLOSE, "");
    assert_eq!(
        refused(store.act_on_ticket(&Human, &repo(), parent, &close, 2)),
        Conflict
    );
    moved(&store, &Human, child, CLOSE);
    let closed = moved(&store, &Human, parent, CLOSE);
    assert_eq!(closed.closed_as, Some(CloseReason::Merged));
    assert_eq!(closed.children, ChildCount { all: 1, closed: 1 });
}

#[test]
fn an_edit_changes_what_it_names_and_an_empty_one_nothing() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let (a, b) = (file(&store, "a"), file(&store, "b"));
    let edit = EditTicket {
        title: Some("A".into()),
        parent: Some(Some(b)),
        waits_for: Some(vec![b]),
        labels: Some(vec!["web".into()]),
        ..EditTicket::default()
    };
    let detail = store
        .edit_ticket(&Human, &repo(), a, &edit, 1, 30)
        .expect("edit");
    assert_eq!(
        (detail.ticket.title.as_str(), detail.ticket.body.as_str()),
        ("A", "Do it.")
    );
    assert_eq!(
        (detail.ticket.parent, detail.ticket.open_waits),
        (Some(b), vec![b])
    );
    let cursor = store.changes_after(None).expect("start").cursor;
    for edit in [edit, EditTicket::default()] {
        let again = store
            .edit_ticket(&Human, &repo(), a, &edit, 9, 40)
            .expect("edit");
        assert_eq!(again.ticket.updated_at, 30);
    }
    assert_eq!(store.changes_after(None).expect("start").cursor, cursor);

    let up = EditTicket {
        parent: Some(None),
        labels: Some(vec![]),
        ..EditTicket::default()
    };
    let detail = store
        .edit_ticket(&Human, &repo(), a, &up, 0, 50)
        .expect("edit");
    assert_eq!((detail.ticket.parent, detail.ticket.labels), (None, vec![]));
    let under_itself = EditTicket {
        parent: Some(Some(a)),
        ..EditTicket::default()
    };
    assert_eq!(
        refused(store.edit_ticket(&Human, &repo(), a, &under_itself, 0, 60)),
        Invalid
    );
    assert_eq!(
        refused(store.edit_ticket(&operator(1), &repo(), a, &up, 0, 60)),
        Forbidden
    );
}

#[test]
fn a_label_keeps_its_colour() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let new = FileTicket {
        labels: vec!["web".into()],
        ..wanted("a")
    };
    let ticket = store.file_ticket(&Human, &new, 3, 1).expect("file");
    store.file_ticket(&Human, &new, 4, 1).expect("file");
    moved(&store, &Human, ticket.number, CLOSE);
    let elsewhere = FileTicket {
        worksite: other(),
        ..new
    };
    store.file_ticket(&Human, &elsewhere, 5, 1).expect("file");
    let expected = TicketLabel {
        name: "web".into(),
        colour: ticket.labels[0].colour,
    };
    assert_eq!(store.labels(&Human, &repo()), Ok(vec![expected]));
}

#[test]
fn lists_are_ordered_filtered_and_cut() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    for title in ["new", "second", "first", "old", "older", "mine"] {
        file(&store, title);
    }
    let labelled = EditTicket {
        labels: Some(vec!["web".into()]),
        ..EditTicket::default()
    };
    store
        .edit_ticket(&Human, &repo(), TicketNumber(2), &labelled, 0, 1)
        .expect("label");
    for n in [2, 3, 6] {
        moved(
            &store,
            &Human,
            TicketNumber(n),
            TicketAction::Promote { rank: None },
        );
    }
    moved(&store, &Human, TicketNumber(6), CLAIM);
    for (n, at) in [(5, 100), (4, 200)] {
        store
            .act_on_ticket(&Human, &repo(), TicketNumber(n), &act(CLOSE, ""), at)
            .expect("close");
    }
    let elsewhere = FileTicket {
        worksite: other(),
        ..wanted("there")
    };
    store.file_ticket(&Human, &elsewhere, 0, 1).expect("file");

    let here = TicketFilter {
        worksite: Some(repo()),
        ..TicketFilter::default()
    };
    assert_eq!(numbers(&store, &here), [1, 3, 2, 6]);
    assert_eq!(numbers(&store, &TicketFilter::default()).len(), 5);
    let closed = TicketFilter {
        states: vec![TicketState::Closed],
        ..here.clone()
    };
    assert_eq!(numbers(&store, &closed), [4, 5]);
    let web = TicketFilter {
        label: Some("WEB".into()),
        ..here.clone()
    };
    assert_eq!(numbers(&store, &web), [2]);
    let two = TicketFilter {
        limit: Some(2),
        ..here
    };
    assert!(store.tickets(&Human, &two).expect("list").more);
    assert_eq!(numbers(&store, &two), [1, 3]);
    let theirs = store
        .tickets(&operator(5), &TicketFilter::default())
        .expect("list");
    assert!(theirs.tickets.iter().all(|t| t.worksite == other()));
}

#[test]
fn an_assignment_is_told_undone_and_withdrawn() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let number = ready(&store, "work");
    let to = |n: u64, text: Option<&str>| AssignTicket {
        job_id: JobId::mint(n),
        text: text.map(str::to_owned),
        rules: vec![],
        limits: vec![],
        blueprint: None,
        seen_holder: None,
        key: None,
    };
    let assign = |caller: &hopper_domain::Caller, n, text| {
        store.assign_ticket(caller, &repo(), number, &to(n, text), HandIn::Commit, 30)
    };
    let one = assign(&foreman(1), 1, Some("please")).expect("assign");
    assert_eq!(
        one.response
            .ticket
            .assigned_to
            .as_ref()
            .expect("a job")
            .name,
        "job-1"
    );
    let posts = store
        .posts(&Human, one.response.ticket.conversation_id, None, None)
        .expect("posts");
    let last = posts.posts.last().expect("a post");
    assert!(last.text.contains("## Where to start\nplease\n"));
    assert_eq!(last.change, None);

    // Something else moves in between. The ticket must not stay with a job that never heard of it.
    let two = assign(&foreman(1), 2, None).expect("assign");
    ready(&store, "unrelated");
    let undo = |assigned: &hopper_store::Assigned| {
        let undo = assigned.undo.as_ref().expect("assigned");
        store.undo_assignment(&repo(), number, undo, 40)
    };
    assert_eq!(undo(&two), Ok(true));
    let now = || store.ticket(&Human, &repo(), number).expect("get").ticket;
    assert_eq!(now().assigned_to.expect("a job").id, JobId::mint(1));
    assert_eq!(undo(&two), Ok(false));

    let ticket = store
        .withdraw_assignment(&foreman(1), &repo(), number, 50)
        .expect("withdraw");
    assert_eq!(ticket.assigned_to, None);
    let claim = act(CLAIM, "");
    assert_eq!(
        refused(store.act_on_ticket(&operator(1), &repo(), number, &claim, 51)),
        Forbidden
    );
    assign(&foreman(1), 1, None).expect("assign again");
    store
        .act_on_ticket(&operator(1), &repo(), number, &claim, 52)
        .expect("claim");

    // Somebody the caller did not see holds it: nothing changes.
    let outcome = assign(&Human, 3, Some("yours")).expect("an answer");
    assert!(!outcome.response.assigned && outcome.undo.is_none());
    assert_eq!(now().assigned_to, None);
    assert_eq!(refused(assign(&Human, 5, None)), Invalid);
    assert_eq!(refused(assign(&Human, 77, None)), NotFound);
}

#[test]
fn a_session_end_frees_everything_its_agent_held() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let held: Vec<_> = ["a", "b", "c"].iter().map(|t| ready(&store, t)).collect();
    for number in &held[..2] {
        moved(&store, &operator(1), *number, CLAIM);
    }
    moved(&store, &operator(1), held[1], TicketAction::Block);
    moved(&store, &operator(2), held[2], CLAIM);
    let released = store
        .release_held_by(&AgentId::mint(1), 30)
        .expect("release");
    assert_eq!(released, [(repo(), held[0]), (repo(), held[1])]);
    // Both had stood first when they left, and each goes back to where it stood.
    assert_eq!(queue(&store), [(2, 1), (1, 2)]);
    let ticket = store.ticket(&Human, &repo(), held[0]).expect("get").ticket;
    let last = store
        .posts(&Human, ticket.conversation_id, None, None)
        .expect("posts")
        .posts
        .pop()
        .expect("a post");
    assert_eq!(
        (last.author, last.change),
        (Person::Program, Some(UpdateKind::ReleaseSessionEnd))
    );
    assert_eq!(store.release_held_by(&AgentId::mint(1), 31), Ok(vec![]));
}
