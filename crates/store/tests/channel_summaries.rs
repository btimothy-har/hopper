//! The summaries of channels for the person.

mod common;

use common::*;
use hopper_domain::Caller::Human;
use hopper_domain::RefusalKind::{Forbidden, Invalid, NotFound};
use hopper_domain::channel_summaries::QUIET_MS;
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

fn ids(due: &DueSummary) -> Vec<i64> {
    due.posts.iter().map(|post| post.id).collect()
}

#[test]
fn a_summary_is_read_back_as_it_was_kept_and_the_next_one_takes_its_place() {
    let channel = Channel::new();
    let mut said = channel.say(1..=15, "hello");
    assert_eq!(channel.read(), None);
    let now = 15 + QUIET_MS;
    let due = channel.due(now);
    assert_eq!((due.channel.as_str(), ids(&due)), ("general", said.clone()));

    let before = channel.cursor();
    let first = "Tea.\n\nWhich one?";
    channel
        .store
        .keep_summary(&due, first, now + 9)
        .expect("kept");
    let told = ChangeBody::SummaryChanged {
        conversation_id: channel.id,
    };
    assert_eq!(channel.changes(before), [told]);
    let kept = ChannelSummary {
        text: first.into(),
        through: said[14],
        as_of: now,
        posts_since: 0,
    };
    assert_eq!(channel.read(), Some(kept.clone()));
    assert_eq!(channel.look(now), Summing::Nothing);

    said.extend(channel.say(now + 1..=now + 2, "more"));
    let since = ChannelSummary {
        posts_since: 2,
        ..kept
    };
    assert_eq!(channel.read(), Some(since));
    let later = now + 2 + QUIET_MS;
    let due = channel.due(later);
    assert_eq!(ids(&due), said, "those of the last one are read again");
    channel
        .store
        .keep_summary(&due, "Coffee.", later)
        .expect("kept");
    let kept = ChannelSummary {
        text: "Coffee.".into(),
        through: said[16],
        as_of: later,
        posts_since: 0,
    };
    assert_eq!(channel.read(), Some(kept));
}

#[test]
fn a_refused_summary_or_one_that_comes_too_late_changes_nothing() {
    let channel = Channel::new();
    channel.say(1..=15, "hello");
    let early = channel.due(15 + QUIET_MS);
    channel.say(16..=16, "more");
    let due = channel.due(16 + QUIET_MS);
    let keep = |due, says| channel.store.keep_summary(due, says, 1);
    keep(&due, "Tea.").expect("kept");
    let (kept, before) = (channel.read(), channel.cursor());

    channel.say(20..=20, "later");
    let next = channel.due(20 + QUIET_MS);
    assert_eq!(refused(keep(&next, "- Milk.")), Invalid);
    keep(&early, "Milk.").expect("a newer summary stands there by now");
    let text = |summary: Option<ChannelSummary>| summary.expect("one").text;
    assert_eq!(text(channel.read()), text(kept));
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
fn a_long_channel_gets_one_run_with_the_newest_posts_only() {
    let channel = Channel::new();
    let said = channel.say(1..=200, &"é".repeat(5800));
    let now = 200 + QUIET_MS;
    let due = channel.due(now);
    assert_eq!(ids(&due), said[195..], "30,000 characters");
    channel.store.keep_summary(&due, "Tea.", now).expect("kept");
    let summary = channel.read().expect("one");
    assert_eq!((summary.as_of, summary.posts_since), (now, 0));
    assert_eq!(channel.look(i64::MAX), Summing::Nothing);
    channel.say(now..=now, "more");
    assert_eq!(channel.look(now), Summing::From(now + QUIET_MS));
}

#[test]
fn an_archived_channel_keeps_its_summary_and_gets_the_next_one_when_it_is_back() {
    let channel = Channel::new();
    let wanted = OpenChannel {
        worksite: repo(),
        name: "release".into(),
        description: String::new(),
    };
    let release = channel.store.open_channel(&Human, &wanted, 1);
    let release = Channel {
        id: release.expect("open").id,
        ..channel
    };
    release.say(1..=15, "hello");
    let now = 15 + QUIET_MS;
    let due = release.due(now);
    release.store.keep_summary(&due, "Tea.", now).expect("kept");
    release.say(16..=16, "more");
    let archive = |archived| {
        let done = release
            .store
            .archive_channel(&Human, release.id, archived, 17);
        done.expect("archive");
    };
    archive(true);
    assert_eq!(release.look(now), Summing::Nothing);
    assert_eq!(release.read().expect("the last").text, "Tea.");
    archive(false);
    assert_eq!(release.due(now + 1).posts.len(), 16);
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
