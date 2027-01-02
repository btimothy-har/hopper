//! The summaries of channels, on a machine in memory.

use super::*;
use crate::summaries::{Resting, fold_all};
use hopper_protocol::OpenChannel;
use hopper_store::Summary;
use serde_json::{Value, json};

/// A worksite whose foreman's channel gets posts.
struct Channel {
    world: World,
    id: i64,
    resting: Resting,
}

impl Channel {
    fn new() -> Self {
        let world = World::new();
        write_elsewhere(&world);
        let general = world
            .store
            .channel(&Caller::Human, &world.worksite(), "general");
        Self {
            id: general.expect("a channel"),
            world,
            resting: Resting::new(),
        }
    }

    fn say(&self, text: &str) -> i64 {
        let post = WritePost {
            text: text.into(),
            key: None,
            mentions: vec![],
            attachments: vec![],
        };
        let post = self
            .world
            .store
            .write_post(&Caller::Human, self.id, &post, 1);
        post.expect("a post").id
    }

    /// Posts that are too long to stay, and after them as many as always stay.
    fn grow(&self, name: &str) -> i64 {
        self.say(&format!("{name}\n{}", "long ".repeat(1500)));
        let folded = self.say(&format!("{name} too\n{}", "long ".repeat(1500)));
        for n in 0..10 {
            self.say(&format!("{name} new {n}"));
        }
        folded
    }

    fn answer(&self, answer: Result<Value, EngineError>) {
        let play = move |_: &mut Memory| answer;
        self.world.memory().answers.push_back(Box::new(play));
    }

    fn fold(&mut self, at: i64) -> Vec<String> {
        fold_all(&Arc::downgrade(&self.world.crew), &mut self.resting, || at)
    }

    fn summary(&self) -> Option<Summary> {
        let general = self.world.store.summaries(&self.world.worksite());
        let mut all = general.expect("reads");
        assert!(all.len() < 2, "{all:?}");
        all.pop().map(|(_, summary)| summary)
    }

    fn asked(&self) -> Vec<Once> {
        self.world.memory().asked.clone()
    }
}

/// So that no post here has its id as its number.
pub(super) fn write_elsewhere(world: &World) {
    let key = WorksiteKey::parse("/work/elsewhere").expect("a worksite");
    let wanted = hopper_protocol::AddWorksite {
        key: key.clone(),
        label: None,
    };
    let added = world.store.add_worksite(&Caller::Human, &wanted, 1);
    added.expect("a worksite");
    let there = world.store.channel(&Caller::Human, &key, "general");
    let post = WritePost {
        text: "not for you".into(),
        key: None,
        mentions: vec![],
        attachments: vec![],
    };
    let written = world
        .store
        .write_post(&Caller::Human, there.expect("a channel"), &post, 1);
    written.expect("a post");
}

fn writes(text: &str) -> Result<Value, EngineError> {
    Ok(json!({"summary": text}))
}

#[test]
fn older_posts_are_folded_into_one_summary_again_and_again() {
    let mut channel = Channel::new();
    let set = r#"{"models": {"first": {"summary": {"model": "tiny"}}}}"#;
    channel.world.memory().settings = serde_json::from_str(set).expect("settings");
    channel.say("hello");
    assert_eq!(channel.fold(1), [""; 0]);
    assert_eq!((channel.asked().len(), channel.summary()), (0, None));

    let through = channel.grow("tea");
    channel.answer(writes(" They want tea. "));
    assert_eq!(channel.fold(1), [""; 0]);
    let summary = Summary {
        through,
        through_number: 3,
        text: "They want tea.".to_owned(),
    };
    assert_eq!(channel.summary(), Some(summary));
    let first = channel.asked().remove(0);
    assert_eq!(first.cwd, None, "it needs no files, and gets no tool");
    assert_eq!(first.models.own.model.as_deref(), Some("tiny"));
    let has = |once: &Once, part: &str| once.prompt.contains(part);
    let head = "[post 3, from the person, 1970-01-01]\n  tea too\n";
    assert!(has(&first, head) && has(&first, "There is none yet."));
    assert!(!has(&first, "tea new"), "the newest ones stay as they are");

    let through = channel.grow("milk");
    channel.answer(writes("They want tea and milk."));
    assert_eq!(channel.fold(2), [""; 0]);
    assert_eq!(channel.summary().expect("one").through, through);
    let all = channel.asked();
    assert_eq!(all.len(), 2);
    for part in ["They want tea.", "tea new 0", "milk too"] {
        assert!(has(&all[1], part), "{part}");
    }
    assert!(!has(&all[1], "[post 1,"), "that one is in the summary");
}

#[test]
fn a_fold_that_fails_changes_nothing_and_is_tried_again_later() {
    let mut channel = Channel::new();
    let through = channel.grow("tea");
    for (at, answer) in [
        (0, Err(EngineError::TimedOut)),
        (600_000, writes(" ")),
        (1_200_000, Ok(json!({"other": 1}))),
    ] {
        channel.answer(answer);
        assert_eq!(channel.fold(at).len(), 1);
        assert_eq!(channel.fold(at + 599_999), [""; 0], "it is left alone");
        assert_eq!(channel.summary(), None);
    }
    channel.answer(writes("Tea."));
    assert_eq!(channel.fold(1_800_000), [""; 0]);
    assert_eq!(channel.summary().expect("one").through, through);
    assert_eq!(channel.asked().len(), 4);
}

#[test]
fn an_engine_that_cannot_work_is_not_asked() {
    let mut channel = Channel::new();
    channel.grow("tea");
    channel.world.memory().unusable = HashMap::from([("first".into(), "it is gone".into())]);
    let said = channel.fold(0);
    assert!(
        said.len() == 1 && said[0].contains("it is gone"),
        "{said:?}"
    );
    assert!(channel.asked().is_empty());
}

#[test]
fn an_archived_channel_waits_and_one_that_fails_holds_up_no_other() {
    let mut channel = Channel::new();
    channel.grow("tea");
    let store = Arc::clone(&channel.world.store);
    let wanted = OpenChannel {
        worksite: channel.world.worksite(),
        name: "release".into(),
        description: String::new(),
    };
    let release = store.open_channel(&Caller::Human, &wanted, 1);
    channel.id = release.expect("a channel").id;
    channel.grow("ship");
    let id = channel.id;
    let archive = |archived| {
        let done = store.archive_channel(&Caller::Human, id, archived, 2);
        done.expect("archive");
    };
    archive(true);
    channel.answer(Err(EngineError::TimedOut));
    assert_eq!(channel.fold(0).len(), 1);
    assert_eq!(channel.asked().len(), 1);

    archive(false);
    channel.answer(writes("Ship it."));
    assert_eq!(channel.fold(1), [""; 0]);
    assert_eq!(channel.summary().expect("one").text, "Ship it.");
}
