//! Routines, and how a due one gets to a foreman.

mod common;

use common::*;
use hopper_domain::Caller::Human;
use hopper_domain::RefusalKind::{Conflict, Forbidden, Invalid, NotFound};
use hopper_domain::routines::{Days, TimeOfDay, Weekday, Zones};
use hopper_domain::{SessionId, TokenId};
use hopper_protocol::*;
use hopper_store::{DueRoutine, NewToken, SetRoutine, Store};

const HOUR: i64 = 60 * 60 * 1000;
const DAY: i64 = 24 * HOUR;
/// Monday, 4 January 2027, 00:00 UTC.
const MONDAY: i64 = 1_799_020_800_000;

/// This machine is in a zone that is always two hours ahead, and knows one that is five behind.
struct Two;

impl Zones for Two {
    fn own(&self) -> Option<String> {
        Some("Test/East".into())
    }

    fn find(&self, name: &str) -> Option<String> {
        let all = ["Test/East", "Test/West"];
        let found = all.iter().find(|one| one.eq_ignore_ascii_case(name));
        found.map(|name| (*name).to_owned())
    }

    fn offset(&self, name: &str, _: i64) -> Option<i64> {
        match name {
            "Test/East" => Some(2 * HOUR),
            "Test/West" => Some(-5 * HOUR),
            _ => None,
        }
    }
}

/// Every day at eight, in `general`.
fn morning() -> SetRoutine {
    SetRoutine {
        name: "Morning look".into(),
        words: "Look at the board.".into(),
        channel: "general".into(),
        days: Days::try_from(Weekday::ALL.to_vec()).expect("days"),
        time: TimeOfDay::parse("08:00").expect("a time"),
        zone: None,
        on: None,
    }
}

/// A store with a worksite, a foreman that runs, and no routine.
fn start() -> (Folder, Store) {
    let folder = Folder::new();
    let store = folder.open();
    let worksite = AddWorksite {
        key: repo(),
        label: None,
    };
    store.add_worksite(&Human, &worksite, 1).expect("worksite");
    let floor = hopper_domain::FloorId::mint(1);
    let opened = store.open_floor(&Human, &repo(), (&floor, &floor_agent(1)), 1);
    opened.expect("a floor");
    let token = NewToken {
        id: TokenId::mint(1),
        secret: "running",
    };
    store
        .start_session(&SessionId::mint(1), &floor_agent(1), "one", &token, 1)
        .expect("a session");
    (folder, store)
}

fn set(store: &Store, wanted: &SetRoutine, now: i64) -> Routine {
    let set = store.set_routine(&foreman(1), &repo(), wanted, &Two, now);
    set.expect("a routine")
}

fn all(store: &Store) -> Vec<Routine> {
    store.routines(&Human, &repo()).expect("reads").routines
}

fn due(store: &Store, now: i64) -> DueRoutine {
    let mut due = store.due_routines(now).expect("reads");
    assert_eq!(due.len(), 1);
    due.remove(0)
}

fn hand_over(store: &Store, due: &DueRoutine, now: i64) -> bool {
    let done = store.hand_over_routine(due, &floor_agent(1), &Two, now);
    done.expect("a store")
}

/// What Hopper wrote in the foreman's direct line.
fn told(store: &Store) -> Vec<Post> {
    let line = store.agent(&floor_agent(1)).expect("it").conversation_id;
    let posts = store.posts(&Human, line, None, None).expect("reads");
    posts.posts
}

#[test]
fn a_routine_is_set_up_changed_and_taken_away() {
    let (_folder, store) = start();
    let made = set(&store, &morning(), MONDAY);
    assert_eq!(made.zone, "Test/East", "this machine's");
    assert_eq!(made.next_at, Some(MONDAY + 6 * HOUR));
    assert_eq!((made.last_run_at, made.channel_archived), (None, false));

    // Under the same name, however it is written, it is the same one.
    let changed = SetRoutine {
        name: " morning LOOK ".into(),
        words: "Look at the pull requests.".into(),
        time: TimeOfDay::parse("09:30").expect("a time"),
        zone: Some("test/west".into()),
        ..morning()
    };
    let changed = set(&store, &changed, MONDAY);
    assert_eq!(
        (changed.id, changed.name.as_str()),
        (made.id, "morning LOOK")
    );
    assert_eq!(changed.words, "Look at the pull requests.");
    assert_eq!(changed.zone, "Test/West");
    assert_eq!(changed.next_at, Some(MONDAY + 14 * HOUR + HOUR / 2));
    // Without a zone it keeps the one it has.
    assert_eq!(set(&store, &morning(), MONDAY).zone, "Test/West");
    assert_eq!(all(&store).len(), 1);

    let other = SetRoutine {
        name: "Evening look".into(),
        ..morning()
    };
    set(&store, &other, MONDAY);
    let names: Vec<String> = all(&store).into_iter().map(|one| one.name).collect();
    assert_eq!(names, ["Evening look", "Morning look"]);

    let gone = store.remove_routine_named(&foreman(1), &repo(), "evening look", 2);
    gone.expect("gone");
    store.remove_routine(&Human, made.id, 2).expect("gone");
    assert_eq!(all(&store), []);
    assert_eq!(refused(store.remove_routine(&Human, made.id, 2)), NotFound);
    let again = store.remove_routine_named(&foreman(1), &repo(), "evening look", 2);
    assert_eq!(refused(again), NotFound);
}

#[test]
fn one_that_was_off_is_due_from_when_it_is_switched_on() {
    let (_folder, store) = start();
    let made = set(&store, &morning(), MONDAY);
    let switch = |on, now| {
        let switched = store.switch_routine(&Human, made.id, on, &Two, now);
        switched.expect("switched").next_at
    };
    assert_eq!(switch(false, MONDAY), None);
    assert_eq!(store.due_routines(MONDAY + 3 * DAY), Ok(vec![]));
    // Other words leave it off, and only a word about it switches it on.
    assert_eq!(set(&store, &morning(), MONDAY).next_at, None);
    let next = MONDAY + 3 * DAY + 6 * HOUR;
    assert_eq!(switch(true, MONDAY + 3 * DAY), Some(next));
    // Switching on what is on puts nothing off.
    assert_eq!(switch(true, next + 1), Some(next));
    let on = |on| SetRoutine {
        on: Some(on),
        ..morning()
    };
    assert_eq!(set(&store, &on(false), next + 1).next_at, None);
    let back = set(&store, &on(true), next + 1).next_at;
    assert_eq!(back, Some(next + DAY));
}

#[test]
fn what_cannot_be_is_refused() {
    let (_folder, store) = start();
    let open = |name: &str| OpenChannel {
        worksite: repo(),
        name: name.into(),
        description: String::new(),
    };
    let old = store.open_channel(&Human, &open("old"), 1).expect("one").id;
    store.archive_channel(&Human, old, true, 1).expect("away");
    let base = morning;
    for (what, wanted, kind) in [
        (
            "no channel",
            SetRoutine {
                channel: "none".into(),
                ..base()
            },
            NotFound,
        ),
        (
            "an archived one",
            SetRoutine {
                channel: "old".into(),
                ..base()
            },
            Conflict,
        ),
        (
            "no zone",
            SetRoutine {
                zone: Some("Nowhere".into()),
                ..base()
            },
            Invalid,
        ),
        (
            "no name",
            SetRoutine {
                name: " ".into(),
                ..base()
            },
            Invalid,
        ),
        (
            "two lines",
            SetRoutine {
                name: "a\nb".into(),
                ..base()
            },
            Invalid,
        ),
        (
            "no words",
            SetRoutine {
                words: "\n".into(),
                ..base()
            },
            Invalid,
        ),
    ] {
        let set = store.set_routine(&foreman(1), &repo(), &wanted, &Two, 1);
        assert_eq!(refused(set), kind, "{what}");
    }
    assert!(Days::try_from(vec![]).is_err());
    assert_eq!(all(&store), []);

    let made = set(&store, &morning(), 1).id;
    let who = &operator(1);
    let set = store.set_routine(who, &repo(), &morning(), &Two, 1);
    assert_eq!(refused(set), Forbidden);
    assert_eq!(refused(store.routines(who, &repo())), Forbidden);
    let switched = store.switch_routine(who, made, false, &Two, 1);
    assert_eq!(refused(switched), Forbidden);
    assert_eq!(refused(store.remove_routine(who, made, 1)), Forbidden);
}

#[test]
fn a_due_routine_is_handed_over_once() {
    let (folder, store) = start();
    let next = set(&store, &morning(), MONDAY).next_at.expect("on");
    assert_eq!(store.due_routines(next - 1), Ok(vec![]));
    // It was missed three times, and that is one run.
    let now = next + 3 * DAY + HOUR;
    let found = due(&store, now);
    assert!(hand_over(&store, &found, now));

    let told_once = told(&store);
    let [post] = &told_once[..] else {
        panic!("one message: {told_once:?}");
    };
    assert_eq!(post.author, Person::Program);
    let parts = ["that the person set up", "Look at the board.", "#general"];
    for part in parts {
        assert!(post.text.contains(part), "{}", post.text);
    }
    let waits = store.unread(&floor_agent(1)).expect("reads");
    assert_eq!(waits, [hopper_domain::deliveries::News::Routine]);
    let after = &all(&store)[0];
    assert_eq!(after.last_run_at, Some(now));
    assert_eq!(after.next_at, Some(next + 4 * DAY));

    // Whoever found the same time due, before or after a restart, does nothing more.
    assert!(!hand_over(&store, &found, now));
    drop(store);
    let store = folder.open();
    assert_eq!(store.due_routines(now), Ok(vec![]));
    assert!(!hand_over(&store, &found, now));
    assert_eq!(told(&store), told_once);
}

#[test]
fn a_run_that_cannot_be_noted_is_not_handed_over() {
    let (folder, store) = start();
    let next = set(&store, &morning(), MONDAY).next_at.expect("on");
    let found = due(&store, next);
    let raw = folder.raw();
    raw.execute_batch(
        "CREATE TRIGGER fail BEFORE UPDATE ON routines BEGIN SELECT RAISE(ABORT, 'planted'); END",
    )
    .expect("plant");
    let failed = store.hand_over_routine(&found, &floor_agent(1), &Two, next);
    assert!(failed.is_err());
    assert_eq!(told(&store), []);
    assert_eq!(due(&store, next), found, "still due");
    raw.execute_batch("DROP TRIGGER fail").expect("remove");
    assert!(hand_over(&store, &found, next));
    assert_eq!(told(&store).len(), 1);
}

#[test]
fn a_time_that_passes_tells_nobody_and_counts_as_no_run() {
    let (_folder, store) = start();
    let next = set(&store, &morning(), MONDAY).next_at.expect("on");
    let found = due(&store, next);
    store.pass_routine(&found, &Two, next).expect("passed");
    let after = &all(&store)[0];
    assert_eq!((after.last_run_at, after.next_at), (None, Some(next + DAY)));
    assert!(!hand_over(&store, &found, next), "that time is over");
    assert_eq!(told(&store), []);
}

#[test]
fn only_the_foreman_there_now_gets_it() {
    let (_folder, store) = start();
    let next = set(&store, &morning(), MONDAY).next_at.expect("on");
    let found = due(&store, next);
    let closed = store.close_agent(&Human, &floor_agent(1), None, next);
    closed.expect("closed");
    assert!(!hand_over(&store, &found, next));
    assert_eq!(due(&store, next), found);
}

#[test]
fn an_archived_channel_is_said_and_every_change_is_announced() {
    let (_folder, store) = start();
    let open = OpenChannel {
        worksite: repo(),
        name: "mornings".into(),
        description: String::new(),
    };
    let channel = store.open_channel(&Human, &open, 1).expect("one").id;
    let cursor = |store: &Store| store.changes_after(None).expect("reads").cursor;
    let announced = |after: i64| {
        let changes = store.changes_after(Some(after)).expect("reads").changes;
        let ours = changes
            .iter()
            .filter(|c| c.body == ChangeBody::RoutinesChanged);
        ours.count()
    };

    let before = cursor(&store);
    let wanted = SetRoutine {
        channel: "#Mornings".into(),
        ..morning()
    };
    let made = set(&store, &wanted, MONDAY);
    assert_eq!(announced(before), 1);

    let archived = store.archive_channel(&Human, channel, true, 2);
    archived.expect("archived");
    assert!(all(&store)[0].channel_archived);
    let next = made.next_at.expect("on");
    assert!(due(&store, next).is_archived);
    store
        .archive_channel(&Human, channel, false, 2)
        .expect("back");
    assert!(!due(&store, next).is_archived);

    let before = cursor(&store);
    hand_over(&store, &due(&store, next), next);
    let off = store.switch_routine(&Human, made.id, false, &Two, 3);
    off.expect("off");
    store.remove_routine(&Human, made.id, 3).expect("gone");
    assert_eq!(announced(before), 3);
}
