//! The summaries of channels for the person, on a machine in memory.

use super::*;
use crate::channel_summaries::{Failures, sum_all};
use hopper_domain::channel_summaries::{QUIET_MS, REST_MS};
use hopper_protocol::{ChannelSummary, OpenChannel};
use serde_json::{Value, json};

/// A worksite whose channel `general` gets posts.
struct Channel {
    world: World,
    id: i64,
    failed: Failures,
    /// How often it was said what a run used.
    used: usize,
}

impl Channel {
    fn new() -> Self {
        let world = World::new();
        super::summaries::write_elsewhere(&world);
        let id = world
            .store
            .channel(&Caller::Human, &world.worksite(), "general");
        Self {
            id: id.expect("a channel"),
            world,
            failed: Failures::new(),
            used: 0,
        }
    }

    fn say(&self, text: &str, at: i64) -> i64 {
        let post = WritePost {
            text: text.into(),
            key: None,
            mentions: vec![],
            attachments: vec![],
        };
        let store = &self.world.store;
        let post = store.write_post(&Caller::Human, self.id, &post, at);
        post.expect("a post").id
    }

    /// As many posts as a channel needs for a summary, all at the time 0. Answers with the last one's id.
    fn fill(&self) -> i64 {
        (0..15).fold(0, |_, n| self.say(&format!("post {n}"), 0))
    }

    fn answer(&self, answer: Result<Value, EngineError>) {
        let play = move |_: &mut Memory| answer;
        self.world.memory().answers.push_back(Box::new(play));
    }

    /// What goes wrong at the time `at`, and when to look again.
    fn look(&mut self, at: i64) -> (Vec<String>, Option<i64>) {
        let crew = Arc::downgrade(&self.world.crew);
        let round = sum_all(&crew, &mut self.failed, || at);
        self.used += round.used.len();
        (round.wrong, round.next)
    }

    fn summary(&self) -> Option<ChannelSummary> {
        let read = self.world.store.channel_summary(&Caller::Human, self.id);
        read.expect("reads").summary
    }

    fn asked(&self) -> Vec<Once> {
        self.world.memory().asked.clone()
    }
}

fn says(text: &str) -> Value {
    json!({"summary": text})
}

const NOTHING_WRONG: [String; 0] = [];

#[test]
fn a_channel_gets_its_summary_when_it_was_quiet_and_the_next_one_does_not_see_the_last() {
    let mut channel = Channel::new();
    let set = r#"{"models": {"first": {"summary": {"model": "tiny"}}}}"#;
    channel.world.memory().settings = serde_json::from_str(set).expect("settings");
    let last = channel.fill();
    let early = channel.look(QUIET_MS - 1);
    assert_eq!(early, (NOTHING_WRONG.into(), Some(QUIET_MS)));
    assert_eq!((channel.asked().len(), channel.summary()), (0, None));

    channel.answer(Ok(says("Which tea?")));
    assert_eq!(channel.look(QUIET_MS), (NOTHING_WRONG.into(), None));
    let first = channel.summary().expect("a summary");
    assert_eq!(first.text, "Which tea?");
    assert_eq!((first.through, first.as_of), (last, QUIET_MS));
    let once = channel.asked().remove(0);
    assert_eq!(once.cwd, None, "it needs no files, and gets no tool");
    assert_eq!(once.models.own.model.as_deref(), Some("tiny"));
    let part = "[post 15, from the person, 1970-01-01]\n  post 14\n";
    assert!(once.prompt.contains(part), "{}", once.prompt);

    let new = channel.say("Green.", QUIET_MS + 1);
    channel.answer(Ok(says("Green tea.")));
    assert_eq!(channel.look(2 * QUIET_MS + 1), (NOTHING_WRONG.into(), None));
    assert_eq!(channel.summary().expect("the next").through, new);
    let once = channel.asked().remove(1);
    for part in ["\n  post 14\n", "\n  Green.\n"] {
        assert!(once.prompt.contains(part), "{part}");
    }
    assert!(!once.prompt.contains("Which tea?"), "{}", once.prompt);
}

#[test]
fn a_short_channel_and_an_archived_one_get_none() {
    let mut channel = Channel::new();
    for n in 0..14 {
        channel.say(&format!("post {n}"), 0);
    }
    let store = Arc::clone(&channel.world.store);
    let wanted = OpenChannel {
        worksite: channel.world.worksite(),
        name: "release".into(),
        description: String::new(),
    };
    let release = store.open_channel(&Caller::Human, &wanted, 0);
    channel.id = release.expect("a channel").id;
    channel.fill();
    let archived = store.archive_channel(&Caller::Human, channel.id, true, 0);
    archived.expect("archive");
    assert_eq!(channel.look(i64::MAX), (NOTHING_WRONG.into(), None));
    assert_eq!(channel.asked().len(), 0);
}

#[test]
fn a_run_that_brings_nothing_good_leaves_the_last_summary_and_its_time() {
    let mut channel = Channel::new();
    channel.fill();
    channel.answer(Ok(says("Which tea?")));
    channel.look(QUIET_MS);
    let kept = channel.summary().expect("a summary");
    let bad = [
        ("it took too long", Err(EngineError::TimedOut)),
        ("another form", Ok(json!({"text": "Tea."}))),
        ("too long", Ok(says(&"a".repeat(601)))),
        ("a list", Ok(says("Now:\n- tea"))),
    ];
    for (n, (case, answer)) in (1..).zip(bad) {
        let at = n * 10 * QUIET_MS;
        channel.say("more", at);
        channel.answer(answer);
        let (wrong, next) = channel.look(at + QUIET_MS);
        assert_eq!(wrong.len(), 1, "{case}: {wrong:?}");
        assert_eq!(next, Some(at + QUIET_MS + REST_MS), "{case}");
        let now = channel.summary().expect("the last one");
        assert_eq!((&now.text, now.as_of), (&kept.text, kept.as_of));
    }
}

#[test]
fn a_run_that_fails_is_made_once_more_and_then_not_until_somebody_posts() {
    let mut channel = Channel::new();
    channel.fill();
    let again = QUIET_MS + REST_MS;
    channel.answer(Err(EngineError::TimedOut));
    assert_eq!(channel.look(QUIET_MS).1, Some(again));
    assert_eq!(channel.look(again - 1).1, Some(again));
    assert_eq!(channel.asked().len(), 1, "it is left alone");
    channel.answer(Err(EngineError::TimedOut));
    assert_eq!(channel.look(again).1, None);
    assert_eq!(channel.look(i64::MAX).1, None);
    assert_eq!(channel.asked().len(), 2, "no third time");
    assert_eq!(channel.used, 2, "a run that failed was paid for too");

    let new = channel.say("more", again);
    channel.answer(Ok(says("Which tea?")));
    let done = channel.look(again + QUIET_MS);
    assert_eq!(done, (NOTHING_WRONG.into(), None));
    assert_eq!(channel.summary().expect("one").through, new);
}

#[test]
fn an_engine_that_cannot_work_is_not_asked() {
    let mut channel = Channel::new();
    channel.fill();
    channel.world.memory().unusable = HashMap::from([("first".into(), "it is gone".into())]);
    let (wrong, next) = channel.look(QUIET_MS);
    assert!(
        wrong.len() == 1 && wrong[0].contains("it is gone"),
        "{wrong:?}"
    );
    assert_eq!(next, Some(QUIET_MS + REST_MS));
    assert!(channel.asked().is_empty());
}

#[test]
fn a_channel_whose_run_fails_holds_up_no_other() {
    let mut channel = Channel::new();
    channel.fill();
    let wanted = OpenChannel {
        worksite: channel.world.worksite(),
        name: "release".into(),
        description: String::new(),
    };
    let release = channel.world.store.open_channel(&Caller::Human, &wanted, 0);
    channel.id = release.expect("a channel").id;
    channel.fill();
    channel.answer(Err(EngineError::TimedOut));
    channel.answer(Ok(says("Ship it.")));
    assert_eq!(channel.look(QUIET_MS).0.len(), 1);
    assert_eq!(channel.summary().expect("one").text, "Ship it.");
}
