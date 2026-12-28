//! Agents of one server on different engines.

use super::*;

impl World {
    fn set(&self, work: Work, engine: &str) {
        self.memory().set = vec![(work, engine.into())];
    }

    fn worked(&self) -> Vec<String> {
        std::mem::take(&mut self.memory().worked)
    }
}

#[test]
fn an_agent_goes_on_with_the_engine_it_began_with() {
    let mut world = World::new();
    let floor = world.floor();
    world.opened(&floor, "floor's talk");
    world.set(Work::Operator, "second");
    let job = world.job("one");
    world.opened(&job, "talk");
    assert_eq!(world.worked(), ["first", "second"]);

    // The setting changes, and the server starts again.
    world.set(Work::Foreman, "second");
    world.restart_server();
    for (agent, engine) in [(&job, "second"), (&floor, "first")] {
        world.crew.restart(&Caller::Human, agent).expect("restarts");
        world.session(agent);
        assert_eq!(world.worked(), [engine]);
        let last = world.store.last_talk(agent).expect("look");
        assert_eq!(last.expect("a talk").engine, engine);
    }
    // Only a new agent takes the new setting.
    let next = world.job("two");
    world.session(&next);
    assert_eq!(world.worked(), ["first"]);
}

#[test]
fn an_engine_that_cannot_be_used_stops_only_the_agents_that_need_it() {
    let world = World::new();
    let why = "second was signed out: sign in";
    world.set(Work::Operator, "second");
    world.memory().unusable = HashMap::from([("second".into(), why.into())]);
    let floor = world.floor();
    world.session(&floor);
    let job = world.job("one");
    assert_eq!(world.ended(&job), why);
    assert!(world.memory().copies.is_empty(), "nothing was made for it");

    // It has said nothing yet, so it may as well begin on another engine.
    world.set(Work::Operator, "third");
    world.crew.restart(&Caller::Human, &job).expect("restarts");
    world.session(&job);
    assert_eq!(world.worked(), ["first", "third"]);
}

#[test]
fn each_engine_says_whether_it_can_work() {
    let world = World::new();
    let why = "second was signed out: sign in";
    world.memory().unusable = HashMap::from([("second".into(), why.into())]);
    let engines = world.crew.engines();
    let first = engines
        .iter()
        .find(|one| one.name == "first")
        .expect("first");
    assert_eq!(
        (first.version.as_deref(), &first.problem),
        (Some("1"), &None)
    );
    let offers = |engines: &[EngineState], name: &str| {
        let engine = engines.iter().find(|one| one.name == name);
        let offers = engine.and_then(|engine| engine.offers.clone());
        let offers = offers.expect("it says");
        let names = offers.models.into_iter().map(|model| model.name).collect();
        (names, offers.models_problem.is_some())
    };
    assert_eq!(offers(&engines, "first"), (vec!["plain".to_owned()], false));
    // One that cannot work has said why, and one that can says why its list is missing.
    assert_eq!(offers(&engines, "second"), (vec![], false));
    world.memory().unusable.clear();
    assert_eq!(offers(&world.crew.engines(), "second"), (vec![], true));
    let second = engines.iter().find(|one| one.name == "second");
    let second = second.expect("second");
    assert_eq!(
        (second.version.as_deref(), second.problem.as_deref()),
        (None, Some(why))
    );
}

#[test]
fn a_job_keeps_its_level_and_takes_what_the_settings_say_by_then() {
    let mut world = World::new();
    // Or it starts after the job on a busy machine, and is the last one.
    let foreman = world.floor();
    world.session(&foreman);
    let settings = |text: &str| serde_json::from_str(text).expect("settings");
    world.memory().settings = settings(
        r#"{"models": {"first": {
            "job_default": {"model": "m", "effort": "much"},
            "job_low": {"model": "small"},
            "subagents": {"model": "tiny"}}}}"#,
    );
    let wanted = OpenJob {
        worksite: world.worksite(),
        name: "one".into(),
        level: Some(JobLevel::Low),
    };
    let job = world.crew.open_job(&Caller::Human, &wanted).expect("a job");
    assert_eq!(job.level, Some(JobLevel::Low));
    let job = id(&job);
    world.opened(&job, "talk");
    let last = |world: &World| {
        let Models { own, subagents } = world.memory().models.last().cloned().expect("started");
        [own.model, own.effort, subagents.model].map(Option::unwrap_or_default)
    };
    assert_eq!(last(&world), ["small", "much", "tiny"]);

    world.memory().settings = settings(r#"{"models": {"first": {"job_low": {"model": "new"}}}}"#);
    world.restart_server();
    world.crew.restart(&Caller::Human, &job).expect("restarts");
    world.session(&job);
    assert_eq!(last(&world), ["new", "", ""]);

    // The word came from the file, and only the engine knows which there are.
    world.memory().settings = settings(r#"{"models": {"first": {"job_low": {"effort": "odd"}}}}"#);
    world.crew.restart(&Caller::Human, &job).expect("restarts");
    let why = world.ended(&job);
    assert!(why.contains("Choose one of little, much"), "{why}");
}
