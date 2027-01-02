//! A Foreman whose program ended although nobody asked for that, on a machine in memory.

use super::*;
use hopper_domain::fleet::Trouble;
use hopper_protocol::TryAgain;
use hopper_protocol::WorksiteAction::{MakeActive, MakeInactive};
use std::thread;

/// A Foreman that runs in its conversation. Nothing follows the sessions, so no clock tries anything in between.
fn with_a_foreman() -> (World, AgentId, SessionId) {
    let world = World::new();
    world.hears_all();
    let foreman = world.floor();
    let session = world.opened(&foreman, "talk");
    (world, foreman, session)
}

/// Its program ends like this, and the server hears of it.
fn falls(world: &World, session: &SessionId, end: End) {
    match end {
        End::Lost => drop(world.memory().sessions.remove(session)),
        end => world.becomes(session, State::Gone(end)),
    }
    world.hears_all();
}

/// Its next session, once that is there.
fn next(world: &World, agent: &AgentId, before: &SessionId) -> SessionId {
    until("a new session", || {
        let now = session_of(&world.store.agent(agent).expect("one")).cloned();
        now.filter(|now| now != before)
    });
    world.session(agent)
}

fn waits(world: &World, agent: &AgentId) -> TryAgain {
    until("a try that is due later", || match world.state(agent) {
        AgentState::Ended { again, .. } => again,
        _ => None,
    })
}

/// One that fell over twice, so its next try is due in a while.
fn that_waits() -> (World, AgentId, TryAgain) {
    let (world, foreman, first) = with_a_foreman();
    falls(&world, &first, End::Killed);
    let second = next(&world, &foreman, &first);
    falls(&world, &second, End::Killed);
    let again = waits(&world, &foreman);
    (world, foreman, again)
}

fn told_of_its_end(world: &World, agent: &AgentId) -> Vec<String> {
    let mut all = told(world, agent);
    all.retain(|text| text.contains("Hopper started you again"));
    all
}

/// Nothing starts it, however much time passes.
fn stays_down(world: &World, agent: &AgentId) {
    let started = world.memory().started.len();
    world
        .crew
        .bring_back(now() + 1_000_000_000)
        .expect("a look");
    world.hears_all();
    thread::sleep(Duration::from_millis(100));
    assert_eq!(world.memory().started.len(), started);
    let record = world.store.agent(agent).expect("one");
    assert!(session_of(&record).is_none() && record.run != Run::Preparing);
    assert_eq!(record.comeback.and_then(|it| it.due_at), None);
}

#[test]
fn a_foreman_goes_on_in_its_conversation_and_is_told_once() {
    for (end, how) in [
        (End::Killed, "Your program was killed"),
        (End::Exited(143), "Your program ended"),
        (End::Lost, "Your terminal was lost"),
    ] {
        let (world, foreman, session) = with_a_foreman();
        falls(&world, &session, end);
        let back = next(&world, &foreman, &session);
        assert_eq!(world.memory().started[1].0[1], "talk", "its conversation");
        assert_eq!(told_of_its_end(&world, &foreman), Vec::<String>::new());
        for _ in 0..2 {
            let opened = world.store.open_session(&back, "talk", now());
            assert_eq!(opened, Ok(true));
        }
        let said = told_of_its_end(&world, &foreman);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with(how), "{said:?}");
        assert_eq!(world.store.unread(&foreman), Ok(vec![Told::Comeback]));

        // It falls over before it read that.
        falls(&world, &back, end);
        let due = waits(&world, &foreman).at;
        world.crew.bring_back(due).expect("a look");
        next(&world, &foreman, &back);
        world.opened(&foreman, "talk");
        assert_eq!(told_of_its_end(&world, &foreman).len(), 1);
    }
}

#[test]
fn one_that_falls_over_each_time_is_tried_with_longer_pauses_and_once_at_a_time() {
    let (world, foreman, mut session) = with_a_foreman();
    falls(&world, &session, End::Exited(1));
    session = next(&world, &foreman, &session);
    for (tries, seconds) in (1..).zip([5, 15, 60, 120, 300, 300, 300]) {
        let before = now();
        falls(&world, &session, End::Exited(1));
        let again = waits(&world, &foreman);
        assert_eq!(again.tries, tries);
        let pause = seconds * 1000;
        assert!((before + pause..=now() + pause).contains(&again.at));

        let started = world.memory().started.len();
        world.crew.bring_back(again.at - 1).expect("a look");
        assert!(matches!(world.state(&foreman), AgentState::Ended { .. }));
        // Several looks at once, while the start is under way.
        let hold = world.hold_start();
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| world.crew.bring_back(again.at).expect("a look"));
            }
        });
        drop(hold);
        session = next(&world, &foreman, &session);
        world.crew.bring_back(again.at).expect("a look");
        drop(world.crew.locks_of(&foreman).hold());
        assert_eq!(world.memory().started.len(), started + 1);
    }
    // The person's Restart is a new beginning.
    world
        .crew
        .restart(&Caller::Human, &foreman)
        .expect("restart");
    let session = world.session(&foreman);
    falls(&world, &session, End::Exited(1));
    next(&world, &foreman, &session);
}

#[test]
fn a_start_that_fails_is_tried_again_only_while_it_is_to_come_back() {
    let (world, foreman, session) = with_a_foreman();
    world.memory().unusable = HashMap::from([("first".into(), "signed out".into())]);
    falls(&world, &session, End::Killed);
    let again = until("the failed start", || match world.state(&foreman) {
        AgentState::Ended { why, again } if why == "signed out" => again,
        _ => None,
    });
    assert_eq!(again.tries, 1);
    drop(world.crew.locks_of(&foreman).hold());
    world.memory().unusable.clear();
    world.crew.bring_back(again.at).expect("a look");
    next(&world, &foreman, &session);
    world.opened(&foreman, "talk");
    let said = told_of_its_end(&world, &foreman);
    assert!(
        said.len() == 1 && said[0].starts_with("Your program was killed"),
        "{said:?}"
    );

    // The first start of another one: whoever asked for it sees that.
    let other = World::new();
    other.memory().unusable = HashMap::from([("first".into(), "signed out".into())]);
    let foreman = other.floor();
    assert_eq!(other.ended(&foreman), "signed out");
    stays_down(&other, &foreman);
}

#[test]
fn one_that_somebody_quit_or_stopped_or_closed_stays_down() {
    for code in [0, 130] {
        let (world, foreman, session) = with_a_foreman();
        falls(&world, &session, End::Exited(code));
        world.ended(&foreman);
        stays_down(&world, &foreman);
    }

    let (world, foreman, _) = that_waits();
    world.memory().no_wake = Some("no core".into());
    let stopped = world.crew.stop(&Caller::Human, &foreman).expect("stopped");
    assert_eq!(stopped.state, AgentState::Stopped);
    stays_down(&world, &foreman);
    world.memory().no_wake = None;
    world
        .crew
        .restart(&Caller::Human, &foreman)
        .expect("restart");
    world.opened(&foreman, "talk");
    assert_eq!(told_of_its_end(&world, &foreman), Vec::<String>::new());

    let (world, foreman, _) = that_waits();
    let act = |action| {
        let done = world
            .crew
            .act_on_worksite(&Caller::Human, &world.worksite(), action);
        done.unwrap_or_else(|_| panic!("{action:?}"));
    };
    act(MakeInactive);
    stays_down(&world, &foreman);
    act(MakeActive);
    stays_down(&world, &foreman);
    assert_eq!(world.state(&foreman), AgentState::Stopped);

    let (world, foreman, _) = that_waits();
    world.crew.close(&Caller::Human, &foreman).expect("closed");
    stays_down(&world, &foreman);
    assert!(matches!(world.state(&foreman), AgentState::Closed { .. }));
}

#[test]
fn an_operator_stays_ended_and_its_foreman_that_fell_with_it_hears_of_it() {
    let (world, foreman, session) = with_a_foreman();
    let job = world.job("kestrel");
    let of_job = world.opened(&job, "its talk");
    world.becomes(&of_job, State::Gone(End::Killed));
    falls(&world, &session, End::Killed);
    next(&world, &foreman, &session);
    world.opened(&foreman, "talk");
    world.ended(&job);
    stays_down_beside(&world, &job);
    let mut news = world.store.unread(&foreman).expect("news");
    news.sort_unstable();
    assert_eq!(news, [Told::Comeback, Told::Job(Trouble::Ended)]);
    world
        .crew
        .reopen(&Caller::Human, &job)
        .expect("started again");
    assert_ne!(world.session(&job), of_job);
}

fn stays_down_beside(world: &World, job: &AgentId) {
    world
        .crew
        .bring_back(now() + 1_000_000_000)
        .expect("a look");
    assert!(matches!(
        world.state(job),
        AgentState::Ended { again: None, .. }
    ));
}

#[test]
fn a_server_that_starts_goes_on_with_the_tries() {
    let (mut world, foreman, again) = that_waits();
    world.restart_server();
    world.hears_all();
    assert_eq!(waits(&world, &foreman), again);
    let started = world.memory().started.len();
    world.crew.bring_back(again.at - 1).expect("a look");
    assert_eq!(waits(&world, &foreman), again);

    // This one dies while it starts it.
    std::mem::forget(world.hold_start());
    world.crew.bring_back(again.at).expect("a look");
    until("the hold", || {
        world.memory().hold_start.is_none().then_some(())
    });
    world.restart_server();
    world.hears_all();
    let next_one = waits(&world, &foreman);
    assert_eq!(next_one.tries, again.tries + 1);
    world.crew.bring_back(next_one.at).expect("a look");
    world.session(&foreman);
    assert_eq!(world.memory().started.len(), started + 1);
}

/// Without a hand on the clock: whoever follows the sessions does it.
#[test]
fn a_server_that_follows_starts_it_when_the_time_comes() {
    let (world, foreman, first) = with_a_foreman();
    world.follow();
    world.becomes(&first, State::Gone(End::Killed));
    let second = next(&world, &foreman, &first);
    world.becomes(&second, State::Gone(End::Killed));
    next(&world, &foreman, &second);
}

#[test]
fn what_a_lost_terminal_leaves_running_is_ended_before_the_next_start() {
    let (world, foreman, session) = with_a_foreman();
    for _ in 0..2 {
        world.crew.note_foremen().expect("a look");
    }
    assert_eq!(world.memory().looks, 1);
    let hold = world.hold_end();
    falls(&world, &session, End::Lost);
    until("the end", || {
        (!world.memory().recalled.is_empty()).then_some(())
    });
    assert_eq!(world.memory().started.len(), 1, "not before that");
    drop(hold);
    next(&world, &foreman, &session);
    assert_eq!(world.memory().recalled, [format!("look 1 at {session}")]);
}
