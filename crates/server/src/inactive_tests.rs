//! An inactive worksite, on a machine in memory: nothing of it starts or costs a model run.

use super::*;
use crate::channel_summaries::{Failures, sum_all};
use crate::summaries::{Resting, fold_all};
use hopper_domain::routines::{Days, TimeOfDay, Weekday};
use hopper_protocol::WorksiteAction::{MakeActive, MakeInactive};
use hopper_store::SetRoutine;
use std::thread;

const LATER: i64 = 2_000_000_000_000;

/// A Foreman and a Job that run, a long channel and a due routine.
struct Used {
    world: World,
    foreman: AgentId,
    job: AgentId,
}

impl Used {
    fn new() -> Self {
        let world = World::new();
        world.hears_all();
        let foreman = world.floor();
        world.opened(&foreman, "talk");
        let job = world.job("kestrel");
        world.opened(&job, "talk");
        let used = Self {
            world,
            foreman,
            job,
        };
        for n in 0..30 {
            used.say(&format!("{n} {}", "long ".repeat(1000)))
                .expect("a post");
        }
        let routine = SetRoutine {
            name: "look".into(),
            words: "Look.".into(),
            channel: "general".into(),
            days: Days::try_from(Weekday::ALL.to_vec()).expect("days"),
            time: TimeOfDay::parse("08:00").expect("a time"),
            zone: Some("Europe/Berlin".into()),
            on: None,
        };
        let world = &used.world;
        let zones = world.crew.machine.zones();
        world
            .store
            .set_routine(&Caller::Human, &world.worksite(), &routine, zones, 1)
            .expect("a routine");
        used
    }

    fn say(&self, text: &str) -> Result<i64, StoreError> {
        let world = &self.world;
        let general = world
            .store
            .channel(&Caller::Human, &world.worksite(), "general")?;
        let post = WritePost {
            text: text.into(),
            key: None,
            mentions: vec![],
            attachments: vec![],
        };
        let post = world.store.write_post(&Caller::Human, general, &post, 1);
        Ok(post?.id)
    }

    fn act(&self, action: hopper_protocol::WorksiteAction) {
        let world = &self.world;
        let done = world
            .crew
            .act_on_worksite(&Caller::Human, &world.worksite(), action);
        done.unwrap_or_else(|_| panic!("{action:?}"));
    }

    fn is_stopped(&self, agent: &AgentId) -> bool {
        let record = self.world.store.agent(agent).expect("one");
        matches!(record.run, Run::Stopped { .. }) && record.asked.is_none()
    }

    fn all_stopped(&self) {
        until("both stopped", || {
            (self.is_stopped(&self.foreman) && self.is_stopped(&self.job)).then_some(())
        });
    }

    /// Everything that could start an agent or ask a model, and none of it does.
    fn nothing_happens(&self, started: usize) {
        let world = &self.world;
        world.crew.run_routines(LATER).expect("a store");
        let running = Arc::downgrade(&world.crew);
        assert!(fold_all(&running, &mut Resting::new(), || LATER).is_empty());
        sum_all(&running, &mut Failures::new(), || LATER);
        world.crew.run_waiting_checks().expect("a store");
        assert!(self.say("hello").is_err());
        assert!(
            world
                .crew
                .open_floor(&Caller::Human, &world.worksite())
                .is_err()
        );
        for agent in [&self.foreman, &self.job] {
            assert!(world.crew.restart(&Caller::Human, agent).is_err());
            assert!(world.crew.reopen(&Caller::Human, agent).is_err());
        }
        let wanted = OpenJob {
            worksite: world.worksite(),
            name: "merlin".into(),
            level: None,
        };
        assert!(world.crew.open_job(&Caller::Human, &wanted).is_err());
        // Longer than a start after the terminals were lost waits.
        thread::sleep(2 * STOPPING);
        let memory = world.memory();
        assert_eq!(memory.started.len(), started, "something was started");
        assert!(memory.asked.is_empty(), "a model was asked");
        assert!(memory.sessions.is_empty(), "something runs");
    }
}

#[test]
fn an_inactive_worksite_is_stopped_and_stays_so_also_for_the_next_server() {
    let mut used = Used::new();
    let started = used.world.memory().started.len();
    let (copies, holds) = (used.world.memory().copies.len(), 0);

    used.act(MakeInactive);

    used.all_stopped();
    assert!(
        used.world
            .crew
            .agents(None, false)
            .expect("reads")
            .is_empty()
    );
    assert!(used.world.crew.waiting().expect("reads").agents.is_empty());
    let job = used.world.store.agent(&used.job).expect("one");
    assert_eq!(
        (used.world.memory().copies.len(), job.holds.len()),
        (copies, holds)
    );
    assert!(job.copy.is_some());
    used.nothing_happens(started);

    used.world.restart_server();
    used.world.follow();
    used.world.all();
    used.nothing_happens(started);

    used.act(MakeActive);
    used.world.hears_all();
    assert!(used.is_stopped(&used.foreman) && used.is_stopped(&used.job));
    assert_eq!(used.world.memory().started.len(), started);
    let restarted = used.world.crew.restart(&Caller::Human, &used.job);
    restarted.expect("restarts once it is active");
    used.world.session(&used.job);
}

#[test]
fn an_inactive_worksite_whose_server_died_before_it_stopped_is_stopped_by_the_next() {
    for is_lost in [false, true] {
        let mut used = Used::new();
        let started = used.world.memory().started.len();
        // Marked, and the server died before it ended anything.
        let world = &used.world;
        world
            .store
            .set_worksite_active(&Caller::Human, &world.worksite(), false, 5)
            .expect("marked");
        if is_lost {
            // The machine was restarted too.
            used.world.memory().sessions.clear();
        }
        // A Foreman that is still there asks for what would start an agent.
        let world = &used.world;
        let foreman = world
            .store
            .caller_for_agent(&used.foreman)
            .expect("a caller");
        let wanted = OpenJob {
            worksite: world.worksite(),
            name: "merlin".into(),
            level: None,
        };
        assert!(world.crew.open_job(&foreman, &wanted).is_err());
        assert!(world.crew.reopen(&foreman, &used.job).is_err());
        used.world.memory().news.clear();

        used.world.restart_server();
        used.world.follow();
        used.world.all();

        used.all_stopped();
        used.nothing_happens(started);
    }
}
