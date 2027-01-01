//! Another folder for a worksite, on a machine in memory and with a settings file on the disk. What git says of a
//! folder has its tests in the host's crate.

use super::*;
use crate::Settings;
use crate::crew::new_folder::Reached;
use crate::settings::SettingsFile;
use hopper_domain::worksite::Kin;
use hopper_protocol::{AddWorksite, ChangeFolder, FolderKin, FolderLook, Worksite};
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::PathBuf;

/// A worksite `shop` that the person has renamed to `store` on the disk, with something set for it.
struct Renamed {
    world: World,
    settings: SettingsFile,
    old: WorksiteKey,
    new: WorksiteKey,
}

impl Renamed {
    fn key(world: &World, name: &str) -> WorksiteKey {
        let path = world.folder.join(name).display().to_string();
        WorksiteKey::parse(&path).expect("a worksite")
    }

    /// `open` opens agents while the old folder is there.
    fn with<T>(open: impl FnOnce(&World, &WorksiteKey) -> T) -> (Self, T) {
        let world = World::new();
        let [old, new] = ["shop", "store"].map(|name| Self::key(&world, name));
        std::fs::create_dir(old.as_str()).expect("a folder");
        let worksite = AddWorksite {
            key: old.clone(),
            label: None,
        };
        let added = world.store.add_worksite(&Caller::Human, &worksite, 1);
        added.expect("a worksite");
        let opened = open(&world, &old);
        std::fs::rename(old.as_str(), new.as_str()).expect("renamed");
        let file = world.folder.join("settings.json");
        let set = json!({"backups": 3, "setup": {old.as_str(): "make", "/work/b": "make b"}});
        std::fs::write(&file, set.to_string()).expect("settings");
        let read = Settings::read(&file).expect("settings");
        let settings = SettingsFile::new(file, read, vec!["first".into()]);
        let renamed = Self {
            world,
            settings,
            old,
            new,
        };
        (renamed, opened)
    }

    fn wanted(&self, sure: bool) -> ChangeFolder {
        ChangeFolder {
            worksite: self.old.clone(),
            folder: self.new.clone(),
            label: None,
            sure,
        }
    }

    fn look(&self) -> Result<FolderLook, String> {
        let asked = (&self.old, &self.new);
        let crew = &self.world.crew;
        let seen = crew.look_at_folder(&Caller::Human, asked, &self.settings);
        seen.map_err(|why| why.into_words().expect("a refusal"))
    }

    fn change(&self, sure: bool) -> Result<Worksite, String> {
        let crew = &self.world.crew;
        let changed = crew.change_folder(&Caller::Human, &self.wanted(sure), &self.settings);
        changed.map_err(|why| why.into_words().expect("a refusal"))
    }

    /// The server dies as soon as the change has come this far, and nothing of it goes on. The next one is there.
    fn dies_at(&mut self, point: Reached) {
        let died = catch_unwind(AssertUnwindSafe(|| {
            let reached = |at| {
                if at == point {
                    resume_unwind(Box::new(point));
                }
            };
            let wanted = self.wanted(false);
            let who = Caller::Human;
            let crew = &self.world.crew;
            crew.change_folder_by_steps(&who, &wanted, &self.settings, &reached)
        }));
        assert!(died.is_err(), "{point:?} was never reached");
        self.world.memory().news.clear();
        self.world.restart_server();
        let tidied = self.world.crew.tidy_settings(&self.settings);
        tidied.expect("tidied");
    }

    fn folders(&self) -> Vec<WorksiteKey> {
        let all = self.world.store.worksites().expect("worksites");
        let all = all.into_iter().map(|one| one.key);
        all.filter(|key| *key != self.world.worksite()).collect()
    }

    fn set_up(&self) -> Value {
        let text = std::fs::read_to_string(self.world.folder.join("settings.json"));
        let all: Value = serde_json::from_str(&text.expect("a file")).expect("JSON");
        assert_eq!(all["backups"], 3);
        all["setup"].clone()
    }

    fn told_of_it(&self, agent: &AgentId) -> Vec<String> {
        let line = self.world.store.agent(agent).expect("one").conversation_id;
        let page = self.world.store.posts(&Caller::Human, line, None, None);
        let posts = page.expect("posts").posts.into_iter().map(|post| post.text);
        posts
            .filter(|text| text.contains("changed the folder"))
            .collect()
    }
}

fn open_floor(world: &World, worksite: &WorksiteKey) -> AgentId {
    let opened = world.crew.open_floor(&Caller::Human, worksite);
    id(&opened.expect("a floor"))
}

fn open_job(world: &World, worksite: &WorksiteKey, name: &str) -> AgentId {
    let wanted = OpenJob {
        worksite: worksite.clone(),
        name: name.into(),
        level: None,
    };
    id(&world.crew.open_job(&Caller::Human, &wanted).expect("a job"))
}

/// A foreman and a job that run, and a job that the person stopped.
struct Three {
    running: [(AgentId, SessionId); 2],
    stopped: AgentId,
}

fn three(world: &World, worksite: &WorksiteKey) -> Three {
    let floor = open_floor(world, worksite);
    let first = world.opened(&floor, "floor-talk");
    let job = open_job(world, worksite, "avocet");
    let second = world.opened(&job, "job-talk");
    let stopped = open_job(world, worksite, "bittern");
    world.opened(&stopped, "stopped-talk");
    let done = world.crew.stop(&Caller::Human, &stopped);
    done.expect("stopped");
    Three {
        running: [(floor, first), (job, second)],
        stopped,
    }
}

/// Everything is in the new folder, and each agent that ran was started once since `started` starts.
fn all_went_along(renamed: &Renamed, three: &Three, started: usize, case: &str) {
    let world = &renamed.world;
    for (agent, before) in &three.running {
        is_done(world, Wish::Restart, agent, before);
    }
    world.all();
    // Longer than a start after the terminals were lost waits.
    thread::sleep(2 * STOPPING);
    let mut talks: Vec<String> = {
        let memory = world.memory();
        let starts = memory.started[started..].iter();
        starts.map(|start| start.0[1].clone()).collect()
    };
    talks.sort();
    assert_eq!(talks, ["floor-talk", "job-talk"], "{case}");
    assert_eq!(world.state(&three.stopped), AgentState::Stopped, "{case}");
    assert_eq!(
        renamed.folders(),
        std::slice::from_ref(&renamed.new),
        "{case}"
    );
    let set = json!({renamed.new.as_str(): "make", "/work/b": "make b"});
    assert_eq!(renamed.set_up(), set, "{case}");
    let running = three.running.iter().map(|(agent, _)| agent);
    for agent in running.chain([&three.stopped]) {
        let told = renamed.told_of_it(agent);
        assert_eq!(told.len(), 1, "{case}: {told:?}");
        assert!(told[0].contains(renamed.new.as_str()), "{case}: {told:?}");
        let worksite = world.store.agent(agent).expect("one").worksite;
        assert_eq!(worksite, renamed.new, "{case}");
    }
    // What the agents made is looked for in the repository where it is now.
    let leftovers = world.store.leftovers().expect("leftovers");
    assert!(!leftovers.is_empty());
    let is_new = |one: &hopper_store::Leftover| one.repository == renamed.new.as_str();
    assert!(leftovers.iter().all(is_new), "{case}: {leftovers:?}");
}

#[test]
fn a_renamed_folder_takes_everything_along_and_restarts_who_runs_once() {
    let (renamed, three) = Renamed::with(three);
    let world = &renamed.world;
    let look = renamed.look().expect("it can be");
    assert_eq!((look.kin, look.new_checkout), (FolderKin::Same, false));
    let agents = three.running.iter().map(|(agent, _)| agent);
    let people = agents.map(|agent| world.crew.agent(agent).expect("one").person);
    let mut named = look.restarts.clone();
    named.sort_by_key(|person| matches!(person, Person::Operator { .. }));
    assert_eq!(named, people.collect::<Vec<_>>());
    assert_eq!(
        renamed.folders(),
        std::slice::from_ref(&renamed.old),
        "only looked at"
    );
    assert!(world.memory().connected.is_empty());

    let started = world.memory().started.len();
    world.follow();
    let changed = renamed.change(false).expect("changed");
    assert_eq!(changed.former, std::slice::from_ref(&renamed.old));
    all_went_along(&renamed, &three, started, "no crash");
    assert_eq!(world.memory().connected, std::slice::from_ref(&renamed.new));
}

#[test]
fn a_server_that_dies_on_the_way_leaves_nothing_half_changed() {
    use Reached::{Committed, CopiesConnected, SettingsTidied, SettingsWritten};
    for point in [CopiesConnected, SettingsWritten, Committed, SettingsTidied] {
        let (mut renamed, three) = Renamed::with(three);
        let started = renamed.world.memory().started.len();
        renamed.dies_at(point);
        let case = format!("{point:?}");
        if matches!(point, CopiesConnected | SettingsWritten) {
            // Nothing is changed for anybody, and the person asks again.
            assert_eq!(
                renamed.folders(),
                std::slice::from_ref(&renamed.old),
                "{case}"
            );
            assert_eq!(renamed.set_up()[renamed.old.as_str()], "make", "{case}");
            for (agent, session) in &three.running {
                let record = renamed.world.store.agent(agent).expect("one");
                assert_eq!(session_of(&record), Some(session), "{case}");
                assert!(record.asked.is_none(), "{case}");
            }
            renamed.world.follow();
            renamed.change(false).expect("changed");
        } else {
            assert_eq!(
                renamed.folders(),
                std::slice::from_ref(&renamed.new),
                "{case}"
            );
            renamed.world.follow();
            renamed.world.all();
        }
        all_went_along(&renamed, &three, started, &case);
    }
}

#[test]
fn a_clone_is_taken_when_no_job_is_open_and_its_foreman_starts_there() {
    let (renamed, [floor, job]) = Renamed::with(|world, worksite| {
        let floor = open_floor(world, worksite);
        world.opened(&floor, "talk");
        let job = open_job(world, worksite, "avocet");
        world.opened(&job, "job-talk");
        [floor, job]
    });
    let world = &renamed.world;
    world.memory().kin = Some(Kin::Clone);
    world.memory().checkout = Some(PathBuf::from("/copies/floor-1"));
    for refused in [
        renamed.look().expect_err("looked"),
        renamed.change(true).expect_err("changed"),
    ] {
        assert!(refused.contains("the open Jobs: avocet"), "{refused}");
    }
    assert_eq!(renamed.folders(), std::slice::from_ref(&renamed.old));

    world.crew.close(&Caller::Human, &job).expect("closed");
    let look = renamed.look().expect("it can be");
    assert_eq!((look.kin, look.new_checkout), (FolderKin::Clone, true));
    let before = world.session(&floor);
    let started = world.memory().started.len();
    renamed.change(false).expect("changed");
    is_done(world, Wish::Restart, &floor, &before);
    // The store has the session a moment before the machine starts it.
    let folder = until("the start", || {
        let memory = world.memory();
        memory.started.get(started).map(|start| start.1.clone())
    });
    assert_eq!(folder, Path::new(renamed.new.as_str()));
    let told = renamed.told_of_it(&floor);
    assert!(told[0].contains("/copies/floor-1"), "{told:?}");
}

#[test]
fn an_inactive_worksite_gets_another_folder_and_nobody_is_started() {
    let (renamed, three) = Renamed::with(|world, worksite| {
        let three = three(world, worksite);
        let action = hopper_protocol::WorksiteAction::MakeInactive;
        let done = world.crew.act_on_worksite(&Caller::Human, worksite, action);
        done.expect("inactive");
        three
    });
    let world = &renamed.world;
    let started = world.memory().started.len();
    let look = renamed.look().expect("it can be");
    assert!(look.restarts.is_empty());
    renamed.change(false).expect("changed");
    let inactive = world.store.inactive_worksites().expect("worksites");
    assert_eq!(inactive[0].key, renamed.new);
    world.hears_all();
    thread::sleep(2 * STOPPING);
    assert_eq!(world.memory().started.len(), started);
    for (agent, _) in &three.running {
        assert_eq!(world.state(agent), AgentState::Stopped);
        assert_eq!(renamed.told_of_it(agent).len(), 1);
    }

    // Another worksite cannot have that folder either, and the refusal says what it is.
    let other = world.crew.look_at_folder(
        &Caller::Human,
        (&world.worksite(), &renamed.new),
        &renamed.settings,
    );
    let why = other.expect_err("taken").into_words().expect("words");
    assert!(why.contains("the inactive worksite shop"), "{why}");
}

#[test]
fn where_nobody_can_tell_the_person_has_to_be_sure() {
    let (renamed, ()) = Renamed::with(|_, _| ());
    renamed.world.memory().kin = Some(Kin::Unknown);
    let look = renamed.look().expect("it can be");
    assert_eq!((look.kin, look.restarts.len()), (FolderKin::Unknown, 0));
    let refused = renamed.change(false).expect_err("not sure");
    assert!(refused.contains("say that you are sure"), "{refused}");
    assert_eq!(renamed.folders(), std::slice::from_ref(&renamed.old));
    renamed.change(true).expect("sure");
    assert_eq!(renamed.folders(), std::slice::from_ref(&renamed.new));

    let (renamed, ()) = Renamed::with(|_, _| ());
    renamed.world.memory().kin = Some(Kin::Stranger);
    let refused = renamed.change(true).expect_err("another repository");
    assert!(refused.contains("another repository"), "{refused}");
}

#[test]
fn a_name_goes_with_the_folder_and_stays_when_that_is_refused() {
    let (renamed, ()) = Renamed::with(|_, _| ());
    renamed.world.memory().kin = Some(Kin::Unknown);
    let change = |label: &str, sure| {
        let label = Some(label.to_owned());
        let wanted = ChangeFolder {
            label,
            ..renamed.wanted(sure)
        };
        let crew = &renamed.world.crew;
        crew.change_folder(&Caller::Human, &wanted, &renamed.settings)
    };
    let label_of = |key: &WorksiteKey| {
        let all = renamed.world.store.worksites().expect("worksites");
        all.into_iter().find(|it| it.key == *key).map(|it| it.label)
    };
    assert!(change("Web shop", false).is_err());
    assert!(change(&"x".repeat(61), true).is_err());
    assert_eq!(label_of(&renamed.old).as_deref(), Some("shop"));
    assert_eq!(renamed.set_up()[renamed.old.as_str()], "make");
    assert!(change("", true).is_ok());
    assert_eq!(label_of(&renamed.new).as_deref(), Some("store"));
}

#[test]
fn what_cannot_be_the_new_folder_is_refused_and_nothing_is_changed() {
    let (mut renamed, _) = Renamed::with(three);
    let real = renamed.new.clone();
    let refused = |renamed: &Renamed, words: &str| {
        for said in [
            renamed.look().expect_err(words),
            renamed.change(true).expect_err(words),
        ] {
            assert!(said.contains(words), "{said}");
        }
        assert!(renamed.world.memory().connected.is_empty());
        assert_eq!(renamed.folders(), std::slice::from_ref(&renamed.old));
    };
    renamed.new = Renamed::key(&renamed.world, "nowhere");
    refused(&renamed, "there is no folder");

    // Another worksite by another path.
    renamed.new = Renamed::key(&renamed.world, "link");
    let link = Path::new(renamed.new.as_str());
    std::os::unix::fs::symlink(&renamed.world.folder, link).expect("a link");
    refused(&renamed, "is the worksite");

    // The copies would be made at the old place again.
    renamed.new = real;
    let file = renamed.world.folder.join("settings.json");
    let inside = format!("{}/copies", renamed.old);
    let set = json!({"backups": 3, "copies": {renamed.old.as_str(): {"folder": inside}}});
    std::fs::write(&file, set.to_string()).expect("settings");
    refused(&renamed, "set another folder for them first");

    let asked = (&renamed.old, &renamed.new);
    let agent = Caller::Foreman {
        agent: AgentId::mint(1),
        floor: FloorId::mint(1),
    };
    let crew = &renamed.world.crew;
    let by_agent = crew.look_at_folder(&agent, asked, &renamed.settings);
    assert!(by_agent.is_err());
}

#[test]
fn a_change_waits_for_no_start_and_leaves_the_settings_as_they_were() {
    let (renamed, hold) = Renamed::with(|world, worksite| {
        let hold = world.hold_start();
        open_floor(world, worksite);
        until("the start", || {
            world.memory().hold_start.is_none().then_some(())
        });
        hold
    });
    let refused = renamed.change(false).expect_err("it is being started");
    assert!(refused.contains("try again shortly"), "{refused}");
    assert_eq!(renamed.folders(), std::slice::from_ref(&renamed.old));
    assert_eq!(renamed.set_up()[renamed.old.as_str()], "make");
    assert!(renamed.set_up().get(renamed.new.as_str()).is_none());
    drop(hold);
}

#[test]
fn a_start_without_the_worksites_folder_says_what_the_person_can_do() {
    let (renamed, floor) = Renamed::with(|world, worksite| {
        let floor = open_floor(world, worksite);
        world.opened(&floor, "talk");
        floor
    });
    let world = &renamed.world;
    let job = open_job(world, &renamed.old, "avocet");
    let restarted = world.crew.restart(&Caller::Human, &floor);
    restarted.expect("it is tried");
    let hand_in = world.crew.hand_in(&renamed.old).expect_err("no folder");
    let hand_in = hand_in.into_words().expect("words");
    for why in [world.ended(&job), world.ended(&floor), hand_in] {
        for words in ["connect the disk", "change the folder in the settings"] {
            assert!(why.contains(words), "{why}");
        }
    }
}
