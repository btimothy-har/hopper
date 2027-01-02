//! Sending the texts that the person approved, with a clock and commands that the tests play.

use super::*;
use crate::log::Log;
use crate::outbox::sending::Sending;
use hopper_domain::outbox::{Content, LATE, OutboxNumber, Outcome, STOP_FOR, Stage, Unsure};
use hopper_domain::tickets::TicketNumber;
use hopper_host::PrivateFolder;
use hopper_protocol::ActOnText;
use hopper_store::NewText;
use std::fs;
use std::sync::Barrier;
use std::sync::atomic::AtomicI64;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;

const AT: i64 = 1_000_000;
const DUE: i64 = AT + STOP_FOR;
/// Only ends a test that would hang.
const LONG: Duration = Duration::from_secs(60);

/// A worksite with an agent that holds a ticket, and a server that sends.
struct Outbox {
    world: World,
    job: AgentId,
    floor: AgentId,
    ticket: TicketNumber,
    /// The conversation of the ticket.
    posts: i64,
    clock: Arc<AtomicI64>,
    logs: PrivateFolder,
    sending: Sending,
}

impl Outbox {
    fn new() -> Self {
        let world = World::new();
        world.follow();
        world.all();
        let floor = world.floor();
        let job = world.job("kestrel");
        world.opened(&job, "talk");
        let wanted = FileTicket {
            worksite: world.worksite(),
            title: "Work".into(),
            body: "Do it.".into(),
            parent: None,
            waits_for: vec![],
            labels: vec![],
            key: None,
        };
        let ticket = world.store.file_ticket(&Caller::Human, &wanted, 0, 1);
        let ticket = ticket.expect("a ticket");
        let clock = Arc::new(AtomicI64::new(AT));
        let logs = PrivateFolder::new().expect("a folder");
        let sending = Self::server(&world, &logs, &clock);
        Self {
            job,
            floor,
            ticket: ticket.number,
            posts: ticket.conversation_id,
            clock,
            logs,
            sending,
            world,
        }
    }

    /// What a server that starts does about the texts.
    fn server(world: &World, logs: &PrivateFolder, clock: &Arc<AtomicI64>) -> Sending {
        let clock = Arc::clone(clock);
        Sending::new(
            &world.store,
            Arc::clone(&world.crew.machine),
            Arc::new(Log::open(logs.path().to_owned(), || 2)),
            world.stop.subscribe(),
            Arc::new(move || clock.load(Ordering::SeqCst)),
        )
        .expect("a store")
    }

    fn files(&self, text: &str) -> OutboxNumber {
        let content = Content {
            title: "Answer".into(),
            to: "Tomas Reed".into(),
            context: "He asked.".into(),
            text: text.into(),
            remarks: vec![],
            evidence: None,
            command: format!("send {text}"),
            last_line: false,
        };
        let new = NewText {
            ticket: self.ticket,
            content: &content,
            key: None,
        };
        let by = self.world.store.caller_for_agent(&self.job);
        let filed = self.world.store.file_text(&by.expect("a caller"), &new, 2);
        filed.expect("filed").number
    }

    fn act(&self, text: OutboxNumber, wanted: &ActOnText) -> Result<(), StoreError> {
        let (store, worksite) = (&self.world.store, self.world.worksite());
        let now = self.clock.load(Ordering::SeqCst);
        let done = store.act_on_text(&Caller::Human, &worksite, text, wanted, now);
        done.map(drop)
    }

    /// Files a text and approves it, at `AT`.
    fn approved(&self, text: &str) -> OutboxNumber {
        let number = self.files(text);
        self.act(number, &yes(0)).expect("approved");
        number
    }

    /// Starts what is due at `now`, as the server does after a change.
    fn starts(&mut self, now: i64) -> Vec<JoinHandle<()>> {
        self.clock.store(now, Ordering::SeqCst);
        self.sending.look().expect("a store");
        self.sending.start_due()
    }

    /// The same, and waits until it is over. Answers with how many were started.
    fn sends(&mut self, now: i64) -> usize {
        let started = self.starts(now);
        started.into_iter().map(ends).count()
    }

    fn stage(&self, text: OutboxNumber) -> Stage {
        stage(&self.world.store, &self.world.worksite(), text)
    }

    /// The input of each command that ran.
    fn ran(&self) -> Vec<String> {
        let memory = self.world.memory();
        memory.sent.iter().map(|sent| sent.input.clone()).collect()
    }

    /// Has the next command do this.
    fn plays(&self, play: impl FnOnce(&Sent) -> Outcome + Send + 'static) {
        self.world.memory().sends.push_back(Box::new(play));
    }
}

fn yes(approvals: u32) -> ActOnText {
    let version = 1;
    ActOnText::Approve { version, approvals }
}

fn ends(thread: JoinHandle<()>) {
    thread.join().expect("no panic");
}

fn ended(code: i32) -> Outcome {
    let said = String::new();
    Outcome::Ended { code, said }
}

fn stage(store: &Store, worksite: &WorksiteKey, text: OutboxNumber) -> Stage {
    let found = store.outbox_text(&Caller::Human, worksite, text, AT);
    found.expect("a text").text.standing.stage
}

#[test]
fn a_text_is_sent_once_five_seconds_are_over() {
    let mut outbox = Outbox::new();
    let text = outbox.approved("kite");
    assert_eq!(outbox.sends(DUE - 1), 0);
    assert_eq!(outbox.stage(text), Stage::Approved { at: AT });
    assert_eq!(outbox.sends(DUE), 1);
    assert_eq!(outbox.sends(DUE + 1), 0);
    assert!(matches!(outbox.stage(text), Stage::Sent { at: DUE, .. }));
    let env = vec![];
    let (command, input) = ("send kite".to_owned(), "kite".to_owned());
    let sent = Sent {
        command,
        input,
        env,
    };
    assert_eq!(outbox.world.memory().sent, [sent]);
}

#[test]
fn a_text_that_was_stopped_is_not_sent_also_when_the_server_has_not_heard_yet() {
    let mut outbox = Outbox::new();
    let text = outbox.approved("kite");
    outbox.sending.look().expect("a store");
    outbox.act(text, &ActOnText::Stop).expect("stopped");
    outbox.clock.store(DUE, Ordering::SeqCst);
    outbox.sending.start_due().into_iter().for_each(ends);
    assert_eq!(outbox.sends(DUE), 0);
    assert_eq!(outbox.stage(text), Stage::Waiting);
    assert_eq!(outbox.ran(), Vec::<String>::new());
}

#[test]
fn a_yes_of_another_time_sends_nothing_and_the_text_waits_again() {
    // The machine slept, and its clock was put back.
    for now in [DUE + LATE + 1, AT - 60 * 60 * 1000] {
        let mut outbox = Outbox::new();
        let text = outbox.approved("kite");
        assert_eq!(outbox.sends(now), 1);
        assert_eq!(outbox.stage(text), Stage::Waiting);
        assert_eq!(outbox.ran(), Vec::<String>::new());
    }
}

#[test]
fn of_two_approvals_at_the_same_moment_one_sends() {
    let mut outbox = Outbox::new();
    let text = outbox.files("kite");
    let both = Barrier::new(2);
    let took = thread::scope(|scope| {
        let yes = || {
            both.wait();
            outbox.act(text, &yes(0)).is_ok()
        };
        [scope.spawn(yes), scope.spawn(yes)].map(|one| one.join().expect("no panic"))
    });
    assert_eq!(took.iter().filter(|took| **took).count(), 1);
    assert_eq!(outbox.sends(DUE), 1);
    assert_eq!(outbox.sends(DUE + STOP_FOR), 0);
    assert_eq!(outbox.ran(), ["kite"]);
}

#[test]
fn a_server_that_ends_between_the_yes_and_the_result_never_sends_twice() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Ends {
        AfterTheYes,
        WhileTheShellIsAsked,
        BeforeTheCommandRuns,
        WhileItRuns,
        BeforeTheResultIsKept,
    }
    for point in [
        Ends::AfterTheYes,
        Ends::WhileTheShellIsAsked,
        Ends::BeforeTheCommandRuns,
        Ends::WhileItRuns,
        Ends::BeforeTheResultIsKept,
    ] {
        let mut outbox = Outbox::new();
        let text = outbox.approved("kite");
        let (go_on, held) = channel::<()>();
        // Each place where a command did something.
        let runs = Arc::new(AtomicUsize::new(0));
        let started = match point {
            Ends::AfterTheYes => vec![],
            Ends::WhileTheShellIsAsked => {
                outbox.world.memory().hold_shell = Some(held);
                let started = outbox.starts(DUE);
                until("the question", || {
                    outbox.world.memory().hold_shell.is_none().then_some(())
                });
                started
            }
            _ => {
                let (tell, told) = channel();
                let ran = Arc::clone(&runs);
                outbox.plays(move |_| {
                    let runs_by = |at| {
                        if point == at {
                            tell.send(()).expect("somebody waits");
                            let _ = held.recv();
                        }
                    };
                    runs_by(Ends::BeforeTheCommandRuns);
                    // That server would be gone by now, and its command never started.
                    if point != Ends::BeforeTheCommandRuns {
                        ran.fetch_add(1, Ordering::SeqCst);
                    }
                    runs_by(Ends::WhileItRuns);
                    runs_by(Ends::BeforeTheResultIsKept);
                    ended(0)
                });
                let started = outbox.starts(DUE);
                told.recv_timeout(LONG).expect("it came to that");
                started
            }
        };
        // The next server starts, and whatever the old one still does comes too late.
        outbox.sending = Outbox::server(&outbox.world, &outbox.logs, &outbox.clock);
        drop(go_on);
        started.into_iter().for_each(ends);
        assert_eq!(outbox.sends(DUE + 1), 0, "{point:?}");

        let (stands, times) = match point {
            Ends::AfterTheYes | Ends::WhileTheShellIsAsked => (Stage::Waiting, 0),
            _ => {
                let unknown = Stage::Unknown {
                    at: DUE,
                    because: Unsure::CutOff,
                    said: String::new(),
                };
                (unknown, usize::from(point != Ends::BeforeTheCommandRuns))
            }
        };
        assert_eq!(outbox.stage(text), stands, "{point:?}");
        assert_eq!(runs.load(Ordering::SeqCst), times, "{point:?}");
    }
}

#[test]
fn a_server_that_was_told_to_stop_while_the_shell_is_asked_starts_nothing() {
    let mut outbox = Outbox::new();
    let text = outbox.approved("kite");
    let (go_on, held) = channel();
    outbox.world.memory().hold_shell = Some(held);
    let started = outbox.starts(DUE);
    outbox.world.stop.send_replace(true);
    drop(go_on);
    started.into_iter().for_each(ends);
    assert_eq!(outbox.stage(text), Stage::Approved { at: AT });
    assert_eq!(outbox.ran(), Vec::<String>::new());
}

#[test]
fn the_store_says_that_it_is_being_sent_before_the_command_runs() {
    let mut outbox = Outbox::new();
    let text = outbox.approved("kite");
    let (file, worksite) = (outbox.world.folder.join("db"), outbox.world.worksite());
    let (tell, told) = channel();
    outbox.plays(move |_| {
        // Another connection sees only what is committed.
        let store = Store::open(&file).expect("the store");
        tell.send(stage(&store, &worksite, text)).expect("sent");
        ended(0)
    });
    outbox.sends(DUE);
    assert_eq!(told.recv(), Ok(Stage::Sending { at: DUE }));
}

#[test]
fn several_are_sent_side_by_side_and_others_post_meanwhile() {
    let mut outbox = Outbox::new();
    let (tell, told) = channel();
    let mut go_on = vec![];
    for text in ["kite", "heron", "swift"] {
        outbox.approved(text);
        let (go, held) = channel::<()>();
        go_on.push(go);
        let tell = tell.clone();
        outbox.plays(move |sent| {
            tell.send(sent.input.clone()).expect("somebody waits");
            let _ = held.recv();
            ended(0)
        });
    }
    let started = outbox.starts(DUE);
    let mut run: Vec<_> = (0..3)
        .map(|_| told.recv_timeout(LONG).expect("all three run"))
        .collect();
    run.sort();
    assert_eq!(run, ["heron", "kite", "swift"]);
    let post = WritePost {
        text: "Meanwhile".into(),
        key: None,
        mentions: vec![],
        attachments: vec![],
    };
    let store = &outbox.world.store;
    let posted = store.write_post(&Caller::Human, outbox.posts, &post, DUE);
    posted.expect("a post");
    drop(go_on);
    started.into_iter().for_each(ends);
    for text in 1..=3 {
        let stage = outbox.stage(OutboxNumber(text));
        assert!(matches!(stage, Stage::Sent { .. }), "{stage:?}");
    }
}

#[test]
fn a_command_gets_what_the_shell_sets_up_now() {
    let mut outbox = Outbox::new();
    let env = |value: &str| vec![("TOKEN".to_owned(), value.to_owned())];
    for (n, value) in [(1, "old"), (2, "new")] {
        outbox.world.memory().shell = Some(Ok(env(value)));
        outbox.clock.store(AT, Ordering::SeqCst);
        outbox.approved("kite");
        assert_eq!(outbox.sends(DUE), 1);
        assert_eq!(outbox.world.memory().sent[n - 1].env, env(value));
    }
}

#[test]
fn without_an_answer_of_the_shell_nothing_runs_and_the_person_reads_why() {
    let mut outbox = Outbox::new();
    let text = outbox.approved("kite");
    outbox.world.memory().shell = Some(Err("The shell did not answer".into()));
    outbox.sends(DUE);
    assert_eq!(outbox.ran(), Vec::<String>::new());
    let told = hopper_domain::outbox::Told::Command {
        said: "The shell did not answer".into(),
    };
    assert_eq!(outbox.stage(text), Stage::NotSent { at: DUE, told });
}

#[test]
fn of_a_command_over_which_hopper_fails_nobody_knows() {
    let mut outbox = Outbox::new();
    let text = outbox.approved("kite");
    outbox.plays(|_| panic!("played by the test"));
    outbox.sends(DUE);
    let stage = outbox.stage(text);
    let because = Unsure::CutOff;
    assert!(
        matches!(&stage, Stage::Unknown { because: why, .. } if *why == because),
        "{stage:?}"
    );
}

#[test]
fn a_server_that_is_told_to_stop_while_the_store_fails_runs_nothing() {
    let outbox = Outbox::new();
    let text = outbox.approved("kite");
    outbox.clock.store(DUE, Ordering::SeqCst);
    let due = outbox.world.store.due_texts().expect("due").remove(0);
    let tries = AtomicUsize::new(0);
    outbox.sending.sender.send_with(&due, |store| {
        if tries.fetch_add(1, Ordering::SeqCst) == 0 {
            outbox.world.stop.send_replace(true);
            return Err(StoreError::Broken("the disk is full".into()));
        }
        store.start_sending(due.text, due.approval, DUE)
    });
    assert_eq!(outbox.ran(), Vec::<String>::new());
    assert_eq!(outbox.stage(text), Stage::Approved { at: AT });
}

#[test]
fn a_result_that_the_store_did_not_take_is_offered_again_and_the_log_says_so_once() {
    let outbox = Outbox::new();
    let tries = AtomicUsize::new(0);
    let answer = outbox
        .sending
        .sender
        .once_it_answers("what came of a text", |_| {
            let n = tries.fetch_add(1, Ordering::SeqCst);
            if n < 3 {
                return Err(StoreError::Broken("the disk is full".into()));
            }
            Ok(n)
        });
    assert_eq!(answer, Some(3));
    let files = fs::read_dir(outbox.logs.path()).expect("the logs");
    let logs = files.map(|file| fs::read_to_string(file.expect("a file").path()).expect("a log"));
    let logs = logs.collect::<String>();
    assert_eq!(logs.lines().count(), 1, "{logs}");
    assert!(logs.contains("failed what came of a text") && logs.contains("the disk is full"));
}

#[test]
fn who_filed_it_hears_what_came_of_it_and_once_its_job_is_closed_the_foreman_alone() {
    for is_closed in [false, true] {
        let mut outbox = Outbox::new();
        outbox.approved("kite");
        if is_closed {
            let closed = outbox.world.crew.close(&Caller::Human, &outbox.job);
            closed.expect("closed");
        }
        outbox.plays(|_| ended(1));
        outbox.sends(DUE);
        let store = &outbox.world.store;
        let posts = store.posts(&Caller::Human, outbox.posts, None, None);
        let posts = posts.expect("posts").posts;
        let of_it = posts.iter().filter(|post| post.text.starts_with("O1 "));
        let [post] = of_it.collect::<Vec<_>>()[..] else {
            panic!("not told once: {posts:?}");
        };
        let what = "O1 could not be sent. What its command printed is with the text.";
        assert_eq!(post.text, what);
        let heard = post.receipts.iter().map(|one| match &one.agent {
            Person::Foreman { agent_id, .. } | Person::Operator { agent_id, .. } => agent_id,
            other => panic!("not an agent: {other:?}"),
        });
        // A foreman hears of everything in its tickets.
        let mut who = vec![&outbox.floor];
        if !is_closed {
            who.push(&outbox.job);
        }
        assert_eq!(heard.collect::<HashSet<_>>(), who.into_iter().collect());
    }
}
