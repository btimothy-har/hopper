//! What an agent reads about those who worked in its worksite before, on a machine that is only in memory.

use super::*;
use crate::history::{find_jobs, transcript};
use hopper_domain::blueprints::{NewStep, StepKind};
use hopper_domain::tickets::TicketNumber;
use hopper_engine::tools::FindJobs;
use hopper_protocol::AddWorksite;
use serde_json::Value;

fn file(world: &World, worksite: &WorksiteKey, title: &str, body: &str) -> TicketNumber {
    let ticket = FileTicket {
        worksite: worksite.clone(),
        title: title.into(),
        body: body.into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let number = filed.expect("a ticket").number;
    act(
        world,
        worksite,
        number,
        &Caller::Human,
        TicketAction::Promote { rank: None },
        "",
    );
    number
}

fn act(
    world: &World,
    worksite: &WorksiteKey,
    number: TicketNumber,
    who: &Caller,
    action: TicketAction,
    text: &str,
) {
    let act = ActOnTicket {
        action,
        text: text.into(),
        branch: (!text.is_empty()).then(|| "job/walrus".into()),
        pull: (!text.is_empty()).then(|| "https://example.test/pull/7".into()),
    };
    let done = world.store.act_on_ticket(who, worksite, number, &act, 2);
    done.expect("act");
}

/// Two Jobs named kestrel, the first closed, and one more without any work. In another worksite, a Job that did the
/// same as the first.
struct Past {
    world: World,
    foreman: Caller,
    operator: Caller,
    floor: AgentId,
    closed: AgentId,
    open: AgentId,
    /// Of the Job in the other worksite.
    stranger: JobId,
}

impl Past {
    fn new() -> Self {
        let world = World::new();
        world.follow();
        world.all();
        let floor = world.floor();
        world.opened(&floor, "foreman-talk");
        let worksite = world.worksite();

        let closed = world.job("kestrel");
        world.opened(&closed, "first-talk");
        let operator = world.store.caller_for_agent(&closed).expect("a caller");
        let number = file(
            &world,
            &worksite,
            "Teach the parser walruses",
            "They have tusks.",
        );
        act(
            &world,
            &worksite,
            number,
            &operator,
            TicketAction::Claim,
            "",
        );
        let steps = [NewStep {
            kind: StepKind::Build,
            goal: "a quokka parser".into(),
            criteria: vec!["a zebrafish parses".into()],
        }];
        let wanted = (
            &["porpoises stay dry".to_owned()][..],
            &[number][..],
            &steps[..],
        );
        world.memory().files = "start".into();
        world.crew.file_blueprint(&operator, wanted).expect("files");
        let why = "Found that the flamingo cache is stale.";
        act(
            &world,
            &worksite,
            number,
            &operator,
            TicketAction::Block,
            why,
        );
        world.crew.close(&Caller::Human, &closed).expect("closes");

        let open = world.job("kestrel");
        world.opened(&open, "second-talk");
        let operator = world.store.caller_for_agent(&open).expect("a caller");
        let number = file(&world, &worksite, "Count the narwhals", "One by one.");
        act(
            &world,
            &worksite,
            number,
            &operator,
            TicketAction::Claim,
            "",
        );

        let other = WorksiteKey::parse(&world.folder.join("other").display().to_string());
        let other = other.expect("a worksite");
        let wanted = AddWorksite {
            key: other.clone(),
            label: None,
        };
        let added = world.store.add_worksite(&Caller::Human, &wanted, 1);
        added.expect("added");
        std::fs::create_dir_all(world.folder.join("other")).expect("a folder");
        world
            .crew
            .open_floor(&Caller::Human, &other)
            .expect("a floor");
        let wanted = OpenJob {
            worksite: other.clone(),
            name: "osprey".into(),
            level: None,
        };
        let stranger = world.crew.open_job(&Caller::Human, &wanted).expect("a job");
        let Person::Operator { job: stranger, .. } = stranger.person else {
            panic!("a job");
        };

        let foreman = world.store.caller_for_agent(&floor).expect("a caller");
        Self {
            world,
            foreman,
            operator,
            floor,
            closed,
            open,
            stranger: stranger.id,
        }
    }

    fn find(&self, who: &Caller, words: Option<&str>, limit: Option<usize>) -> String {
        let wanted = FindJobs {
            words: words.map(str::to_owned),
            limit,
        };
        find_jobs(&self.world.store, who, &wanted).expect("found")
    }

    fn jobs(&self, who: &Caller, words: &str) -> Vec<Value> {
        let said = self.find(who, Some(words), None);
        let said: Value = serde_json::from_str(&said).unwrap_or_default();
        said["jobs"].as_array().cloned().unwrap_or_default()
    }

    fn transcript(&self, who: &Caller, of: &str) -> Result<String, String> {
        transcript(&self.world.store, &self.world.crew, who, of)
            .map_err(|error| error.into_words().expect("for the agent"))
    }
}

#[test]
fn find_jobs_looks_through_open_and_closed_jobs_of_its_worksite() {
    let past = Past::new();
    for who in [&past.foreman, &past.operator] {
        // By a word of its ticket, of its blueprint, and of what it said when it let go.
        for word in [
            "walruses",
            "tusks",
            "porpoises",
            "quokka",
            "zebrafish",
            "flamingo",
        ] {
            let found = past.jobs(who, word);
            assert_eq!(found.len(), 1, "{word}: {found:?}");
            let one = &found[0];
            assert_eq!(one["job"], "kestrel");
            assert_eq!(one["did"], "Found that the flamingo cache is stale.");
            assert_eq!(one["branch"], "job/walrus");
            assert_eq!(one["pull"], "https://example.test/pull/7");
            assert!(one["ran"].as_str().expect("when").contains(" to "), "{one}");
            let ticket = one["tickets"][0].as_str().expect("a ticket");
            assert!(
                ticket.starts_with("#1 Teach the parser walruses ("),
                "{ticket}"
            );
        }
        assert_eq!(past.jobs(who, "narwhals").len(), 1);

        // By its name, which two of them have had.
        let both = past.jobs(who, "kestrel");
        assert_eq!(both.len(), 2, "{both:?}");
        assert_ne!(both[0]["id"], both[1]["id"]);
        assert_ne!(both[0]["ran"], both[1]["ran"]);

        assert!(past.jobs(who, "osprey").is_empty());
        let none = past.find(who, Some("osprey"), None);
        assert!(none.starts_with("No Job here matches"), "{none}");
    }
}

#[test]
fn find_jobs_without_words_gives_a_handful_of_the_newest_and_says_how_to_see_more() {
    let past = Past::new();
    for name in ["a", "b", "c", "d", "e"] {
        past.world.job(name);
    }
    let said = past.find(&past.foreman, None, None);
    let said: Value = serde_json::from_str(&said).expect("json");
    let names: Vec<_> = said["jobs"]
        .as_array()
        .expect("jobs")
        .iter()
        .map(|job| job["job"].clone())
        .collect();
    assert_eq!(names, ["e", "d", "c", "b", "a"]);
    assert_eq!(said["more"], "2 more: raise limit, or use other words");
    let all: Value = serde_json::from_str(&past.find(&past.foreman, None, Some(20))).expect("json");
    assert_eq!(all["jobs"].as_array().expect("jobs").len(), 7);
    assert_eq!(all["more"], Value::Null);
    let wanted = FindJobs {
        words: None,
        limit: Some(21),
    };
    assert!(find_jobs(&past.world.store, &past.foreman, &wanted).is_err());
}

#[test]
fn transcript_of_a_job_is_given_by_what_find_jobs_answers() {
    let past = Past::new();
    for who in [&past.foreman, &past.operator] {
        for (word, talk) in [("walruses", "first-talk"), ("narwhals", "second-talk")] {
            let found = past.jobs(who, word);
            let id = found[0]["id"].as_str().expect("an id");
            let said = past.transcript(who, id).expect("given");
            assert!(said.contains(&format!("\n/talks/{talk}\n")), "{said}");
        }
        // A name that was taken twice says which to ask for.
        let why = past.transcript(who, "kestrel").expect_err("two");
        let ids = past.jobs(who, "kestrel");
        for job in &ids {
            assert!(why.contains(job["id"].as_str().expect("an id")), "{why}");
        }
        for of in ["osprey", past.stranger.as_str()] {
            let why = past.transcript(who, of).expect_err("another worksite");
            assert!(why.starts_with("no Job or Foreman here"), "{why}");
        }
    }
}

#[test]
fn transcript_of_a_job_with_a_name_of_its_own_is_given_by_that_name() {
    let past = Past::new();
    let heron = past.world.job("heron");
    past.world.opened(&heron, "heron-talk");
    let said = past.transcript(&past.operator, "Heron").expect("given");
    assert!(said.contains("\n/talks/heron-talk\n"), "{said}");
}

#[test]
fn transcript_is_of_the_newest_conversation_and_says_when_it_is_gone() {
    let past = Past::new();
    let id = past.jobs(&past.foreman, "narwhals")[0]["id"].clone();
    let id = id.as_str().expect("an id");
    let session = past.world.store.last_session(&past.open).expect("look");
    let session = session.expect("a session");
    past.world
        .store
        .open_session(&session, "newer", 9)
        .expect("moves");
    let said = past.transcript(&past.foreman, id).expect("given");
    assert!(said.contains("/talks/newer"), "{said}");
    assert!(!said.contains("second-talk"), "{said}");

    past.world
        .store
        .open_session(&session, "gone", 10)
        .expect("moves");
    let said = past.transcript(&past.foreman, id).expect("an answer");
    assert!(said.starts_with("There is no file"), "{said}");
    assert!(!said.contains("/talks/"), "{said}");
}

#[test]
fn transcript_of_the_foreman_is_given_and_of_past_ones() {
    let past = Past::new();
    for who in [&past.foreman, &past.operator] {
        let said = past.transcript(who, "foreman").expect("given");
        assert!(said.contains("\n/talks/foreman-talk\n"), "{said}");
        assert!(!said.contains("Earlier"), "{said}");
    }
    let world = &past.world;
    world
        .crew
        .close(&Caller::Human, &past.open)
        .expect("closes");
    world
        .crew
        .close(&Caller::Human, &past.floor)
        .expect("closes");
    let next = world.floor();
    world.opened(&next, "next-talk");
    let who = world.store.caller_for_agent(&next).expect("a caller");

    let said = past.transcript(&who, "Foreman").expect("given");
    assert!(said.contains("\n/talks/next-talk\n"), "{said}");
    let old = past.floor.as_str();
    assert!(said.contains(&format!("can hand over: {old} (")), "{said}");
    let said = past.transcript(&who, old).expect("given");
    assert!(said.contains("\n/talks/foreman-talk\n"), "{said}");
    // What was closed is still there.
    assert!(past.closed != past.open);
    assert_eq!(past.jobs(&who, "walruses").len(), 1);
}

#[test]
fn find_jobs_tells_what_a_job_said_last_whatever_its_tickets_are_numbered() {
    let past = Past::new();
    let worksite = past.world.worksite();
    let heron = past.world.job("heron");
    past.world.opened(&heron, "heron-talk");
    let who = past.world.store.caller_for_agent(&heron).expect("a caller");
    let [lower, higher] = ["Weigh the walnuts", "Sort the walnuts"]
        .map(|title| file(&past.world, &worksite, title, "Now."));
    for number in [lower, higher] {
        act(
            &past.world,
            &worksite,
            number,
            &who,
            TicketAction::Claim,
            "",
        );
    }
    for (number, text) in [(higher, "Sorted them."), (lower, "Weighed them last.")] {
        act(
            &past.world,
            &worksite,
            number,
            &who,
            TicketAction::Block,
            text,
        );
    }
    assert_eq!(past.jobs(&who, "walnuts")[0]["did"], "Weighed them last.");
}
