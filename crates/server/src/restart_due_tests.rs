//! Which agents a Restart would change, on a machine that is only in memory.

use super::super::restart_due::mark;
use super::*;
use hopper_engine::{File, Role};
use hopper_host::terminals::Carries;

const fn file(path: &'static str, contents: &'static [u8]) -> File {
    File { path, contents }
}

const BEFORE: [File; 2] = [file("adapter", b"old"), file("foreman", b"old")];

/// Whether the list of agents and the agent's own page say that a restart would change it.
fn outdated(world: &World, agent: &AgentId) -> bool {
    let page = world.crew.terminal(agent).expect("a page").agent.outdated;
    let listed = world.crew.agents(None, true).expect("agents");
    let its = world.crew.agent(agent).expect("an agent").person;
    let found = listed.iter().find(|one| one.person == its).expect("listed");
    assert_eq!(found.outdated, page);
    page
}

/// A running Foreman and a running Operator, started by a program that hands out [`BEFORE`].
fn two_running() -> (World, AgentId, AgentId) {
    let world = World::new();
    world.memory().engine_files = BEFORE.to_vec();
    world.follow();
    world.all();
    let floor = world.floor();
    world.session(&floor);
    let job = world.job("kestrel");
    world.session(&job);
    (world, floor, job)
}

/// The program is another one from now on, and its server starts again over what runs. It has heard of all of it by
/// the time this returns.
fn upgrade(world: &mut World, change: impl FnOnce(&mut Memory)) {
    {
        let mut memory = world.memory();
        change(&mut memory);
        // What the old server did not get to hear is older than what the new one hears first.
        memory.news.clear();
    }
    world.restart_server();
    world.hears_all();
    world.follow();
}

#[test]
fn an_upgrade_that_changes_what_agents_carry_names_them_until_they_restart() {
    let (mut world, floor, job) = two_running();
    upgrade(&mut world, |_| {});
    assert!(!outdated(&world, &floor) && !outdated(&world, &job));

    upgrade(&mut world, |memory| {
        memory.engine_files[0] = file("adapter", b"new")
    });
    assert!(outdated(&world, &floor) && outdated(&world, &job));

    let old = world.session(&job);
    world.crew.restart(&Caller::Human, &job).expect("restart");
    until("a new session", || {
        (world.session(&job) != old).then_some(())
    });
    // Or nothing is known of the new one, which names it no more than a mark that is the same.
    world.hears_all();
    assert!(!outdated(&world, &job));
    assert!(outdated(&world, &floor));

    world.crew.stop(&Caller::Human, &floor).expect("stop");
    until("it stopped", || {
        (world.state(&floor) == AgentState::Stopped).then_some(())
    });
    assert!(!outdated(&world, &floor));
}

/// On Linux a program that has only just started has an empty command line for a moment. Nothing is known of it then,
/// so it is named once the line is there, and not kept as "nothing noted".
#[test]
fn a_command_line_that_is_still_empty_is_read_again_later() {
    let (mut world, floor, job) = two_running();
    let carried = world.memory().carries.clone();
    world.memory().carries.clear();
    upgrade(&mut world, |memory| {
        memory.engine_files[0] = file("adapter", b"new")
    });
    assert!(!outdated(&world, &floor) && !outdated(&world, &job));

    world.memory().carries = carried;
    assert!(outdated(&world, &floor) && outdated(&world, &job));
}

/// Just after a start the line can still be that of the one that started the program, with neither a mark nor an
/// engine's folder on it. That tells nothing of the session, so it is read again too.
#[test]
fn a_command_line_that_is_still_the_starters_is_read_again_later() {
    let (mut world, floor, job) = two_running();
    let carried = world.memory().carries.clone();
    let starters = |one: &mut Carries| *one = Carries::default();
    world.memory().carries.values_mut().for_each(starters);
    upgrade(&mut world, |memory| {
        memory.engine_files[0] = file("adapter", b"new")
    });
    assert!(!outdated(&world, &floor) && !outdated(&world, &job));

    world.memory().carries = carried;
    assert!(outdated(&world, &floor) && outdated(&world, &job));
}

#[test]
fn an_agent_that_ended_is_not_named() {
    let (mut world, _, job) = two_running();
    upgrade(&mut world, |memory| {
        memory.engine_files[0] = file("adapter", b"new")
    });
    let session = world.session(&job);
    world.becomes(
        &session,
        State::Gone(hopper_host::terminals::End::Exited(1)),
    );
    until("it ended", || {
        matches!(world.state(&job), AgentState::Ended { .. }).then_some(())
    });
    assert!(!outdated(&world, &job));
}

#[test]
fn a_start_flag_that_changes_names_an_agent() {
    let (mut world, _, job) = two_running();
    upgrade(&mut world, |memory| memory.start_word = "--another".into());
    assert!(outdated(&world, &job));
}

#[test]
fn what_only_a_foreman_carries_names_no_operator() {
    let (mut world, floor, job) = two_running();
    upgrade(&mut world, |memory| {
        memory.engine_files[1] = file("foreman", b"new")
    });
    assert!(outdated(&world, &floor));
    assert!(!outdated(&world, &job));
}

/// As 0.4.1 starts them: the folder of the files is all that the command line says.
#[test]
fn an_agent_without_a_mark_is_judged_by_its_folder() {
    let (mut world, _, job) = two_running();
    let unmark = |memory: &mut Memory| {
        memory.carries.values_mut().for_each(|one| one.mark = None);
    };
    upgrade(&mut world, unmark);
    assert!(!outdated(&world, &job));
    upgrade(&mut world, |memory| {
        memory.engine_files[0] = file("adapter", b"new")
    });
    assert!(outdated(&world, &job));
}

/// The server offers the tools, and a restart of the server does not give a running agent the new ones.
#[test]
fn the_mark_covers_the_tools() {
    let world = World::new();
    let engine = world
        .crew
        .machine
        .engine_unasked("first")
        .expect("an engine");
    assert_ne!(
        mark(engine.as_ref(), Role::Foreman),
        mark(engine.as_ref(), Role::Operator)
    );
}

/// Whoever lists the agents must not wait for a core that does not answer.
#[test]
fn listing_the_agents_asks_nothing_of_the_terminals() {
    let (mut world, _, job) = two_running();
    upgrade(&mut world, |memory| {
        memory.engine_files[0] = file("adapter", b"new")
    });
    world.memory().unreachable = true;
    assert!(outdated_in_the_list(&world, &job));
}

fn outdated_in_the_list(world: &World, agent: &AgentId) -> bool {
    let its = world.store.agent(agent).expect("an agent").person;
    let listed = world.crew.agents(None, true).expect("agents");
    listed.iter().any(|one| one.person == its && one.outdated)
}
