//! The summaries of channels for the person.

mod common;

use common::*;
use hopper_domain::Caller::Human;
use hopper_domain::RefusalKind::{Forbidden, Invalid, NotFound};
use hopper_domain::channel_summaries::{Parts, Point, QUIET_MS};
use hopper_protocol::*;
use hopper_store::{DueSummary, Store, Summing};
use std::collections::HashMap;

/// A store whose first worksite has a channel `general`.
struct Channel {
    store: Store,
    id: i64,
    _folder: Folder,
}

impl Channel {
    fn new() -> Self {
        let folder = Folder::new();
        let store = folder.open();
        crew(&store);
        let id = store.channel(&Human, &repo(), "general").expect("general");
        Self {
            store,
            id,
            _folder: folder,
        }
    }

    /// Posts at the times `at`. Answers with their ids.
    fn say(&self, at: std::ops::RangeInclusive<i64>, text: &str) -> Vec<i64> {
        let post = WritePost {
            text: text.into(),
            key: None,
            mentions: vec![],
            attachments: vec![],
        };
        at.map(|at| self.store.write_post(&Human, self.id, &post, at))
            .map(|post| post.expect("post").id)
            .collect()
    }

    fn look(&self, now: i64) -> Summing {
        let next = self.store.due_summary(&HashMap::new(), now);
        next.expect("reads")
    }

    fn due(&self, now: i64) -> DueSummary {
        match self.look(now) {
            Summing::Now(due) => *due,
            other => panic!("nothing is due: {other:?}"),
        }
    }

    fn read(&self) -> Option<ChannelSummary> {
        let read = self.store.channel_summary(&Human, self.id);
        read.expect("reads").summary
    }

    fn changes(&self, after: i64) -> Vec<ChangeBody> {
        let changes = self.store.changes_after(Some(after)).expect("reads");
        changes.changes.into_iter().map(|c| c.body).collect()
    }

    fn cursor(&self) -> i64 {
        self.store.changes_after(None).expect("reads").cursor
    }
}

fn point(text: &str, post: i64) -> Point {
    Point {
        text: text.into(),
        post,
    }
}

fn says(context: &str, waiting: Vec<Point>) -> Parts {
    Parts {
        context: context.into(),
        waiting,
        recap: vec![],
        decided: vec![],
    }
}

#[test]
fn a_summary_is_read_back_as_it_was_kept_and_the_next_one_replaces_all_of_it() {
    let channel = Channel::new();
    let ids = channel.say(1..=15, "hello");
    assert_eq!(channel.read(), None);
    let now = 15 + QUIET_MS;
    let due = channel.due(now);
    assert_eq!((due.last.as_ref(), due.channel.as_str()), (None, "general"));
    let given: Vec<i64> = due.posts.iter().map(|post| post.id).collect();
    assert_eq!(given, ids);

    let first = Parts {
        context: "Tea.".into(),
        waiting: vec![point("Which tea?", ids[2]), point("When?", ids[9])],
        recap: vec![point("The kettle broke.", ids[4])],
        decided: vec![point("Two cups.", ids[8]), point("No milk.", ids[1])],
    };
    let before = channel.cursor();
    channel
        .store
        .keep_summary(&due, first.clone(), now + 9)
        .expect("kept");
    let told = ChangeBody::SummaryChanged {
        conversation_id: channel.id,
    };
    assert_eq!(channel.changes(before), [told]);
    let kept = ChannelSummary {
        says: first.clone(),
        through: ids[14],
        as_of: now,
        posts_since: 0,
    };
    assert_eq!(channel.read(), Some(kept.clone()));
    assert_eq!(channel.look(now), Summing::Nothing);

    let new = channel.say(now + 1..=now + 2, "more");
    let since = ChannelSummary {
        posts_since: 2,
        ..kept
    };
    assert_eq!(channel.read(), Some(since));
    let later = now + 2 + QUIET_MS;
    let due = channel.due(later);
    let given: Vec<i64> = due.posts.iter().map(|post| post.id).collect();
    assert_eq!((due.last.clone(), given), (Some(first), new.clone()));
    let second = says("Coffee.", vec![point("Which beans?", new[0])]);
    channel
        .store
        .keep_summary(&due, second.clone(), later)
        .expect("kept");
    let kept = ChannelSummary {
        says: second,
        through: new[1],
        as_of: later,
        posts_since: 0,
    };
    assert_eq!(channel.read(), Some(kept));
}

#[test]
fn a_refused_summary_or_one_that_comes_too_late_changes_nothing() {
    let channel = Channel::new();
    // Older than all posts of the channel, so that only its conversation is wrong.
    let ticket = file(&channel.store, "elsewhere");
    let elsewhere = channel.store.ticket(&Human, &repo(), ticket).expect("one");
    let elsewhere = elsewhere.ticket.conversation_id;
    let page = channel.store.posts(&Human, elsewhere, None, None);
    let elsewhere = page.expect("posts").posts[0].id;
    channel.say(1..=15, "hello");
    let due = channel.due(15 + QUIET_MS);
    let keep = |parts| channel.store.keep_summary(&due, parts, 1);
    keep(says("Tea.", vec![])).expect("kept");
    let (kept, before) = (channel.read(), channel.cursor());

    // This one came after those that the run read.
    let later = channel.say(20..=20, "later")[0];
    for (case, post) in [("another conversation", elsewhere), ("too new", later)] {
        let refusal = refused(keep(says("Milk.", vec![point("Which?", post)])));
        assert_eq!(refusal, Invalid, "{case}");
    }
    keep(says("Milk.", vec![])).expect("another summary stands there by now");
    let summary = channel.read().expect("the first");
    assert_eq!(Some(summary.says), kept.map(|kept| kept.says));
    let told = channel.changes(before);
    let of_summary = |change: &ChangeBody| matches!(change, ChangeBody::SummaryChanged { .. });
    assert!(!told.iter().any(of_summary), "{told:?}");
}

#[test]
fn nothing_is_read_before_the_quiet_time_is_over() {
    let channel = Channel::new();
    channel.say(1..=14, "hello");
    assert_eq!(channel.look(i64::MAX), Summing::Nothing);
    channel.say(100..=100, "hello");
    let from = 100 + QUIET_MS;
    assert_eq!(channel.look(from - 1), Summing::From(from));
    assert_eq!(channel.due(from).posts.len(), 15);
}

#[test]
fn a_long_past_is_read_in_parts_and_each_says_until_when_it_reaches() {
    let channel = Channel::new();
    let ids = channel.say(1..=20, &"é".repeat(5800));
    let now = 20 + QUIET_MS;
    let due = channel.due(now);
    assert_eq!((due.posts.len(), due.newest), (10, ids[19]));
    channel
        .store
        .keep_summary(&due, says("Tea.", vec![]), now)
        .expect("kept");
    let first = channel.read().expect("one");
    assert_eq!((first.as_of, first.posts_since), (10, 10));
    let due = channel.due(now);
    assert_eq!(due.posts[0].id, ids[10]);
    channel
        .store
        .keep_summary(&due, says("Tea.", vec![]), now)
        .expect("kept");
    let second = channel.read().expect("one");
    assert_eq!((second.as_of, second.posts_since), (now, 0));
}

#[test]
fn an_archived_channel_keeps_its_summary_and_gets_the_next_one_when_it_is_back() {
    let channel = Channel::new();
    let wanted = OpenChannel {
        worksite: repo(),
        name: "release".into(),
    };
    let release = channel.store.open_channel(&Human, &wanted, 1);
    let release = Channel {
        id: release.expect("open").id,
        ..channel
    };
    release.say(1..=15, "hello");
    let now = 15 + QUIET_MS;
    let due = release.due(now);
    release
        .store
        .keep_summary(&due, says("Tea.", vec![]), now)
        .expect("kept");
    release.say(16..=16, "more");
    let archive = |archived| {
        let done = release
            .store
            .archive_channel(&Human, release.id, archived, 17);
        done.expect("archive");
    };
    archive(true);
    assert_eq!(release.look(now), Summing::Nothing);
    assert_eq!(release.read().expect("the last").says.context, "Tea.");
    archive(false);
    assert_eq!(release.due(now + 1).posts.len(), 1);
}

#[test]
fn only_the_person_reads_a_summary_and_only_a_channel_has_one() {
    let channel = Channel::new();
    let store = &channel.store;
    for agent in [foreman(1), operator(1)] {
        assert_eq!(
            refused(store.channel_summary(&agent, channel.id)),
            Forbidden
        );
    }
    let ticket = file(store, "a ticket");
    let ticket = store.ticket(&Human, &repo(), ticket).expect("a ticket");
    let all = store.conversations(&Human, Some(&repo()), false);
    let line = all
        .expect("list")
        .into_iter()
        .find_map(|c| matches!(c.about, ConversationKind::Direct { .. }).then_some(c.id));
    for id in [ticket.ticket.conversation_id, line.expect("a line"), 9999] {
        assert_eq!(refused(store.channel_summary(&Human, id)), NotFound);
    }
}
