//! The terminals module against a real `herdr-core`, one of its own and never the one that is running.
//!
//! Skipped where the core is not installed. `HOPPER_REQUIRE_CORE=1` makes that a failure instead.

#[allow(dead_code, reason = "no test here has a server")]
#[path = "../rig/src/apart.rs"]
mod apart;
#[path = "../rig/src/keeper.rs"]
mod keeper;
#[path = "../rig/src/search.rs"]
mod search;

use apart::Apart;
use hopper_domain::SessionId;
use hopper_host::run::{CommandOutput, CommandRunner, RunOptions};
use hopper_host::terminals::{
    End, Key, News, Session, Start, State, TerminalError, Terminals, Wait, Watch, carries_of,
    core_socket,
};
use keeper::Keeper;
use search::files_with;
use std::path::PathBuf;
use std::time::{Duration, Instant};

struct Core {
    folder: PathBuf,
    env: Apart,
    keeper: Keeper,
}

impl Core {
    fn start(name: &str) -> Option<Self> {
        if !apart::has_core_program() {
            let required = std::env::var_os("HOPPER_REQUIRE_CORE").is_some();
            assert!(
                !required,
                "HOPPER_REQUIRE_CORE is set and there is no herdr-core"
            );
            eprintln!("skipped: herdr-core is not installed");
            return None;
        }
        // Short, because a socket's path may have 103 bytes on macOS.
        let folder = std::env::temp_dir().join(format!("{name}{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        // No test here has a server.
        let env = Apart::new(&[&folder], &folder.join("hopper"), &[]);
        let env = env.with(&[("FROM_THE_CORE", "1")]);
        let keeper = Keeper::start(&env, &[&folder], &[]);
        Some(Self {
            folder,
            env,
            keeper,
        })
    }

    fn server(&self, what: &str) {
        let out = self
            .env
            .command("herdr-core")
            .args(["server", what])
            .output()
            .unwrap();
        assert!(out.status.success(), "server {what}: {out:?}");
    }

    fn pid(&self) -> u64 {
        let mut asks = self.env.command("herdr-core");
        let out = asks.args(["server", "status", "--json"]).output().unwrap();
        let status: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        status["pid"].as_u64().unwrap()
    }

    fn terminals(&self, owner: &str) -> Terminals {
        let socket = core_socket(|name| self.env.vars().get(name).map(Into::into)).unwrap();
        let hold = env!("CARGO_BIN_EXE_hopper-hold").to_owned();
        Terminals::new(socket, owner, vec![hold])
    }

    fn run(&self, terminals: &Terminals, id: &SessionId, script: &str) {
        self.run_with(terminals, id, script, &[]);
    }

    fn run_with(&self, terminals: &Terminals, id: &SessionId, script: &str, more: &[(&str, &str)]) {
        let env = [("PATH", "/usr/bin:/bin")];
        let env = env.iter().chain(more);
        let env = env.map(|(k, v)| ((*k).into(), (*v).into())).collect();
        let program = ["/bin/sh".into(), "-c".into(), script.into()];
        let start = Start {
            name: "job-swift",
            session: id,
            program: &program,
            cwd: &self.folder,
            env: &env,
            mark: "0000000000000000",
        };
        terminals.start(&start).unwrap();
        assert_eq!(terminals.start(&start), Err(TerminalError::AlreadyStarted));
    }
}

/// Runs a command as this core's person, and never as the one who runs the tests: that would be about their core.
impl CommandRunner for Core {
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        let mut command = self.env.command(program);
        for (name, value) in options.env {
            command.env(name, value);
        }
        let out = command.args(args).output().unwrap();
        CommandOutput {
            code: out.status.code().unwrap(),
            stdout: String::from_utf8(out.stdout).unwrap(),
            stderr: String::from_utf8(out.stderr).unwrap(),
        }
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        let stopped = self.keeper.finish();
        if !std::thread::panicking() {
            assert!(stopped, "the core did not stop");
        }
    }
}

/// The news up to the one that `wanted` picks.
fn until<T>(watch: &Watch, mut wanted: impl FnMut(&News) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    let mut seen = Vec::new();
    while Instant::now() < end {
        if let Some(news) = watch.next(Duration::from_millis(200)) {
            if let Some(found) = wanted(&news) {
                return found;
            }
            seen.push(news);
        }
    }
    panic!("it never came. Instead: {seen:#?}");
}

fn reaches(watch: &Watch, id: &SessionId, state: &State) {
    until(watch, |news| match news {
        News::One(session) if session.id == *id && session.state == *state => Some(()),
        _ => None,
    });
}

fn shows(terminals: &Terminals, id: &SessionId, text: &str) -> String {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let screen = terminals.screen(id).unwrap();
        if screen.contains(text) {
            return screen;
        }
        assert!(Instant::now() < end, "{text:?} never showed:\n{screen}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

const SAY: &str = r#"say() { printf '\033]7501;app=x:state=%s\007' "$1"; }; "#;

#[test]
fn sessions_live_report_and_end_in_a_real_core() {
    let Some(core) = Core::start("bc") else {
        return;
    };
    let terminals = core.terminals("one");
    let watch = terminals.watch();
    assert_eq!(until(&watch, |news| Some(news.clone())), News::All(vec![]));

    // It says what it does, waits for Enter, and says that it came.
    let talks = SessionId::mint(1);
    let script =
        format!("{SAY} say working; read line; echo \"read=[$line]\"; say done; read more");
    core.run(&terminals, &talks, &script);
    // The watch names the program that holds it, and that tells what the session was started with.
    let pid = until(&watch, |news| match news {
        News::One(seen) if seen.id == talks && seen.state == State::Working => seen.pid,
        _ => None,
    });
    let carries = carries_of(pid, std::path::Path::new("/unpacked")).expect("it runs");
    assert_eq!(carries.mark.as_deref(), Some("0000000000000000"));
    terminals.press(&talks, Key::Enter).unwrap();
    reaches(&watch, &talks, &State::Done);
    shows(&terminals, &talks, "read=[]");
    terminals.press(&talks, Key::Enter).unwrap();
    reaches(&watch, &talks, &State::Gone(End::Exited(0)));
    assert_eq!(
        terminals.press(&talks, Key::Enter),
        Err(TerminalError::HasEnded)
    );
    shows(&terminals, &talks, "read=[]");

    // Nothing in a session can ask a person anything, and the core's own environment stays out.
    let asks = SessionId::mint(2);
    core.run(
        &terminals,
        &asks,
        "(read x </dev/tty) 2>&1; echo \"asked=$? env=$FROM_THE_CORE.\"; exit 3",
    );
    reaches(&watch, &asks, &State::Gone(End::Exited(3)));
    let screen = shows(&terminals, &asks, "env=.");
    assert!(!screen.contains("asked=0"), "{screen}");

    // A blocked engine says what it waits for.
    let waits = SessionId::mint(3);
    let blocked =
        r"printf '\033]7501;app=x:state=blocked:kind=question:msg=V2hpY2ggb25lPw==\007'; read x";
    core.run(&terminals, &waits, blocked);
    let (on, line) = until(&watch, |news| match news {
        News::One(Session {
            state: State::Blocked { on, line },
            ..
        }) => Some((*on, line.clone())),
        _ => None,
    });
    assert_eq!(on, Wait::Question);
    assert_eq!(line, "Which one?");
    // A person answers it with keys.
    terminals.press(&waits, Key::Down).unwrap();
    terminals.end(&waits).unwrap();
    reaches(&watch, &waits, &State::Gone(End::Killed));
    terminals.end(&waits).unwrap();
    assert_eq!(terminals.screen(&waits), Err(TerminalError::NoSuchSession));
}

/// Whether a program runs. One that is dead and that nobody has waited for does not.
fn runs(pid: &str) -> bool {
    // The pid as well, because macOS can leave the state of a running program blank.
    let out = std::process::Command::new("ps")
        .args(["-o", "pid=,stat=", "-p", pid])
        .output();
    let line = String::from_utf8(out.unwrap().stdout).unwrap();
    let mut words = line.split_whitespace();
    words.next().is_some() && !words.next().is_some_and(|stat| stat.starts_with('Z'))
}

/// The id that a program wrote into this file.
fn said_in(core: &Core, name: &str) -> String {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let said = std::fs::read_to_string(core.folder.join(name)).unwrap_or_default();
        if said.ends_with('\n') {
            return said.trim().to_owned();
        }
        assert!(Instant::now() < end, "{name} never said who it is");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The server that noted it died before it ended anything, and the program went on meanwhile.
#[test]
fn a_session_that_was_noted_ends_with_what_its_program_started_since() {
    let Some(core) = Core::start("bn") else {
        return;
    };
    let session = SessionId::mint(1);
    // It ends by itself after a minute.
    let late = "perl -MPOSIX -e 'POSIX::setsid(); $SIG{$_} = \"IGNORE\" for qw(HUP INT TERM); \
                open F, \">late\"; print F \"$$\\n\"; close F; sleep 60'";
    let script = format!("echo $$ > top; while [ ! -e go ]; do sleep 0.1; done; {late} & wait");
    let first = core.terminals("one");
    core.run(&first, &session, &script);
    let top = said_in(&core, "top");
    let noted = first.note(&session).unwrap();
    drop(first);
    std::fs::write(core.folder.join("go"), "").unwrap();
    let late = said_in(&core, "late");

    core.terminals("one").end_noted(&session, &noted).unwrap();
    assert!(!runs(&top));
    assert!(!runs(&late), "what it started after the note runs on");
}

#[test]
fn a_session_ends_with_all_that_runs_below_its_program() {
    let Some(core) = Core::start("bh") else {
        return;
    };
    let terminals = core.terminals("one");
    let [ended, beside] = [1, 2].map(SessionId::mint);
    // Each ends by itself after a minute. `set -m` gives a command a group of its own.
    let own =
        "perl -MPOSIX -e 'POSIX::setsid(); open F, \">own\"; print F \"$$\\n\"; close F; sleep 60'";
    let deaf =
        "sh -c 'trap \"\" HUP TERM; echo $$ > deaf; for i in 1 2 3 4 5 6; do sleep 10; done'";
    // Nobody who runs has started this one, and it is in the session still.
    let orphan = deaf.replace("deaf", "orphan");
    let script = format!("set -m; {own} & {deaf} & ({orphan} &); echo $$ > top; wait");
    core.run(&terminals, &ended, &script);
    let start = Start {
        name: "job-heron",
        session: &beside,
        program: &["/bin/sh", "-c", "echo $$ > beside; sleep 60; true"].map(Into::into),
        cwd: &core.folder,
        env: &[("PATH".into(), "/usr/bin:/bin".into())].into(),
        mark: "0000000000000000",
    };
    terminals.start(&start).unwrap();
    let pid = |name: &str| said_in(&core, name);
    let below = ["top", "own", "deaf", "orphan"].map(pid);
    let other = pid("beside");
    assert!(below.iter().all(|pid| runs(pid)));

    terminals.end(&ended).unwrap();
    let left: Vec<_> = below.iter().filter(|pid| runs(pid)).collect();
    assert!(left.is_empty(), "of {below:?} there are still {left:?}");
    assert!(runs(&other), "a program beside it was ended too");
    terminals.end(&ended).unwrap();
    terminals.end(&beside).unwrap();
}

#[test]
fn sessions_outlive_the_server_and_a_restart_of_the_core() {
    let Some(core) = Core::start("bd") else {
        return;
    };
    let ids: Vec<SessionId> = (1..=5).map(SessionId::mint).collect();
    let script = format!("{SAY} say idle; while :; do sleep 0.2; done");
    std::thread::scope(|scope| {
        for id in &ids {
            scope.spawn(|| core.run(&core.terminals("one"), id, &script));
        }
    });
    let stranger = SessionId::mint(6);
    core.run(&core.terminals("two"), &stranger, &script);

    // A server that has just started knows nothing but its name, and finds all of its own.
    let terminals = core.terminals("one");
    let found = |sessions: &[Session]| {
        let mut found: Vec<SessionId> = sessions.iter().map(|s| s.id.clone()).collect();
        found.sort();
        found
    };
    assert_eq!(found(&terminals.list().unwrap()), ids);
    terminals.end(&stranger).unwrap();
    assert_eq!(core.terminals("two").list().unwrap().len(), 1);

    let watch = terminals.watch();
    until(&watch, |news| matches!(news, News::All(_)).then_some(()));
    core.server("restart");
    until(&watch, |news| (*news == News::Lost).then_some(()));
    let again = until(&watch, |news| match news {
        News::All(all) => Some(all.clone()),
        _ => None,
    });
    assert_eq!(found(&again), ids);
    assert!(
        again.iter().all(|s| !matches!(s.state, State::Gone(_))),
        "{again:?}"
    );

    std::thread::scope(|scope| {
        for id in &ids {
            scope.spawn(|| terminals.end(id).unwrap());
        }
    });
    assert_eq!(terminals.list(), Ok(vec![]));
}

#[test]
fn a_core_is_started_once_and_one_that_runs_is_left_alone() {
    let Some(core) = Core::start("w") else {
        return;
    };
    let terminals = core.terminals("us");
    let wake = || terminals.wake(&core, || Ok(vec![("THEIRS".into(), "1".into())]));
    let pid = || core.pid();
    let first = pid();
    let id = SessionId::parse("run_00000000000000aa").unwrap();
    Core::run(&core, &terminals, &id, "echo here; sleep 100");
    shows(&terminals, &id, "here");
    wake().unwrap();
    assert_eq!(pid(), first);
    shows(&terminals, &id, "here");
    terminals.end(&id).unwrap();

    core.server("stop");
    assert_eq!(terminals.list(), Err(TerminalError::NoCore));
    let watch = terminals.watch();
    until(&watch, |news| (*news == News::Lost).then_some(()));
    std::thread::scope(|scope| {
        let all: Vec<_> = (0..4).map(|_| scope.spawn(wake)).collect();
        for one in all {
            one.join().unwrap().unwrap();
        }
    });
    until(&watch, |news| matches!(news, News::All(_)).then_some(()));
    let second = pid();
    assert_ne!(second, first);
    wake().unwrap();
    assert_eq!(pid(), second);
}

#[test]
fn the_core_writes_nothing_of_a_sessions_environment_down() {
    let Some(core) = Core::start("be") else {
        return;
    };
    const VALUE: &str = "made-up-value-5d1c";
    let terminals = core.terminals("one");
    let state = PathBuf::from(&core.env.vars()["XDG_STATE_HOME"]);
    let stays_out = |when: &str| {
        let found = files_with(&state, &[VALUE]);
        assert_eq!(found, Vec::<PathBuf>::new(), "{when}");
    };
    // Neither the command nor the screen may hold the value as it is, since the core keeps both.
    let script = format!(
        "[ \"$SECRET\" = {} ] && echo has it; sleep 100",
        VALUE.replace('5', "'5'")
    );
    let run = |id: &SessionId| {
        core.run_with(&terminals, id, &script, &[("SECRET", VALUE)]);
        shows(&terminals, id, "has it");
    };
    let [first, second] = [1, 2].map(SessionId::mint);
    run(&first);
    // The search looks where the core writes such things.
    assert!(!files_with(&state, &["HOPPER_ENV_FROM"]).is_empty());
    stays_out("while it runs");
    core.server("restart");
    shows(&terminals, &first, "has it");
    stays_out("after a restart of the core");

    let killed = core
        .env
        .command("/bin/kill")
        .args(["-9", &core.pid().to_string()])
        .output();
    assert!(killed.unwrap().status.success());
    stays_out("after the core was killed");
    core.server("start");
    shows(&terminals, &first, "has it");
    terminals.end(&first).unwrap();
    stays_out("after it was closed");

    run(&second);
    core.server("stop");
    stays_out("after the core stopped under it");
}
