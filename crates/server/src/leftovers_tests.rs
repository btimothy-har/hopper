//! What is cleared away, and when. What git says about it has its tests in the host's crate.

use super::*;
use crate::leftovers::clear;
use hopper_domain::leftovers::Change;
use hopper_store::Leftover;
use std::time::UNIX_EPOCH;

const DAY: i64 = 24 * 60 * 60 * 1000;

fn branch(name: &str) -> Thing {
    Thing::Branch(name.into())
}

impl World {
    fn clear(&self, days: u32, at: i64) -> Vec<String> {
        clear(&Arc::downgrade(&self.crew), days, at)
    }

    fn things(&self) -> Vec<Thing> {
        let all = self.store.leftovers().expect("reads");
        all.into_iter().map(|one| one.thing).collect()
    }

    fn left(&self, thing: &Thing) -> Leftover {
        let all = self.store.leftovers().expect("reads");
        let found = all.into_iter().find(|one| one.thing == *thing);
        found.expect("it is there")
    }

    fn recorded(&self, session: &SessionId, thing: Thing, change: Change, at: i64) {
        self.memory().recorded.push(Touch {
            repository: self.worksite().to_string(),
            thing,
            change,
            job: None,
            session: Some(session.clone()),
            at,
        });
    }
}

#[test]
fn a_session_is_told_where_to_record_what_it_does() {
    let world = World::new();
    let floor = world.floor();
    let first = world.session(&floor);
    let job = world.job("one");
    let second = world.session(&job);
    let recording = world.memory().recording.clone();
    let worksite = world.worksite();
    let who = world.crew.agent(&job).expect("an agent").person;
    let Person::Operator { job, .. } = who else {
        panic!("an operator")
    };
    let expected = [
        format!("{worksite} no job {first} 0"),
        format!("{worksite} {} {second} 0", job.id),
    ];
    assert_eq!(recording, expected);
}

#[test]
fn a_job_that_closes_takes_its_branch_along_once_that_has_landed() {
    let world = World::new();
    world.floor();
    for landed in [true, false] {
        let job = world.job("one");
        world.session(&job);
        world.memory().landed = landed;
        let before = now();
        world.crew.close(&Caller::Human, &job).expect("closes");
        if landed {
            assert_eq!(world.things(), [Thing::Kept("refs/kept/x".into())]);
        } else {
            let left = world.left(&branch("job/x"));
            assert!(left.touched_at >= before && !left.in_use);
            assert_eq!(world.things().len(), 2, "nor is the copy left");
        }
    }
}

#[test]
fn what_nobody_used_for_its_days_goes_and_its_last_commit_later() {
    let world = World::new();
    let floor = world.floor();
    let session = world.session(&floor);
    let start = now();
    world.recorded(&session, branch("one"), Change::Made, start);
    world.recorded(&session, branch("theirs"), Change::Touched, start);
    world.recorded(&session, branch("one"), Change::Touched, start + DAY);
    assert_eq!(world.clear(30, start + 31 * DAY - 1), [""; 0]);
    assert_eq!(world.things(), [branch("one")]);
    assert_eq!(world.clear(0, start + 400 * DAY), [""; 0]);
    assert!(world.memory().cleared.is_empty());

    // Checked out somewhere, and then committed to by the person.
    let person = start + 20 * DAY;
    let at = UNIX_EPOCH + Duration::from_millis(u64::try_from(person).expect("after 1970"));
    world.memory().clearing = VecDeque::from([Cleared::InUse, Cleared::Used(at)]);
    assert_eq!(world.clear(30, start + 31 * DAY), [""; 0]);
    assert_eq!(world.left(&branch("one")).touched_at, start + DAY);
    assert_eq!(world.clear(30, start + 31 * DAY), [""; 0]);
    assert_eq!(world.left(&branch("one")).touched_at, person);

    let gone = start + 50 * DAY;
    assert_eq!(world.clear(30, gone), [""; 0]);
    assert_eq!(world.things(), [Thing::Kept("refs/kept/one".into())]);
    assert_eq!(world.clear(1, gone + 29 * DAY), [""; 0]);
    assert!(world.memory().forgotten.is_empty());
    assert_eq!(world.clear(1, gone + 30 * DAY), [""; 0]);
    assert_eq!(world.memory().forgotten, ["refs/kept/one"]);
    assert_eq!(world.things(), []);
}

#[test]
fn nothing_goes_that_an_open_job_or_a_running_session_has() {
    let world = World::new();
    let floor = world.floor();
    let session = world.session(&floor);
    world.session(&world.job("one"));
    let tree = Thing::Worktree("/tree".into());
    world.recorded(&session, tree.clone(), Change::Made, now());
    let late = now() + 400 * DAY;
    assert_eq!(world.clear(30, late), [""; 0]);
    assert!(world.memory().cleared.is_empty());
    assert_eq!(world.things().len(), 3);

    world
        .store
        .agent_ended(&floor, "test", (ProgramEnd::Exited(0), now()), now())
        .expect("ends");
    world.memory().clearing = VecDeque::from([Cleared::Worktree {
        branch: Some("loose".into()),
    }]);
    assert_eq!(world.clear(30, late), [""; 0]);
    assert_eq!(world.memory().cleared, [tree]);
    // The commits that it had on no branch have their own days.
    assert_eq!(world.left(&branch("loose")).touched_at, late);
}

#[test]
fn what_is_gone_is_forgotten_and_a_new_name_is_followed() {
    let world = World::new();
    let floor = world.floor();
    let session = world.session(&floor);
    world.recorded(&session, branch("one"), Change::Made, now());
    world.recorded(&session, branch("two"), Change::Made, now());
    world.memory().missing = vec![branch("two")];
    assert_eq!(world.clear(30, now()), [""; 0]);
    assert_eq!(world.things(), [branch("one")]);

    world.memory().renamed = Some("uno".into());
    world.recorded(&session, branch("one"), Change::Gone, now());
    // The person's own, which was never ours.
    world.recorded(&session, branch("theirs"), Change::Gone, now());
    assert_eq!(world.clear(30, now()), [""; 0]);
    assert_eq!(world.things(), [branch("uno")]);
}
