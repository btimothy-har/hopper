//! The crew on a machine that is only in memory. Real terminals and real git have their tests in the host's crate.

use super::follow::STOPPING;
use super::*;
use crate::answer::ApiError;
use crate::engines::Work;
use hopper_domain::blueprints::{Change, NewStep, Stage, StepKind};
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::deliveries::News as Told;
use hopper_domain::fleet::{
    Finding, Known, LOOK_EVERY_MS, LeftBehind, OtherDefault, SETTING_UP_LINE, SETUP_LEFT_FILES,
    SetupFailed, Status, Unreached, Unsaved,
};
use hopper_domain::leftovers::{Thing, Touch};
use hopper_domain::tickets::CloseReason;
use hopper_engine::{EngineError, Once};
use hopper_host::git::Cleared;
use hopper_host::terminals::{News, State, Wait};
use hopper_protocol::{
    ActOnBlueprint, ActOnTicket, AgentState, FileTicket, Person, TicketAction, WaitsFor, WritePost,
};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

#[path = "channel_summaries_tests.rs"]
mod channel_summaries;
#[path = "checks_tests.rs"]
mod checks;
#[path = "comeback_tests.rs"]
mod comebacks;
#[path = "engines_tests.rs"]
mod engines;
#[path = "history_tests.rs"]
mod history;
#[path = "inactive_tests.rs"]
mod inactive;
#[path = "leftovers_tests.rs"]
mod leftovers;
#[path = "new_folder_tests.rs"]
mod new_folder;
#[path = "restart_due_tests.rs"]
mod restart_tests;
#[path = "routines_tests.rs"]
mod routines;
#[path = "crew_tests/stand_in.rs"]
mod stand_in;
#[path = "summaries_tests.rs"]
mod summaries;
#[path = "walkthroughs_tests.rs"]
mod walkthroughs;

use stand_in::*;

#[test]
fn an_agent_starts_in_its_folder_with_a_key_and_shows_what_it_does() {
    let world = World::new();
    world.follow();
    world.all();
    let floor = world.floor();
    assert_eq!(world.state(&floor), AgentState::Starting { line: None });
    world.session(&floor);
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    world.becomes(&session, State::Working);
    world.reaches(&job, &AgentState::Working);
    let seen = world.crew.agent(&job).expect("an agent");
    assert_eq!(seen.since, Some(7));
    assert_eq!(seen.copy.map(|copy| copy.branch), Some("job/x".into()));
    {
        let memory = world.memory();
        assert_eq!(memory.started[0].1, Path::new(world.worksite().as_str()));
        let (program, folder, key) = &memory.started[1];
        assert_eq!(*program, ["engine", "new"]);
        assert_eq!(*folder, std::env::temp_dir());
        let credential = world.store.identify(key, now()).expect("look up");
        let who = credential.expect("the key counts").caller;
        assert!(matches!(who, Caller::Operator { agent, .. } if agent == job));
    }
    // The last state that was seen is not shown as if it were still so.
    world.news(News::Lost);
    world.reaches(&job, &AgentState::Unknown);
    world.all();
    world.reaches(&job, &AgentState::Working);
}

#[test]
fn a_server_does_not_start_when_it_cannot_read_what_the_last_one_left() {
    let world = World::new();
    let path = world.folder.join("broken");
    drop(Store::open(&path).expect("a store"));
    let store = Arc::new(Store::open(&path).expect("the store again"));
    // Only the first page of the file is left, so that it opens and nothing in it can be read.
    let file = std::fs::OpenOptions::new().write(true).open(&path);
    file.and_then(|file| file.set_len(4096)).expect("cut short");
    let machine = Arc::new(Shared(Arc::clone(&world.machine)));
    let records = crate::records::Records::new(world.folder.join("checks"));
    let crew = Crew::new(store, machine, "http://here".into(), records);
    assert!(matches!(crew, Err(StoreError::Broken(_))));
}

#[test]
fn terminals_that_cannot_come_back_are_shown_until_they_do() {
    let world = World::new();
    world.follow();
    world.news(News::Lost);
    let waits = || world.crew.waiting().expect("a list").agents.len();
    // Nobody needs the terminals yet, so they are left alone.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(world.memory().woken, 0);

    world.memory().no_wake = Some("no core\nhere".into());
    let floor = world.floor();
    assert_eq!(world.ended(&floor), "no core\u{fffd}here");
    world.memory().no_wake = None;
    world.crew.restart(&Caller::Human, &floor).expect("restart");
    let session = world.opened(&floor, "talk");
    world.becomes(&session, State::Working);
    world.all();
    world.reaches(&floor, &AgentState::Working);
    assert_eq!(waits(), 0);

    // What holds the terminals stops, and calls them lost before it is gone.
    world.memory().no_wake = Some("no core".into());
    world.becomes(&session, State::Gone(End::Lost));
    std::thread::sleep(Duration::from_millis(50));
    world.memory().unreachable = true;
    world.news(News::Lost);
    let line = "no core".to_owned();
    world.reaches(&floor, &AgentState::Failed { line });
    assert_eq!(waits(), 1);
    std::thread::sleep(STOPPING * 2);
    assert_eq!(waits(), 1);
    assert!(matches!(world.state(&floor), AgentState::Failed { .. }));
    // The terminals are back, without what ran in them. The agent goes on in a new session.
    {
        let mut memory = world.memory();
        (memory.no_wake, memory.unreachable) = (None, false);
        memory.sessions.clear();
    }
    world.all();
    assert_ne!(world.session(&floor), session);
    world.all();
    world.reaches(&floor, &AgentState::Starting { line: None });
    assert_eq!(waits(), 0);
}

#[test]
fn what_goes_wrong_is_said_by_the_agent_and_a_restart_goes_on() {
    let world = World::new();
    world.follow();
    world.all();
    world.session(&world.floor());
    world.memory().no_copy = Some("git said no\u{1b}[2J".into());
    let job = world.job("kestrel");
    let why = world.ended(&job);
    assert_eq!(why, "git said no\u{fffd}[2J");

    world.crew.restart(&Caller::Human, &job).expect("restart");
    let session = world.opened(&job, "talk");
    let refused = world.crew.reopen(&Caller::Human, &job);
    let refused = refused.expect_err("it runs").into_words();
    assert!(refused.expect("words").contains("write to it"));
    assert_eq!(world.session(&job), session);
    world.becomes(&session, State::Gone(End::Exited(3)));
    assert!(
        world
            .ended(&job)
            .ends_with("exit code 3. The last line it showed: > _")
    );
    // Its terminal stays, to be read.
    assert!(world.crew.screen(&job).expect("a screen").contains("Pick"));

    world.crew.restart(&Caller::Human, &job).expect("restart");
    let next = world.opened(&job, "lost");
    assert_ne!(next, session);
    world.crew.restart(&Caller::Human, &job).expect("restart");
    let last = world.session(&job);
    let memory = world.memory();
    let resumed: Vec<&str> = memory.started[1..]
        .iter()
        .map(|s| s.0[1].as_str())
        .collect();
    assert_eq!(resumed, ["new", "talk", "new"]);
    assert_eq!(memory.copies.len(), 1, "one copy for all its runs");
    let left: Vec<_> = memory.sessions.keys().collect();
    assert!(left.contains(&&last) && !left.contains(&&session) && !left.contains(&&next));
}

/// Whoever hears of a change is told before the write returns. A slow one leaves time to restart in between.
#[test]
fn an_agent_can_be_restarted_as_soon_as_its_end_is_seen() {
    let world = World::new();
    world.follow();
    world.all();
    world
        .store
        .on_change(|| std::thread::sleep(Duration::from_millis(200)));
    world.memory().unusable = HashMap::from([("first".into(), "signed out".into())]);
    let floor = world.floor();
    assert_eq!(world.ended(&floor), "signed out");
    world.memory().unusable.clear();
    let restarted = world.crew.restart(&Caller::Human, &floor);
    restarted.expect("restarts after a start that failed");

    let session = world.session(&floor);
    world.becomes(&session, State::Gone(End::Exited(3)));
    world.ended(&floor);
    let restarted = world.crew.restart(&Caller::Human, &floor);
    restarted.expect("restarts after its program ended");
}

#[test]
fn a_new_server_takes_back_what_runs_and_goes_on_with_what_was_lost() {
    let mut world = World::new();
    world.session(&world.floor());
    let [kept, lost, crashed] = ["a", "b", "c"].map(|name| {
        let job = world.job(name);
        let session = world.opened(&job, name);
        (job, session)
    });
    world.memory().sessions.remove(&lost.1);
    world.becomes(&crashed.1, State::Gone(End::Exited(1)));
    world.becomes(&kept.1, State::Idle);
    world.memory().news.clear();
    // One that was still being prepared, and a program whose session the store has ended.
    let ids = (&JobId::mint(1), &AgentId::mint(1));
    let half = world.store.open_job(
        &Caller::Human,
        &world.worksite(),
        ("d", JobLevel::Default),
        ids,
        1,
    );
    let half = half.expect("a job").id;
    let stranger = SessionId::mint(5);
    world.becomes(&stranger, State::Idle);
    world.memory().news.clear();

    world.restart_server();
    let started = world.memory().started.len();
    world.follow();
    world.all();
    world.reaches(&kept.0, &AgentState::Idle);
    assert!(world.ended(&crashed.0).contains("exit code 1"));
    assert!(world.ended(&half).contains("Restart it"));
    until("a new run", || {
        (world.memory().started.len() > started).then_some(())
    });
    let again = world.session(&lost.0);
    assert_ne!(again, lost.1);
    assert_eq!(
        session_of(&world.store.agent(&kept.0).expect("one")),
        Some(&kept.1)
    );
    until("the stranger's end", || {
        (!world.memory().sessions.contains_key(&stranger)).then_some(())
    });
    let memory = world.memory();
    assert_eq!(memory.started.len(), started + 1);
    assert_eq!(memory.started[started].0[1], "b", "the same conversation");
}

#[test]
fn news_after_a_restart_reaches_the_new_server_alone() {
    let mut world = World::new();
    world.follow();
    world.all();
    world.floor();
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    world.becomes(&session, State::Idle);
    world.reaches(&job, &AgentState::Idle);
    let old = Arc::downgrade(&world.crew);
    world.restart_server();
    world.all();
    // The new one does not follow yet. The old one gets the first look, if anything of it still does.
    let has_news = until("the end of the old server, or its look at the news", || {
        let has_news = !world.memory().news.is_empty();
        (!has_news || old.upgrade().is_none()).then_some(has_news)
    });
    assert!(has_news, "the old server took it");
    world.follow();
    world.reaches(&job, &AgentState::Idle);
}

/// What each wish leads to.
const WISHES: [Wish; 3] = [Wish::Stop, Wish::Restart, Wish::Close];

fn ask(crew: &Arc<Crew>, wish: Wish, agent: &AgentId) -> Result<Agent, ApiError> {
    match wish {
        Wish::Stop => crew.stop(&Caller::Human, agent),
        Wish::Restart => crew.restart(&Caller::Human, agent),
        Wish::Close => crew.close(&Caller::Human, agent),
    }
}

/// Waits until an agent is what was asked for. After a Restart that is a new session.
fn is_done(world: &World, wish: Wish, agent: &AgentId, before: &SessionId) {
    until(wish.name(), || {
        let record = world.store.agent(agent).expect("one");
        let is_it = match &record.run {
            Run::Stopped { .. } => wish == Wish::Stop,
            Run::Closed { .. } => wish == Wish::Close,
            Run::Running { session, .. } => wish == Wish::Restart && session != before,
            Run::Ended { why, .. } => panic!("{wish:?}: {why}"),
            Run::Preparing => false,
        };
        (is_it && record.asked.is_none()).then_some(())
    });
}

/// A job whose server gets no further in this than where `hold` holds it. The next one is there and has not heard of any
/// session.
fn died_in(wish: Wish, hold: fn(&World) -> Sender<()>) -> (World, AgentId, SessionId) {
    let mut world = World::new();
    world.floor();
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    std::mem::forget(hold(&world));
    let (old, its) = (Arc::clone(&world.crew), job.clone());
    thread::spawn(move || ask(&old, wish, &its));
    until("the hold", || {
        let memory = world.memory();
        let is_held = memory.hold_end.is_none() && memory.hold_close.is_none();
        (is_held && !memory.sessions.contains_key(&session)).then_some(())
    });
    world.memory().news.clear();
    world.restart_server();
    (world, job, session)
}

/// What the Foreman was told of the job.
fn told_of_it(world: &World) -> Vec<String> {
    let all = world.store.agents(None, false).expect("agents");
    let is_foreman = |record: &&AgentRecord| matches!(record.person, Person::Foreman { .. });
    let line = all.iter().find(is_foreman).expect("one").conversation_id;
    let page = world.store.posts(&Caller::Human, line, None, None);
    let posts = page.expect("posts").posts.into_iter().map(|post| post.text);
    posts.filter(|text| text.contains("kestrel")).collect()
}

#[test]
fn what_was_asked_for_is_finished_by_the_next_server_when_its_own_dies() {
    for (wish, is_listed) in WISHES.into_iter().flat_map(|w| [(w, true), (w, false)]) {
        let (world, job, session) = died_in(wish, World::hold_end);
        if is_listed {
            world.becomes(&session, State::Gone(End::Killed));
            world.memory().news.clear();
        }
        let started = world.memory().started.len();
        world.follow();
        world.all();
        is_done(&world, wish, &job, &session);
        world.all();
        // Longer than a start after the terminals were lost waits.
        thread::sleep(2 * STOPPING);
        is_done(&world, wish, &job, &session);
        let told = told_of_it(&world);
        assert_eq!(told.len(), usize::from(wish == Wish::Stop), "{told:?}");
        assert!(
            told.iter()
                .all(|text| text.starts_with("The person stopped the Operator of"))
        );
        let memory = world.memory();
        let starts = &memory.started[started..];
        assert_eq!(starts.len(), usize::from(wish == Wish::Restart), "{wish:?}");
        assert!(
            starts.iter().all(|start| start.0[1] == "talk"),
            "its conversation"
        );
        assert_eq!(memory.copies.is_empty(), wish == Wish::Close);
        // Both servers went by the one look.
        let noted = format!("look 1 at {session}");
        assert_eq!(memory.recalled, [noted.clone(), noted]);
    }
}

#[test]
fn an_agent_whose_server_died_while_its_checkout_was_put_away_is_closed_and_never_started() {
    let (world, job, session) = died_in(Wish::Close, World::hold_close);
    let started = world.memory().started.len();
    // Its folder may be gone, so nothing else can be done with it now.
    for wish in [Wish::Stop, Wish::Restart] {
        let refused = ask(&world.crew, wish, &job)
            .expect_err("too late")
            .into_words();
        assert!(refused.expect("words").contains("being closed"), "{wish:?}");
    }
    world.follow();
    world.all();
    is_done(&world, Wish::Close, &job, &session);
    world.all();
    thread::sleep(2 * STOPPING);
    let memory = world.memory();
    assert_eq!(memory.started.len(), started, "it was started again");
    assert!(memory.copies.is_empty());
    assert_eq!(memory.recalled.len(), 1, "all of it had ended");
}

#[test]
fn what_is_pressed_over_an_unfinished_stop_ends_what_that_had_noted_too() {
    for wish in WISHES {
        let (world, job, session) = died_in(Wish::Stop, World::hold_end);
        ask(&world.crew, wish, &job).expect("done");
        is_done(&world, wish, &job, &session);
        let noted = format!("look 1 at {session}");
        assert_eq!(world.memory().recalled, [noted.clone(), noted]);
    }
}

#[test]
fn an_agent_with_something_unfinished_says_what_and_why() {
    for wish in WISHES {
        let (world, job, session) = died_in(wish, World::hold_end);
        world.becomes(&session, State::Working);
        world.memory().news.clear();
        let status = || world.crew.jobs(&world.worksite()).expect("jobs")[0].1;
        let fails = |why: &str| {
            let wanted = format!(
                "Its {} is not finished, and Hopper tries again every few seconds: ",
                wish.name()
            );
            until(why, || match world.state(&job) {
                AgentState::Failed { line } => {
                    (line.starts_with(&wanted) && line.contains(why)).then_some(())
                }
                _ => None,
            });
            // The page says so before the try lets go of the agent, and until then a press is refused.
            drop(world.crew.locks_of(&job).hold());
            assert_eq!(status(), Status::Unseen);
            let later = now() + 3_600_000;
            world.crew.tell_of_stopped(later).expect("look");
            assert_eq!(told_of_it(&world), Vec::<String>::new());
        };
        assert_eq!(world.state(&job), AgentState::Unknown);
        assert_eq!(status(), Status::Unseen);

        world.memory().no_wake = Some("no core".into());
        world.hears_all();
        fails("no core");
        world.memory().no_wake = None;
        world.memory().not_ended = Some("7 still runs".into());
        world.hears_all();
        fails("7 still runs");
        // The person presses it again, and it is still not over.
        world.memory().not_ended = Some("8 still runs".into());
        let refused = ask(&world.crew, wish, &job);
        let refused = refused.expect_err("not all ended").into_words();
        assert!(refused.expect("words").contains("8 still runs"));
        fails("8 still runs");
        world.hears_all();
        is_done(&world, wish, &job, &session);
    }
}

/// The page still says why the try before did not succeed.
#[test]
fn a_press_while_hopper_tries_again_is_refused_and_changes_nothing() {
    for wish in WISHES {
        let (world, job, session) = died_in(wish, World::hold_end);
        world.memory().not_ended = Some("7 still runs".into());
        world.hears_all();
        until("why", || match world.state(&job) {
            AgentState::Failed { line } => line.contains("7 still runs").then_some(()),
            _ => None,
        });
        drop(world.crew.locks_of(&job).hold());

        let go_on = world.hold_end();
        world.hears_all();
        until("the next try", || {
            world.memory().hold_end.is_none().then_some(())
        });
        for pressed in WISHES {
            let refused = ask(&world.crew, pressed, &job);
            let refused = refused.expect_err("a try is under way").into_words();
            let name = wish.name();
            let words = format!(
                "Its {name} is not finished, and Hopper is trying it again just now, so nothing was changed. Wait, or \
                 end the program that survives: Hopper then finishes the {name} by itself"
            );
            assert_eq!(refused.expect("words"), words, "{pressed:?} over {wish:?}");
        }
        let asked = world.store.agent(&job).expect("one").asked;
        assert_eq!(asked.map(|asked| asked.wish), Some(wish));
        drop(go_on);
        is_done(&world, wish, &job, &session);
    }
}

#[test]
fn what_was_refused_is_finished_by_no_later_server() {
    for wish in WISHES {
        let mut world = World::new();
        world.follow();
        world.all();
        world.floor();
        let job = world.job("kestrel");
        let session = world.opened(&job, "talk");
        world.becomes(&session, State::Idle);
        world.reaches(&job, &AgentState::Idle);
        world.memory().will_not_end = Some("the program is still there".into());
        let refused = ask(&world.crew, wish, &job);
        let refused = refused.expect_err("it runs on").into_words();
        let refused = refused.expect("words");
        assert!(
            refused.contains("still there") && !refused.contains("tries again"),
            "{refused}"
        );
        assert_eq!(world.state(&job), AgentState::Idle);

        world.restart_server();
        world.follow();
        world.all();
        thread::sleep(2 * STOPPING);
        world.reaches(&job, &AgentState::Idle);
        assert!(world.memory().sessions.contains_key(&session));
        assert_eq!(told_of_it(&world), Vec::<String>::new());
    }
}

/// The program was not ended, and the list of terminals does not answer.
#[test]
fn what_nobody_can_tell_about_is_finished_by_a_later_server() {
    for wish in WISHES {
        let mut world = World::new();
        world.floor();
        let job = world.job("kestrel");
        let session = world.opened(&job, "talk");
        world.memory().will_not_end = Some("the program is still there".into());
        world.memory().no_list = true;
        let refused = ask(&world.crew, wish, &job);
        let refused = refused.expect_err("not ended").into_words();
        assert!(refused.expect("words").contains("tries again"), "{wish:?}");
        let asked = world.store.agent(&job).expect("one").asked;
        assert_eq!(asked.map(|asked| asked.wish), Some(wish));

        world.memory().no_list = false;
        world.restart_server();
        world.follow();
        world.all();
        is_done(&world, wish, &job, &session);
    }
}

/// The server lives. The program is gone, so there is no way back, also when the list of terminals does not say so.
#[test]
fn what_may_not_have_ended_wholly_is_tried_again_until_it_has() {
    for (wish, no_list) in WISHES.into_iter().flat_map(|w| [(w, false), (w, true)]) {
        let world = World::new();
        world.follow();
        world.floor();
        let job = world.job("kestrel");
        let session = world.opened(&job, "talk");
        world.memory().not_ended = Some("7 still runs".into());
        world.memory().no_list = no_list;
        let refused = ask(&world.crew, wish, &job);
        let refused = refused.expect_err("not all ended").into_words();
        assert!(refused.expect("words").contains("7 still runs"));
        let state = world.state(&job);
        assert!(
            matches!(state, AgentState::Failed { .. }),
            "{wish:?}: {state:?}"
        );
        let asked = world.store.agent(&job).expect("one").asked;
        assert_eq!(asked.map(|asked| asked.wish), Some(wish));
        world.memory().no_list = false;
        world.all();
        is_done(&world, wish, &job, &session);
    }
}

/// Its program had ended by itself, and the core goes away in the middle of starting it again.
#[test]
fn a_restart_that_the_core_cut_off_is_carried_out_once_it_answers() {
    for by_foreman in [false, true] {
        let world = World::new();
        world.follow();
        world.all();
        world.floor();
        let job = world.job("kestrel");
        let session = world.opened(&job, "talk");
        world.becomes(&session, State::Gone(End::Exited(1)));
        until("its end", || {
            let run = world.store.agent(&job).expect("one").run;
            matches!(run, Run::Ended { .. }).then_some(())
        });
        let lead = world.store.caller_for_agent(&world.floor()).expect("one");

        let go_on = world.hold_end();
        let (crew, its) = (Arc::clone(&world.crew), job.clone());
        let pressed = thread::spawn(move || {
            if by_foreman {
                crew.reopen(&lead, &its)
            } else {
                crew.restart(&Caller::Human, &its)
            }
        });
        until("the hold", || {
            world.memory().hold_end.is_none().then_some(())
        });
        world.memory().unreachable = true;
        drop(go_on);
        let refused = pressed.join().expect("a thread");
        let refused = refused.expect_err("no core").into_words();
        assert!(
            refused
                .expect("words")
                .contains("Its Restart is not finished")
        );

        world.memory().unreachable = false;
        world.all();
        // It says that it ended until the try has had the last word.
        until("the try", || {
            let asked = world.store.agent(&job).expect("one").asked;
            asked.is_none().then_some(())
        });
        is_done(&world, Wish::Restart, &job, &session);
    }
}

#[test]
fn no_job_is_opened_under_a_foreman_that_is_being_closed() {
    let world = World::new();
    let floor = world.floor();
    world.opened(&floor, "talk");
    let go_on = world.hold_end();
    let (crew, its) = (Arc::clone(&world.crew), floor.clone());
    let closing = thread::spawn(move || crew.close(&Caller::Human, &its));
    until("the hold", || {
        world.memory().hold_end.is_none().then_some(())
    });
    let wanted = OpenJob {
        worksite: world.worksite(),
        name: "late".into(),
        level: None,
    };
    let refused = world
        .crew
        .open_job(&Caller::Human, &wanted)
        .expect_err("too late");
    assert!(
        refused
            .into_words()
            .expect("words")
            .contains("is being closed")
    );
    drop(go_on);
    closing.join().expect("a thread").expect("closed");
    let state = world.state(&floor);
    assert!(matches!(state, AgentState::Closed { .. }), "{state:?}");
}

#[test]
fn a_foreman_that_would_start_an_operator_again_hears_what_is_under_way() {
    for (wish, words) in [
        (Wish::Stop, "only they start it again"),
        (Wish::Restart, "goes on by itself"),
        (Wish::Close, "that Job is being closed"),
    ] {
        let (world, job, session) = died_in(wish, World::hold_end);
        let lead = world.store.caller_for_agent(&world.floor()).expect("one");
        let refused = world
            .crew
            .reopen(&lead, &job)
            .expect_err("refused")
            .into_words();
        assert!(refused.expect("words").contains(words), "{wish:?}");
        world.follow();
        world.all();
        is_done(&world, wish, &job, &session);
    }
}

#[test]
fn closing_takes_everything_down_and_nothing_when_the_machine_does_not_answer() {
    let world = World::new();
    world.follow();
    world.all();
    let floor = world.floor();
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let number = filed.expect("a ticket").number;
    let close = ActOnTicket {
        action: TicketAction::Close {
            reason: CloseReason::Dropped,
        },
        text: "no".into(),
        branch: None,
        pull: None,
    };
    let done = world
        .store
        .act_on_ticket(&Caller::Human, &world.worksite(), number, &close, 2);
    done.expect("close");

    assert!(
        world.crew.close(&Caller::Human, &floor).is_err(),
        "a job is open"
    );
    let floors = world.session(&floor);
    assert!(world.memory().sessions.contains_key(&floors));
    world.memory().unreachable = true;
    assert!(world.crew.close(&Caller::Human, &job).is_err());
    assert_eq!(world.memory().copies.len(), 1);
    world.memory().unreachable = false;

    let closed = world.crew.close(&Caller::Human, &job).expect("close");
    let note = AgentState::Closed {
        note: Some("removed".into()),
    };
    assert_eq!(closed.state, note);
    assert!(!world.memory().sessions.contains_key(&session));
    assert_eq!(world.memory().copies.len(), 0);
    // Late news of it, and closing it again, change nothing.
    world.news(News::One(Session {
        id: session,
        state: State::Gone(End::Killed),
        since_ms: None,
        pid: None,
    }));
    assert_eq!(
        world.crew.close(&Caller::Human, &job).expect("again").state,
        note
    );
    assert!(world.crew.restart(&Caller::Human, &job).is_err());
    world.crew.close(&Caller::Human, &floor).expect("the floor");
}

/// Closes a job while the crew looks whether its session is gone, after `news` made it look.
fn closes_during_a_look(news: impl FnOnce(&World, &SessionId)) {
    let world = World::new();
    world.follow();
    world.session(&world.floor());
    let job = world.job("kestrel");
    let session = world.session(&job);
    let go_on = world.hold_list();
    news(&world, &session);
    until("a look", || {
        world.memory().hold_list.is_none().then_some(())
    });

    let (tell, answer) = std::sync::mpsc::channel();
    let (crew, agent) = (Arc::clone(&world.crew), job.clone());
    thread::spawn(move || {
        let _ = tell.send(crew.close(&Caller::Human, &agent));
    });
    // An answer now would be a refusal, since the look still holds the agent.
    if let Ok(early) = answer.recv_timeout(Duration::from_millis(200)) {
        panic!("it did not wait for the look: {early:?}");
    }
    drop(go_on);
    let closed = answer.recv_timeout(Duration::from_secs(60));
    let closed = closed.expect("an answer").expect("closes after the look");
    assert!(matches!(closed.state, AgentState::Closed { .. }));
    assert!(!world.memory().sessions.contains_key(&session));
}

#[test]
fn a_job_closes_while_late_news_has_its_running_session_looked_for() {
    // Everything there was before the job had its session, heard only now.
    closes_during_a_look(|world, session| {
        let mut before = world.memory().sessions.clone();
        before.remove(session);
        world.news(News::All(before.into_values().collect()));
    });
}

#[test]
fn a_job_closes_while_the_end_of_its_program_is_looked_at() {
    closes_during_a_look(|world, session| world.becomes(session, State::Gone(End::Exited(3))));
}

#[test]
fn a_look_that_does_not_end_is_waited_for_only_so_long_and_nothing_is_changed() {
    let world = World::new();
    world.follow();
    world.floor();
    let job = world.job("kestrel");
    let session = world.session(&job);
    let go_on = world.hold_list();
    world.becomes(&session, State::Gone(End::Exited(3)));
    until("a look", || {
        world.memory().hold_list.is_none().then_some(())
    });

    world.memory().look_limit = Some(Duration::from_millis(50));
    let words = "nothing was changed: the terminals take too long to say whether that agent still runs. Try again in a \
                 minute";
    let closed = world.crew.close(&Caller::Human, &job);
    let restarted = world.crew.restart(&Caller::Human, &job);
    for refused in [closed, restarted] {
        let refused = refused.expect_err("the look goes on");
        assert!(format!("{refused:?}").contains("status: 503"));
        assert_eq!(refused.into_words().expect("words"), words);
    }
    let record = world.store.agent(&job).expect("an agent");
    assert_eq!(session_of(&record), Some(&session));
    assert!(world.memory().sessions.contains_key(&session));
    assert_eq!(world.memory().copies.len(), 1);

    world.memory().look_limit = None;
    drop(go_on);
    world.crew.close(&Caller::Human, &job).expect("closes");
}

#[test]
fn an_agent_whose_start_is_not_over_is_not_closed() {
    let world = World::new();
    let go_on = world.hold_start();
    let floor = world.floor();
    until("a start", || {
        world.memory().hold_start.is_none().then_some(())
    });
    let refused = world.crew.close(&Caller::Human, &floor);
    let refused = refused.expect_err("it is being started").into_words();
    let words = "that agent is just being started, stopped or closed: try again shortly";
    assert_eq!(refused.expect("words"), words);
    drop(go_on);
    world.session(&floor);
    world.crew.close(&Caller::Human, &floor).expect("closes");
}

#[test]
fn an_engine_that_never_calls_is_starting_for_as_long_as_its_program_runs() {
    let world = World::new();
    let floor = world.floor();
    let session = world.session(&floor);
    world.follow();
    let question = State::Blocked {
        on: Wait::Question,
        line: "Import?".into(),
    };
    world.all();
    world.becomes(&session, question);
    world.reaches(
        &floor,
        &AgentState::Blocked {
            on: WaitsFor::Question,
            line: "Import?".into(),
        },
    );
    world.becomes(&session, State::Idle);
    world.reaches(&floor, &AgentState::Starting { line: None });
    let much_later = now() + 86_400_000;
    world.crew.tell_of_stopped(much_later).expect("look");
    let shown = world.crew.agent(&floor).expect("an agent");
    assert_eq!(shown.state, AgentState::Starting { line: None });
    assert!(shown.since.is_some(), "it says since when");
    assert_eq!(world.session(&floor), session);

    // Only the end of its program ends it.
    world.becomes(&session, State::Gone(End::Exited(0)));
    assert!(world.ended(&floor).contains("ended by itself"));
}

#[test]
fn jobs_are_told_in_the_words_of_the_terminals_and_not_when_nobody_can_see_them() {
    let world = World::new();
    world.follow();
    world.all();
    world.floor();
    let status = |job: &AgentId| {
        let jobs = world.crew.jobs(&world.worksite()).expect("jobs");
        assert_eq!(jobs.len(), 2, "a job is there until it is closed");
        let found = jobs.into_iter().find(|(agent, _)| id(agent) == *job);
        found.expect("the job").1
    };
    let reaches = |job: &AgentId, wanted: Status| {
        until(wanted.as_str(), || (status(job) == wanted).then_some(()));
    };
    let other = world.job("heron");
    world.opened(&other, "other");
    let job = world.job("kestrel");
    assert_eq!(status(&job), Status::Starting);
    let session = world.opened(&job, "talk");
    let line = String::new;
    let blocked = State::Blocked {
        on: Wait::Permission,
        line: line(),
    };
    for (state, wanted) in [
        (State::Working, Status::Working),
        (State::Done, Status::Idle),
        (blocked, Status::Blocked),
        (State::Error { line: line() }, Status::Error),
        (State::Idle, Status::Idle),
    ] {
        world.becomes(&session, state);
        reaches(&job, wanted);
    }
    world.memory().no_wake = Some("no core".into());
    world.news(News::Lost);
    reaches(&job, Status::Unseen);
    world.memory().no_wake = None;
    world.all();
    reaches(&job, Status::Idle);
    world.becomes(&session, State::Gone(End::Exited(0)));
    reaches(&job, Status::Ended);
    world.crew.restart(&Caller::Human, &job).expect("restart");
    world.session(&job);
    world.crew.stop(&Caller::Human, &job).expect("stop");
    reaches(&job, Status::Stopped);
}

#[test]
fn an_agent_that_stopped_with_open_work_waits_for_the_person() {
    let world = World::new();
    world.follow();
    world.all();
    world.floor();
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    let operator = world.store.caller_for_agent(&job).expect("a caller");
    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let ticket = filed.expect("a ticket");
    let act = |who: &Caller, action| {
        let act = ActOnTicket {
            action,
            text: "x".into(),
            branch: None,
            pull: None,
        };
        let done = world
            .store
            .act_on_ticket(who, &world.worksite(), ticket.number, &act, 2);
        done.expect("act");
    };
    let waiting = || {
        let found = world.crew.waiting().expect("read");
        found.agents.iter().map(id).collect::<Vec<_>>()
    };
    world.becomes(&session, State::Done);
    world.reaches(&job, &AgentState::Done);
    assert_eq!(waiting(), [], "it holds nothing");
    act(&Caller::Human, TicketAction::Promote { rank: None });
    act(&operator, TicketAction::Claim);
    assert_eq!(waiting(), std::slice::from_ref(&job));
    world.becomes(&session, State::Working);
    world.reaches(&job, &AgentState::Working);
    assert_eq!(waiting(), []);
    let failed = State::Error {
        line: "limit".into(),
    };
    world.becomes(&session, failed);
    until("the failure", || (waiting() == [job.clone()]).then_some(()));
}

#[test]
fn a_transcript_goes_on_where_it_was_until_the_conversation_is_another() {
    let world = World::new();
    let floor = world.floor();
    let read = |from: Option<&str>| world.crew.transcript(&floor, from).expect("read");
    assert!(read(None).entries.is_empty());
    // An engine may write nothing down before the first turn.
    let session = world.opened(&floor, "unwritten");
    let nothing = read(None);
    assert_eq!((nothing.entries.len(), nothing.fresh), (0, true));
    world.store.open_session(&session, "talk", 8).expect("move");
    let first = read(Some(&nothing.next));
    assert_eq!((first.entries.len(), first.fresh), (2, true));
    let next = read(Some(&first.next));
    assert_eq!((next.entries.len(), next.fresh), (0, false));
    for bad in ["", "x", "x.1", "-.-"] {
        assert!(read(Some(bad)).fresh);
    }
    world
        .store
        .open_session(&session, "other", 9)
        .expect("move");
    let other = read(Some(&next.next));
    assert_eq!((other.entries.len(), other.fresh), (2, true));

    world.crew.press(&floor, Key::Escape).expect("press");
    assert_eq!(world.memory().pressed, [Key::Escape]);
}

#[test]
fn a_foreman_hears_once_of_an_operator_that_does_not_go_on() {
    let world = World::new();
    world.follow();
    world.all();
    let floor = world.floor();
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    let operator = world.store.caller_for_agent(&job).expect("a caller");
    let line = world.store.agent(&floor).expect("it").conversation_id;
    let heard = || -> Vec<String> {
        let page = world.store.posts(&Caller::Human, line, None, None);
        page.expect("posts")
            .posts
            .into_iter()
            .map(|p| p.text)
            .collect()
    };
    // No state here has a time, so each counts as old.
    let look = || world.crew.tell_of_stopped(now()).expect("look");
    let rests = |state: State, seen: &AgentState| {
        world.becomes(&session, state);
        world.reaches(&job, seen);
        look();
        look();
    };
    rests(State::Done, &AgentState::Done);
    assert!(heard().is_empty(), "it has nothing to do");

    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let number = filed.expect("a ticket").number;
    let act = |who: &Caller, action| {
        let act = ActOnTicket {
            action,
            text: "x".into(),
            branch: None,
            pull: None,
        };
        let done = world
            .store
            .act_on_ticket(who, &world.worksite(), number, &act, 2);
        done.expect("act");
    };
    act(&Caller::Human, TicketAction::Promote { rank: None });
    act(&operator, TicketAction::Claim);
    look();
    look();
    assert_eq!(heard().len(), 1);
    assert!(heard()[0].contains("kestrel has ended its turn"));

    // After another turn it is news again, unless the ticket was blocked with a reason.
    rests(State::Working, &AgentState::Working);
    rests(State::Done, &AgentState::Done);
    assert_eq!(heard().len(), 2);
    rests(State::Working, &AgentState::Working);
    act(&operator, TicketAction::Block);
    rests(State::Done, &AgentState::Done);
    assert_eq!(heard().len(), 2);

    let failed = State::Error {
        line: "limit".into(),
    };
    let seen = AgentState::Failed {
        line: "limit".into(),
    };
    rests(failed, &seen);
    assert!(heard()[2].contains(r#"failed: "limit"."#));
    let blocked = State::Blocked {
        on: Wait::Permission,
        line: "Allow?".into(),
    };
    let seen = AgentState::Blocked {
        on: WaitsFor::Permission,
        line: "Allow?".into(),
    };
    rests(blocked, &seen);
    assert!(heard()[3].contains(r#"waits for an answer: "Allow?"."#));
    world.becomes(&session, State::Gone(End::Killed));
    world.ended(&job);
    look();
    let all = heard();
    assert_eq!(all.len(), 5);
    assert!(all[4].contains("start it again with reopen_job"), "{all:?}");
}

#[test]
fn a_job_with_open_work_is_closed_at_the_second_call() {
    let world = World::new();
    world.floor();
    let job = world.job("kestrel");
    world.session(&job);
    let check = || world.crew.check_wrapped_up(&job);
    let said = |result: Result<(), ApiError>| result.unwrap_err().into_words().expect("words");
    // On this machine every working copy has a file that is not committed.
    let first = said(check());
    assert!(
        first.contains("1 of its files are not committed"),
        "{first}"
    );
    assert!(first.contains("Call close_job again"), "{first}");
    assert!(check().is_ok());

    // What came since then is said once too.
    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let number = filed.expect("a ticket").number;
    let operator = world.store.caller_for_agent(&job).expect("a caller");
    for (who, action) in [
        (&Caller::Human, TicketAction::Promote { rank: None }),
        (&operator, TicketAction::Claim),
    ] {
        let act = ActOnTicket {
            action,
            text: "x".into(),
            branch: None,
            pull: None,
        };
        let done = world
            .store
            .act_on_ticket(who, &world.worksite(), number, &act, 2);
        done.expect("act");
    }
    assert!(said(check()).contains("it holds ticket #1"));
    assert!(check().is_ok());
}

#[test]
fn a_foremans_checkout_is_brought_up_to_date_between_its_turns() {
    let world = World::new();
    world.follow();
    let floor = world.floor();
    let session = world.opened(&floor, "talk");
    world.all();
    let line = world.store.agent(&floor).expect("it").conversation_id;
    let told = || {
        let page = world.store.posts(&Caller::Human, line, None, None);
        page.expect("posts").posts.len()
    };
    let is = |state: State, seen: &AgentState| {
        world.becomes(&session, state);
        world.reaches(&floor, seen);
    };
    let look = |at: i64| world.crew.refresh_floors(at).expect("look");
    let looked = |times: usize| {
        until("a look", || {
            (world.memory().refreshed.len() == times).then_some(())
        });
    };

    // The server looks by itself as well, by the real time.
    let start = now();
    is(State::Working, &AgentState::Working);
    look(start);
    assert!(world.memory().refreshed.is_empty(), "not in a turn");

    is(State::Done, &AgentState::Done);
    look(start);
    looked(1);
    look(start + 1);
    assert_eq!(told(), 0);

    world.memory().left_behind = Some(LeftBehind {
        by: 2,
        because: Unsaved::Commits,
    });
    look(start + LOOK_EVERY_MS);
    looked(2);
    until("a word", || (told() == 1).then_some(()));
    look(start + 2 * LOOK_EVERY_MS);
    looked(3);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(told(), 1, "it is told once");
    assert_eq!(world.memory().refreshed, [true; 3]);
}

/// The words in an agent's direct line.
fn told(world: &World, agent: &AgentId) -> Vec<String> {
    let line = world.store.agent(agent).expect("it").conversation_id;
    let page = world.store.posts(&Caller::Human, line, None, None);
    let posts = page.expect("posts").posts;
    posts.into_iter().map(|p| p.text).collect()
}

#[test]
fn a_foreman_is_told_once_of_each_new_default_branch_whoever_started() {
    let mut world = World::new();
    let floor = world.floor();
    world.opened(&floor, "boss");
    let moved = |from: &str, to: &str| OtherDefault {
        remote: "origin".into(),
        from: from.into(),
        to: to.into(),
    };
    let words = moved("main", "develop").told_foreman();
    for (name, to, restarts_server, times) in [
        ("kestrel", "develop", false, 1),
        ("swift", "develop", false, 1),
        ("heron", "develop", true, 1),
        ("wren", "trunk", false, 2),
    ] {
        if restarts_server {
            world.restart_server();
        }
        world.memory().found = Some(Finding::OtherDefault(moved("main", to)));
        let job = world.job(name);
        world.opened(&job, name);
        assert_eq!(told(&world, &floor), vec![words.as_str(); times], "{name}");
        assert_eq!(told(&world, &job), [""; 0], "{name}");
        let unread = world.store.unread(&floor).expect("unread");
        assert_eq!(unread, vec![Told::Message; times], "{name}");
    }
}

#[test]
fn a_foreman_that_starts_itself_is_told_of_another_default_branch() {
    let world = World::new();
    let other = OtherDefault {
        remote: "origin".into(),
        from: "main".into(),
        to: "develop".into(),
    };
    world.memory().found = Some(Finding::OtherDefault(other.clone()));
    let floor = world.floor();
    world.opened(&floor, "boss");
    let job = world.job("kestrel");
    world.opened(&job, "talk");
    assert_eq!(told(&world, &floor), [other.told_foreman()]);
}

#[test]
fn agents_that_start_while_the_remote_is_away_run_and_are_told_once() {
    let mut world = World::new();
    let unreached = Unreached {
        remote: "origin".into(),
        why: "fatal: no route".into(),
        from: Known::Fetched,
    };
    world.memory().found = Some(Finding::Unreached(unreached.clone()));
    let (floor, job) = (world.floor(), world.job("kestrel"));
    for restarts_server in [false, true] {
        if restarts_server {
            world.restart_server();
        }
        for (agent, words) in [
            (&floor, unreached.told_foreman()),
            (&job, unreached.told_operator()),
        ] {
            world.opened(agent, "talk");
            assert_eq!(told(&world, agent), [words]);
            let again = world.crew.restart(&Caller::Human, agent);
            again.expect("restart");
            world.session(agent);
        }
    }
    world.memory().found = None;
    let later = world.job("swift");
    world.opened(&later, "talk");
    assert_eq!(told(&world, &later), [""; 0]);
}

#[test]
fn a_foreman_whose_set_up_went_wrong_starts_and_is_told_once() {
    let world = World::new();
    let failed = SetupFailed {
        why: "the command failed (exit 3): no packages".into(),
        runs_again: false,
    };
    world.memory().setup_fails = Some(failed.clone());
    world.memory().setup_leaves_files = true;
    let floor = world.floor();
    world.opened(&floor, "talk");
    let told = || -> Vec<String> {
        let line = world.store.agent(&floor).expect("it").conversation_id;
        let page = world.store.posts(&Caller::Human, line, None, None);
        let posts = page.expect("posts").posts;
        posts.into_iter().map(|post| post.text).collect()
    };
    let words = [failed.told_foreman(), SETUP_LEFT_FILES.to_owned()];
    assert_eq!(told(), words);
    world.crew.restart(&Caller::Human, &floor).expect("restart");
    world.session(&floor);
    assert_eq!(told(), words);

    world.job("kestrel");
    let job = world.job("swift");
    world.opened(&job, "talk");
    let mut copied = world.memory().copied_for.clone();
    copied.sort();
    assert_eq!(copied, ["kestrel", "swift"]);
}

#[test]
fn a_start_that_waits_for_the_set_up_command_says_so_until_the_command_ends() {
    let world = World::new();
    let line = Some(SETTING_UP_LINE.to_owned());
    let waits = AgentState::Starting { line };
    let changes = Arc::new(AtomicUsize::new(0));
    world.store.on_change({
        let changes = Arc::clone(&changes);
        move || {
            changes.fetch_add(1, Ordering::SeqCst);
        }
    });
    for job in [None, Some("kestrel")] {
        let go_on = world.hold_setup();
        let agent = job.map_or_else(|| world.floor(), |name| world.job(name));
        world.reaches(&agent, &waits);
        let before = changes.load(Ordering::SeqCst);
        drop(go_on);
        world.session(&agent);
        assert_eq!(world.state(&agent), AgentState::Starting { line: None });
        // Open pages hear that the command ended.
        assert!(changes.load(Ordering::SeqCst) > before);
    }
}

#[test]
fn what_a_foreman_leaves_lying_comes_back_to_it_when_it_is_at_rest() {
    let world = World::new();
    world.follow();
    world.all();
    let floor = world.floor();
    let boss = world.opened(&floor, "boss");
    let job = world.job("kestrel");
    let session = world.opened(&job, "talk");
    let operator = world.store.caller_for_agent(&job).expect("a caller");
    let over = world.store.caller_for_agent(&floor).expect("a caller");
    let line = world.store.agent(&floor).expect("it").conversation_id;
    let reminders = || -> Vec<String> {
        let page = world.store.posts(&Caller::Human, line, None, None);
        let said = page.expect("posts").posts.into_iter().map(|p| p.text);
        said.filter(|text| text.starts_with("This still waits"))
            .collect()
    };
    let start = now();
    let look = |minutes: i64| {
        let at = start + minutes * 60_000 + 30_000;
        world.crew.remind_foremen(at).expect("look");
        reminders().len()
    };
    let ticket = FileTicket {
        worksite: world.worksite(),
        title: "Work".into(),
        body: "Do it.".into(),
        parent: None,
        waits_for: vec![],
        labels: vec![],
        key: None,
    };
    let filed = world.store.file_ticket(&Caller::Human, &ticket, 0, 1);
    let ticket = filed.expect("a ticket");
    for (who, action) in [
        (&Caller::Human, TicketAction::Promote { rank: None }),
        (&operator, TicketAction::Claim),
    ] {
        let act = ActOnTicket {
            action,
            text: "x".into(),
            branch: None,
            pull: None,
        };
        let done = world
            .store
            .act_on_ticket(who, &world.worksite(), ticket.number, &act, 2);
        done.expect("act");
    }
    world.becomes(&boss, State::Working);
    world.reaches(&floor, &AgentState::Working);
    world.becomes(&session, State::Working);
    world.reaches(&job, &AgentState::Working);
    assert_eq!((look(0), look(60)), (0, 0), "nothing waits for it");

    // An operator asks to change its blueprint, which holds it, and asks something in its ticket.
    let step = NewStep {
        kind: StepKind::Build,
        goal: "add".into(),
        criteria: vec!["it adds".into()],
    };
    let blueprint = (&["sums".to_owned()][..], &[ticket.number][..], &[step][..]);
    world
        .store
        .file_blueprint(&operator, blueprint, ("tree", "base"), 3)
        .expect("a blueprint");
    let change = Change {
        reason: "wrong".into(),
        goals: Some(vec!["products".into()]),
        ..Change::default()
    };
    let blueprint = world.store.change_blueprint(&operator, &change, 4);
    let blueprint = blueprint.expect("a held blueprint");
    let say = |text: &str| WritePost {
        text: text.into(),
        key: None,
        mentions: vec![],
        attachments: vec![],
    };
    let found = world
        .store
        .ticket(&Caller::Human, &world.worksite(), ticket.number);
    let there = found.expect("it").ticket.conversation_id;
    world
        .store
        .write_post(&operator, there, &say("Which?"), 5)
        .expect("a question");
    assert_eq!((look(61), look(75)), (0, 0), "it works on something");
    world.becomes(&boss, State::Idle);
    world.reaches(&floor, &AgentState::Idle);
    assert_eq!((look(76), look(77)), (1, 1));
    let said = reminders().remove(0);
    assert!(said.contains("blueprint of kestrel is held"), "{said}");

    // What it dealt with is gone from the list. The question still waits, and shows by the turn that has ended.
    let Stage::Held { hold, .. } = blueprint.blueprint.stage else {
        panic!("not held");
    };
    let agrees = ActOnBlueprint::Approve {
        hold,
        text: "yes".into(),
    };
    world
        .store
        .act_on_blueprint(
            &over,
            blueprint.id,
            &agrees,
            "tree",
            hopper_store::Told::ByPost,
            7,
        )
        .expect("approve");
    world.becomes(&session, State::Done);
    world.reaches(&job, &AgentState::Done);
    assert_eq!((look(100), look(109), look(110)), (1, 1, 2));
    let said = reminders().remove(1);
    assert!(
        said.contains("kestrel has ended its turn") && said.contains("answer there what it asked")
    );
    assert!(!said.contains("held"), "{said}");
    let answer = world.store.write_post(&over, there, &say("This."), 6);
    answer.expect("answer");
    world.becomes(&session, State::Working);
    world.reaches(&job, &AgentState::Working);
    assert_eq!((look(111), look(190)), (2, 2), "it goes on");

    world.becomes(&session, State::Gone(End::Killed));
    world.ended(&job);
    assert_eq!((look(200), look(209), look(210)), (2, 2, 3));
    let said = reminders().remove(2);
    assert!(said.contains("Operator of kestrel does not run"), "{said}");
    world.crew.reopen(&over, &job).expect("reopen");
    assert_eq!((look(211), look(400)), (3, 3), "it runs again");
}
