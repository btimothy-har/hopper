use super::standin::Standin;
use super::*;
use crate::run::{CommandOutput, CommandRunner, RunOptions};
use std::os::unix::process::CommandExt;
use std::sync::Mutex;
use std::time::Instant;

const A: &str = "run_000000000000000a";
const B: &str = "run_000000000000000b";

fn id(raw: &str) -> SessionId {
    SessionId::parse(raw).unwrap()
}

fn start(terminals: &Terminals, session: &str) -> Result<(), TerminalError> {
    let env = BTreeMap::from([("PATH".into(), "/bin".into()), ("X".into(), "1".into())]);
    terminals.start(&Start {
        name: "job-swift",
        session: &id(session),
        program: &["engine".into(), "--fast".into()],
        cwd: Path::new("/work"),
        env: &env,
        mark: "0000000000000000",
    })
}

fn next(watch: &Watch) -> News {
    watch.next(Duration::from_secs(5)).expect("there is news")
}

fn no_news(watch: &Watch) {
    assert_eq!(watch.next(Duration::from_millis(60)), None);
}

fn is(session: &str, state: State, since_ms: Option<u64>) -> Session {
    Session {
        id: id(session),
        state,
        since_ms,
        pid: None,
    }
}

#[test]
fn a_start_goes_through_the_launcher_and_carries_the_session() {
    let core = Standin::start();
    start(&core.terminals(), A).unwrap();
    let asked = &core.asked("terminal.run")[0];
    assert_eq!(
        asked["argv"],
        json!(["/hold", "--carries=0000000000000000", "engine", "--fast"])
    );
    assert_eq!(
        (&asked["cwd"], &asked["name"]),
        (&json!("/work"), &json!("job-swift"))
    );
    assert_eq!(asked["labels"], json!({ OWNER: "me", SESSION: A }));
    assert_eq!(asked["no_parent"], json!(true));
}

#[test]
fn the_core_gets_no_environment_but_where_it_is_fetched() {
    let core = Standin::start();
    start(&core.terminals(), A).unwrap();
    let asked = &core.asked("terminal.run")[0];
    let names: Vec<&String> = asked["env"].as_object().unwrap().keys().collect();
    assert_eq!(names, [FROM]);
    let fetched = core.core.lock().unwrap().fetching.remove(0);
    let env = [("PATH", "/bin"), ("X", "1")].map(|(k, v)| (k.to_owned(), v.to_owned()));
    assert_eq!(fetched.join().unwrap().unwrap(), BTreeMap::from(env));
}

#[test]
fn a_terminal_that_does_not_fetch_its_environment_has_not_started() {
    let core = Standin::start();
    core.core.lock().unwrap().asks_nothing = true;
    let why = start(&core.terminals(), A).unwrap_err();
    assert!(matches!(why, TerminalError::CannotStart(_)), "{why}");
}

#[test]
fn a_session_starts_once() {
    let core = Standin::start();
    let terminals = core.terminals();
    start(&terminals, A).unwrap();
    assert_eq!(start(&terminals, A), Err(TerminalError::AlreadyStarted));
    assert_eq!(core.asked("terminal.run").len(), 1);
}

#[test]
fn a_name_that_somebody_else_has_gets_an_ending() {
    let core = Standin::start();
    let terminals = core.terminals();
    let theirs = json!({ "labels": {}, "name": "job-swift" });
    core.has("t1", A, theirs);
    start(&terminals, B).unwrap();
    let names: Vec<_> = core
        .asked("terminal.run")
        .iter()
        .map(|asked| asked["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        names,
        [
            "job-swift".to_owned(),
            format!("job-swift-{}", &B[B.len() - 4..])
        ]
    );

    // Two starts of one session that come together both find nothing, and the core refuses the second for its name. By
    // then the first one is there.
    let core = Standin::start();
    core.core.lock().unwrap().race = Some(A.to_owned());
    assert_eq!(
        start(&core.terminals(), A),
        Err(TerminalError::AlreadyStarted)
    );
    assert_eq!(core.asked("terminal.run").len(), 1);
}

#[test]
fn only_this_servers_terminals_on_this_machine_count() {
    let core = Standin::start();
    let theirs = json!({ "labels": { OWNER: "someone else", SESSION: A } });
    core.has("t1", A, theirs);
    core.has("far/t2", A, json!({}));
    core.has("t3", A, json!({ "labels": { OWNER: "me", SESSION: "me" } }));
    core.has("t4", A, json!({ "address": 4 }));
    let terminals = core.terminals();
    assert_eq!(terminals.list(), Ok(vec![]));
    assert_eq!(
        terminals.press(&id(A), Key::Enter),
        Err(TerminalError::NoSuchSession)
    );
    assert_eq!(terminals.end(&id(A)), Ok(()));
    assert_eq!(core.asked("terminal.kill"), Vec::<Value>::new());

    core.has("t5", A, json!({}));
    assert_eq!(terminals.list(), Ok(vec![is(A, State::Unknown, Some(5))]));
    terminals.end(&id(A)).unwrap();
    assert_eq!(
        core.asked("terminal.kill"),
        vec![json!({ "terminal": "t5" })]
    );
}

#[test]
fn every_state_the_core_reports_has_a_word() {
    let blocked = |on| State::Blocked {
        on,
        line: "Which?".into(),
    };
    for (said, expected) in [
        (json!({ "status": null }), State::Unknown),
        (json!({ "status": { "state": "new" } }), State::Unknown),
        (json!({ "status": { "state": null } }), State::Unknown),
        (json!({ "status": { "state": "idle" } }), State::Idle),
        (json!({ "status": { "state": "working" } }), State::Working),
        (json!({ "status": { "state": "done" } }), State::Done),
        (
            json!({ "status": { "state": "error", "msg": "401" } }),
            State::Error { line: "401".into() },
        ),
        (
            json!({ "status": { "state": "blocked", "kind": "permission", "msg": "Which?" } }),
            blocked(Wait::Permission),
        ),
        (
            json!({ "status": { "state": "blocked", "kind": "question", "msg": "Which?" } }),
            blocked(Wait::Question),
        ),
        (
            json!({ "status": { "state": "blocked", "kind": "auth", "msg": "Which?" } }),
            blocked(Wait::SignIn),
        ),
        (
            json!({ "status": { "state": "blocked", "msg": "Which?" } }),
            blocked(Wait::Unsaid),
        ),
        (
            json!({ "state": "finished", "reason": "exited", "exit_code": 3 }),
            State::Gone(End::Exited(3)),
        ),
        (
            json!({ "state": "finished", "reason": "killed", "status": { "state": "working" } }),
            State::Gone(End::Killed),
        ),
        (
            json!({ "state": "finished", "reason": "server_stop" }),
            State::Gone(End::Lost),
        ),
    ] {
        let core = Standin::start();
        core.has("t1", A, said.clone());
        assert_eq!(
            core.terminals().list().unwrap()[0].state,
            expected,
            "{said}"
        );
    }
}

#[test]
fn ending_can_be_repeated() {
    let core = Standin::start();
    let terminals = core.terminals();
    core.has("t1", A, json!({}));
    core.has("t2", B, json!({ "state": "finished" }));
    for _ in 0..2 {
        assert_eq!(terminals.end(&id(A)), Ok(()));
        assert_eq!(terminals.end(&id(B)), Ok(()));
    }
    assert_eq!(terminals.list(), Ok(vec![]));
    assert_eq!(core.asked("terminal.kill").len(), 1);
}

/// A program of a session. This core never ends one, so only Hopper does.
struct Program(std::process::Child);

impl Program {
    /// Only a kill ends it before its minute is over.
    #[allow(unsafe_code)]
    fn start() -> Self {
        let mut sleep = std::process::Command::new("sleep");
        // SAFETY: `signal` may be called between fork and exec, and touches no memory.
        unsafe {
            sleep.pre_exec(|| {
                libc::signal(libc::SIGTERM, libc::SIG_IGN);
                Ok(())
            });
        }
        Self(sleep.arg("60").spawn().unwrap())
    }

    fn runs(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn what_a_session_left_is_ended_also_when_somebody_else_took_its_terminal() {
    let core = Standin::start();
    let mut program = Program::start();
    core.has("t1", A, json!({ "pid": program.0.id() }));
    core.core.lock().unwrap().refuse = [("terminal.kill", "not_found")].into();
    assert_eq!(core.terminals().end(&id(A)), Ok(()));
    assert!(!program.runs());
}

#[test]
fn trying_again_ends_what_the_first_try_left() {
    let core = Standin::start();
    let mut program = Program::start();
    core.has("t1", A, json!({ "pid": program.0.id() }));
    let patient = core.terminals();
    let mut hasty = patient.clone();
    let none = Duration::ZERO;
    hasty.limits.leaving = Patience {
        by_itself: none,
        asked: none,
        killed: none,
    };
    let first = hasty.end(&id(A));
    assert!(
        matches!(first, Err(TerminalError::NotSeenToTheEnd(_))),
        "{first:?}"
    );
    assert_eq!(patient.end(&id(A)), Ok(()));
    assert!(!program.runs());
}

#[test]
fn a_silent_core_is_told_apart_from_one_that_is_not_there() {
    let core = Standin::start();
    let terminals = core.terminals();
    core.core.lock().unwrap().mute = Some("terminal.run");
    assert_eq!(start(&terminals, A), Err(TerminalError::NoAnswer));
    core.core.lock().unwrap().mute = Some("hello");
    assert!(matches!(
        start(&terminals, A),
        Err(TerminalError::CoreUnreachable(_))
    ));
    drop(core);
    assert_eq!(terminals.list(), Err(TerminalError::NoCore));
}

#[test]
fn keys_and_the_screen_reach_the_right_terminal() {
    let core = Standin::start();
    let terminals = core.terminals();
    core.has("t1", A, json!({ "screen": "one\ntwo" }));
    let long: Vec<String> = (0..300).map(|n| n.to_string()).collect();
    let ended = json!({ "state": "finished", "screen": long.join("\n") });
    core.has("t2", B, ended);
    terminals.press(&id(A), Key::Escape).unwrap();
    assert_eq!(
        core.asked("terminal.keys"),
        vec![json!({ "terminal": "t1", "keys": ["esc"] })]
    );
    assert_eq!(
        terminals.press(&id(B), Key::Escape),
        Err(TerminalError::HasEnded)
    );
    assert_eq!(terminals.screen(&id(A)), Ok("one\ntwo".into()));
    // More than the screen would turn the mouse wheel in the engine.
    assert_eq!(
        core.asked("terminal.read"),
        vec![json!({ "terminal": "t1", "lines": 0 })]
    );
    let last = terminals.screen(&id(B)).unwrap();
    assert_eq!(
        (last.lines().next(), last.lines().count()),
        (Some("100"), 200)
    );
}

#[test]
fn a_watch_tells_each_change_once() {
    let core = Standin::start();
    core.has("t1", A, json!({}));
    let watch = core.terminals().watch();
    assert_eq!(
        next(&watch),
        News::All(vec![is(A, State::Unknown, Some(5))])
    );

    let working = json!({ "status": { "state": "working" }, "status_ms": 7 });
    core.event("t1", "status", working.clone());
    assert_eq!(next(&watch), News::One(is(A, State::Working, Some(7))));
    core.event("t1", "status", working);
    core.event("t1", "title", json!({ "title": "x" }));
    core.event("t9", "status", json!({ "status": null }));
    no_news(&watch);

    let ending = json!({ "reason": "exited", "exit_code": 0, "finished_ms": 9 });
    core.event("t1", "finished", ending);
    assert_eq!(
        next(&watch),
        News::One(is(A, State::Gone(End::Exited(0)), Some(9)))
    );
    core.event("t1", "status", json!({ "status": null }));
    core.event("t1", "removed", json!({}));
    no_news(&watch);

    let created = |owner, address| {
        json!({ "address": address, "state": "live", "created_ms": 11,
            "labels": { OWNER: owner, SESSION: B } })
    };
    core.event("t2", "created", created("someone else", "t2"));
    core.event("t3", "created", created("me", "t3"));
    assert_eq!(next(&watch), News::One(is(B, State::Unknown, Some(11))));
    core.event("t3", "removed", json!({}));
    assert_eq!(next(&watch), News::One(is(B, State::Gone(End::Lost), None)));
}

#[test]
fn a_watch_that_missed_something_starts_afresh_and_ignores_older_events() {
    let core = Standin::start();
    let watch = core.terminals().watch();
    assert_eq!(next(&watch), News::All(vec![]));
    let terminal = json!({ "address": "t1", "state": "live", "created_ms": 1,
        "labels": { OWNER: "me", SESSION: A }, "status": { "state": "done" } });
    core.notify("missed", &json!({ "seq": 40, "terminals": [terminal] }));
    assert_eq!(next(&watch), News::All(vec![is(A, State::Done, Some(1))]));
    let old = json!({ "seq": 40, "terminal": "t1", "type": "status",
        "data": { "status": { "state": "working" } } });
    core.notify("event", &old);
    no_news(&watch);
}

#[test]
fn a_watch_says_when_it_is_blind_and_connects_again() {
    let core = Standin::start();
    let watch = core.terminals().watch();
    assert_eq!(next(&watch), News::All(vec![]));
    core.has("t1", A, json!({ "status": { "state": "idle" } }));
    core.hang_up();
    assert_eq!(next(&watch), News::Lost);
    assert_eq!(next(&watch), News::All(vec![is(A, State::Idle, Some(5))]));
    // What it cannot read may have been a change, so it asks for everything again.
    core.event("t1", "status", json!({ "status": 3 }));
    assert_eq!(next(&watch), News::Lost);
    assert!(matches!(next(&watch), News::All(_)));
    // A feed that shows no sign of life has ended, whatever the socket says.
    assert_eq!(next(&watch), News::Lost);
}

#[test]
fn a_core_that_is_not_there_is_reported_once() {
    let core = Standin::start();
    let terminals = core.terminals();
    drop(core);
    let watch = terminals.watch();
    assert_eq!(next(&watch), News::Lost);
    no_news(&watch);
}

#[test]
fn dropping_a_watch_ends_its_connection() {
    let core = Standin::start();
    let watch = core.terminals().watch();
    next(&watch);
    assert_eq!(core.feeds(), 1);
    drop(watch);
    let until = Instant::now() + Duration::from_secs(5);
    while core.feeds() > 0 {
        assert!(Instant::now() < until, "the feed is still open");
        core.notify("heartbeat", &json!({}));
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_socket_is_where_the_core_puts_it() {
    let with = |vars: &[(&str, &str)]| {
        let vars: BTreeMap<String, OsString> = vars
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect();
        core_socket(|name| vars.get(name).cloned())
    };
    let all = [
        ("HOME", "/h"),
        ("XDG_STATE_HOME", "/s"),
        ("XDG_RUNTIME_DIR", "/r"),
        ("HC_SESSION", "two"),
        ("HC_SOCKET", "/c.sock"),
    ];
    let path = |p: &str| Some(PathBuf::from(p));
    assert_eq!(
        with(&all[..1]),
        path("/h/.local/state/herdr-core/default/default.sock")
    );
    assert_eq!(with(&all[..2]), path("/s/herdr-core/default/default.sock"));
    assert_eq!(with(&all[..3]), path("/r/herdr-core/default.sock"));
    assert_eq!(with(&all[..4]), path("/r/herdr-core/two.sock"));
    assert_eq!(with(&all), path("/c.sock"));
    assert_eq!(with(&[("HOME", ""), ("HC_SOCKET", "")]), None);
}

/// Stands for `herdr-core`: answers the same every time and notes how it was run.
struct Command {
    code: i32,
    stderr: &'static str,
    ran: Mutex<Vec<String>>,
    env: Mutex<Vec<String>>,
}

impl Command {
    fn new(code: i32, stderr: &'static str) -> Self {
        Self {
            code,
            stderr,
            ran: Mutex::default(),
            env: Mutex::default(),
        }
    }
}

impl CommandRunner for Command {
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        let line = format!("{program} {}", args.join(" "));
        self.ran.lock().unwrap().push(line);
        let env = options.env.iter().map(|(k, v)| format!("{k}={v}"));
        self.env.lock().unwrap().extend(env);
        CommandOutput {
            code: self.code,
            stdout: String::new(),
            stderr: self.stderr.into(),
        }
    }
}

#[test]
fn only_a_core_that_does_not_run_is_started() {
    let core = Standin::start();
    let terminals = core.terminals();
    let command = Command::new(0, "");
    let env = || Ok(Vec::new());
    terminals.wake(&command, env).unwrap();
    // It is there and says nothing. Starting another is no answer to that, and stopping it is the person's.
    core.core.lock().unwrap().mute = Some("hello");
    let why = terminals.wake(&command, env).unwrap_err();
    assert!(why.contains("does not answer"), "{why}");
    assert!(command.ran.lock().unwrap().is_empty());
}

#[test]
fn a_core_starts_with_the_persons_environment_where_this_server_looks_for_it() {
    let core = Standin::start();
    let terminals = core.terminals();
    drop(core);
    let command = Command::new(0, "");
    let env = ["PATH", "HC_SOCKET", "XDG_STATE_HOME", "HOME", "EDITOR"];
    let env = env.map(|name| (name.to_owned(), "theirs".to_owned()));
    // It says that it did, and there is none.
    let why = terminals.wake(&command, || Ok(env.to_vec())).unwrap_err();
    assert!(why.contains("does not run"), "{why}");
    let ran = "/usr/bin/env -u GIT_TERMINAL_PROMPT herdr-core server start";
    assert_eq!(*command.ran.lock().unwrap(), [ran]);
    assert_eq!(
        *command.env.lock().unwrap(),
        ["PATH=theirs", "EDITOR=theirs"]
    );
}

#[test]
fn a_core_that_does_not_start_says_why() {
    let core = Standin::start();
    let terminals = core.terminals();
    drop(core);
    let why = |code, stderr| {
        let command = Command::new(code, stderr);
        terminals.wake(&command, || Ok(Vec::new())).unwrap_err()
    };
    let json = r#"{"error":{"kind":"unavailable","message":"cannot start core: no space"}}"#;
    assert!(why(5, json).ends_with("(exit 5): cannot start core: no space"));
    assert!(why(1, "first\nlast\n\n").ends_with("(exit 1): last"));
    assert!(why(1, "").ends_with("it said nothing"));
    assert!(why(127, "env: herdr-core: No such file").contains("Install Herdr's core"));
    let command = Command::new(0, "");
    let shell = || Err("the shell said no".to_owned());
    assert_eq!(
        terminals.wake(&command, shell).unwrap_err(),
        "the shell said no"
    );
}
