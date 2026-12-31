//! Routines that are due, on a machine that is only in memory and at times that the test gives.

use super::*;
use hopper_domain::routines::{Days, TimeOfDay, Weekday, Zones};
use hopper_protocol::{OpenChannel, Routine};
use hopper_store::SetRoutine;

/// Monday, 4 January 2027, 00:00 UTC.
const MONDAY: i64 = 1_799_020_800_000;
const DAY: i64 = 24 * 60 * 60 * 1000;

/// A worksite whose foreman has started, and the time at which its one routine is due.
struct Floor {
    world: World,
    foreman: AgentId,
    due: i64,
}

/// A zone that a machine knew once, two hours ahead.
struct Atlantis;

impl Zones for Atlantis {
    fn own(&self) -> Option<String> {
        None
    }

    fn find(&self, name: &str) -> Option<String> {
        Some(name.to_owned())
    }

    fn offset(&self, _: &str, _: i64) -> Option<i64> {
        Some(2 * 60 * 60 * 1000)
    }
}

fn set(world: &World, channel: &str) -> Routine {
    set_in(
        world,
        channel,
        "morning look",
        "Europe/Berlin",
        world.crew.machine.zones(),
    )
}

fn set_in(world: &World, channel: &str, name: &str, zone: &str, zones: &dyn Zones) -> Routine {
    let wanted = SetRoutine {
        name: name.into(),
        words: "Look at the board.".into(),
        channel: channel.into(),
        days: Days::try_from(Weekday::ALL.to_vec()).expect("days"),
        time: TimeOfDay::parse("08:00").expect("a time"),
        zone: Some(zone.into()),
        on: None,
    };
    let set = world
        .store
        .set_routine(&Caller::Human, &world.worksite(), &wanted, zones, MONDAY);
    set.expect("a routine")
}

impl Floor {
    fn new() -> Self {
        let world = World::new();
        world.hears_all();
        let foreman = world.floor();
        world.opened(&foreman, "talk");
        let due = set(&world, "general").next_at.expect("on");
        assert_eq!(due, MONDAY + 7 * 60 * 60 * 1000);
        let floor = Self {
            world,
            foreman,
            due,
        };
        floor.is(State::Idle);
        floor
    }

    /// The foreman's session is in this state, and the server has heard of it.
    fn is(&self, state: State) {
        self.world
            .becomes(&self.world.session(&self.foreman), state);
        self.world.hears_all();
    }

    fn look(&self, at: i64) {
        self.world.crew.run_routines(at).expect("a store");
    }

    /// How often the foreman was told of the routine.
    fn told(&self) -> usize {
        let waits = self.world.store.unread(&self.foreman).expect("reads");
        waits.iter().filter(|news| **news == Told::Routine).count()
    }

    fn routine(&self) -> Routine {
        let all = self
            .world
            .store
            .routines(&Caller::Human, &self.world.worksite());
        all.expect("reads").routines.remove(0)
    }
}

#[test]
fn a_due_routine_is_handed_over_once_also_by_the_next_server() {
    let mut floor = Floor::new();
    floor.look(floor.due - 1);
    assert_eq!(floor.told(), 0);
    let now = floor.due + 5;
    floor.look(now);
    floor.look(now);
    assert_eq!(floor.told(), 1);
    let routine = floor.routine();
    assert_eq!(routine.last_run_at, Some(now));
    assert_eq!(routine.next_at, Some(floor.due + DAY));

    floor.world.restart_server();
    floor.world.hears_all();
    floor.look(now + 1);
    assert_eq!(floor.told(), 1);
    floor.look(floor.due + DAY);
    assert_eq!(floor.told(), 2);
}

#[test]
fn a_routine_waits_for_the_end_of_a_turn_and_outlasts_the_server_meanwhile() {
    let mut floor = Floor::new();
    let on = Wait::Question;
    let line = "Pick a model".to_owned();
    for busy in [State::Working, State::Blocked { on, line }, State::Unknown] {
        floor.is(busy);
        floor.look(floor.due);
        assert_eq!(floor.told(), 0);
        assert_eq!(floor.routine().next_at, Some(floor.due));
    }
    // Nobody can tell how it is.
    floor.is(State::Idle);
    floor.world.crew.hear(News::Lost).expect("a store");
    floor.look(floor.due);
    assert_eq!(floor.told(), 0);

    floor.world.restart_server();
    floor.world.hears_all();
    // It was busy for two days, and hears of it once.
    let late = floor.due + 2 * DAY + 1;
    floor.look(late);
    floor.look(late);
    assert_eq!(floor.told(), 1);
    assert_eq!(floor.routine().next_at, Some(floor.due + 3 * DAY));
}

#[test]
fn a_routine_that_fails_holds_up_no_other() {
    let floor = Floor::new();
    // Due an hour before the other one, in a zone that this machine does not know.
    let first = set_in(&floor.world, "general", "first look", "Atlantis", &Atlantis);
    assert!(first.next_at < Some(floor.due));
    let failed = floor.world.crew.run_routines(floor.due);
    failed.expect_err("the first one's zone");
    assert_eq!(floor.told(), 1);
    let due = floor.world.store.due_routines(floor.due).expect("reads");
    assert_eq!(due.len(), 1, "the one that failed stays due");
}

#[test]
fn a_foreman_whose_turn_failed_gets_the_next_one() {
    let floor = Floor::new();
    let line = "Overloaded".to_owned();
    floor.is(State::Error { line });
    floor.look(floor.due);
    assert_eq!(floor.told(), 1);
}

#[test]
fn a_foreman_that_ended_is_started_and_told() {
    let floor = Floor::new();
    let old = floor.world.session(&floor.foreman);
    floor.world.memory().sessions.remove(&old);
    let ended = floor
        .world
        .store
        .agent_ended(&floor.foreman, "It fell over", now());
    ended.expect("ended");
    floor.look(floor.due);
    until("the message", || (floor.told() == 1).then_some(()));
    assert_ne!(floor.world.session(&floor.foreman), old);
    floor.world.hears_all();
    floor.is(State::Idle);
    floor.look(floor.due);
    assert_eq!(floor.told(), 1);
}

#[test]
fn a_start_that_fails_is_tried_once_for_each_time() {
    let floor = Floor::new();
    let ends = || {
        let ended = floor
            .world
            .store
            .agent_ended(&floor.foreman, "It fell over", now());
        ended.expect("ended");
    };
    ends();
    let why = "no such program".to_owned();
    floor
        .world
        .memory()
        .unusable
        .insert("first".to_owned(), why);
    floor.look(floor.due);
    until("the message", || (floor.told() == 1).then_some(()));
    let last = until("the failed start", || {
        let record = floor.world.store.agent(&floor.foreman).expect("it");
        match record.run {
            Run::Ended { why, .. } if why != "It fell over" => Some(why),
            _ => None,
        }
    });
    assert!(last.contains("no such program"), "{last}");
    // It is ended still, and nothing is due before the next day.
    let due = floor.world.store.due_routines(floor.due + DAY - 1);
    assert_eq!(due, Ok(vec![]));
}

#[test]
fn a_foreman_that_the_person_stopped_stays_stopped_and_the_next_time_counts() {
    let floor = Floor::new();
    let stopped = floor.world.crew.stop(&Caller::Human, &floor.foreman);
    stopped.expect("stopped");
    floor.look(floor.due);
    let record = floor.world.store.agent(&floor.foreman).expect("it");
    assert!(matches!(record.run, Run::Stopped { .. }), "{record:?}");
    assert_eq!(floor.told(), 0);
    let routine = floor.routine();
    assert_eq!(routine.last_run_at, None);
    assert_eq!(routine.next_at, Some(floor.due + DAY));

    let again = floor.world.crew.restart(&Caller::Human, &floor.foreman);
    again.expect("restarted");
    floor.is(State::Idle);
    floor.look(floor.due + 1);
    assert_eq!(floor.told(), 0, "what it missed is not made up for");
    floor.look(floor.due + DAY);
    assert_eq!(floor.told(), 1);
}

#[test]
fn nobody_is_opened_for_a_worksite_whose_foreman_was_closed() {
    let floor = Floor::new();
    let closed = floor.world.crew.close(&Caller::Human, &floor.foreman);
    closed.expect("closed");
    floor.look(floor.due);
    assert_eq!(floor.world.crew.agents(None, false).expect("reads"), []);
    assert_eq!(floor.routine().next_at, Some(floor.due + DAY));
}

#[test]
fn the_routines_of_an_archived_channel_rest() {
    let floor = Floor::new();
    let open = OpenChannel {
        worksite: floor.world.worksite(),
        name: "mornings".into(),
    };
    let store = &floor.world.store;
    let channel = store.open_channel(&Caller::Human, &open, 1);
    let channel = channel.expect("a channel").id;
    set(&floor.world, "mornings");
    let archive = |archived| {
        let done = store.archive_channel(&Caller::Human, channel, archived, 2);
        done.expect("a channel");
    };
    archive(true);
    floor.look(floor.due);
    assert_eq!(floor.told(), 0);
    assert_eq!(floor.routine().next_at, Some(floor.due + DAY));
    archive(false);
    floor.look(floor.due + DAY);
    assert_eq!(floor.told(), 1);
}
