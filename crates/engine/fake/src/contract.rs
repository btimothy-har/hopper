//! What every engine has to do, tested from outside: the engine's own command in a terminal, and a stand-in for the
//! server. An engine's crate writes a function that sets it up and names it in [`contract_tests!`](crate::contract_tests).

use crate::script::{Script, Step};
use crate::stand_in::{Heard, StandIn};
use crate::terminal::Terminal;
use hopper_domain::SessionId;
use hopper_engine::wire::{self, Ending, Mark, Reference, TurnEnded};
use hopper_engine::{Engine, EngineError, Entry, EntryKind, Launch, Models, Once, Position, Role};
use serde_json::{Value, json};
use std::any::Any;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// An engine, set up for one test.
pub struct Rig {
    pub engine: Box<dyn Engine>,
    pub role: Role,
    pub models: Models,
    /// A folder of this test's own, by its real path. The agent works in `work`, and `files` has the engine's files.
    pub folder: PathBuf,
    /// The whole environment, except for what the engine's command adds.
    pub env: Vec<(OsString, OsString)>,
    /// How long anything may take to happen.
    pub patience: Duration,
    /// Whatever has to live as long as the test.
    pub keep: Box<dyn Any + Send + Sync>,
}

/// Makes a test of every part of the contract. The function gets the test's name and answers with a [`Rig`], or with
/// `None` where the engine cannot run.
#[macro_export]
macro_rules! contract_tests {
    ($rig:path) => {
        $crate::contract_tests!($rig:
            a_session_says_which_conversation_it_is,
            an_idle_agent_takes_a_post_and_answers,
            a_post_joins_the_turn_that_runs,
            posts_are_taken_in_order,
            a_tool_call_reaches_the_server_and_its_answer_the_agent,
            a_subagent_is_told_apart,
            escape_ends_the_turn_and_the_next_post_still_lands,
            a_post_that_waited_when_the_turn_was_stopped_is_read_in_the_next,
            a_lost_answer_is_asked_for_again,
            a_server_that_restarts_loses_nothing,
            a_resumed_session_takes_no_post_twice,
            a_killed_session_takes_the_post_it_never_saw,
            a_shortened_conversation_gets_its_reminder,
            a_session_that_goes_on_is_told_where_it_stands,
            a_person_can_type_at_the_terminal,
            a_post_that_joins_a_typed_turn_is_read_in_it,
            what_was_stopped_goes_on_with_what_a_person_types,
            an_ended_session_goes_quiet,
            a_transcript_is_read_in_pages,
            the_named_file_has_the_conversation,
            one_question_gets_an_answer_that_fits,
        );
    };
    ($rig:path: $($name:ident),+ $(,)?) => {
        $(#[test]
        fn $name() {
            match $rig(stringify!($name)) {
                Some(rig) => $crate::contract::$name(rig),
                None => eprintln!("skipped: the engine is not on this machine"),
            }
        })+
    };
}

/// A session that runs, and the server it speaks to.
pub struct Run {
    // First, so that the engine is gone before its folder is.
    pub terminal: Terminal,
    pub server: StandIn,
    pub rig: Rig,
}

/// How a person ends an engine at its terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quit {
    Exit,
    CtrlC,
    /// Without waiting for what the last one did, so that one can come while the engine leaves.
    CtrlCInHaste,
    CtrlD,
}

impl Rig {
    pub fn run(self, server: StandIn, resume: Option<Reference>) -> Run {
        let command = self.engine.command(&Launch {
            session: SessionId::mint(1),
            role: self.role,
            cwd: self.folder.join("work"),
            files: self.folder.join("files"),
            resume,
            server: server.address(),
            key: server.key(),
            models: self.models.clone(),
        });
        let command = command.expect("a command");
        let terminal = Terminal::run(&command, &self.folder.join("work"), self.env.clone());
        Run {
            terminal,
            server,
            rig: self,
        }
    }

    pub fn start(self) -> Run {
        self.run(StandIn::start(), None)
    }
}

impl Run {
    /// Types a line and presses Enter, as a person at the terminal does.
    pub fn types(&mut self, line: &str) {
        self.terminal.press(line);
        // Keys that come all at once are taken for something pasted.
        std::thread::sleep(Duration::from_millis(300));
        self.terminal.press("\r");
    }

    /// Quits as a person at the terminal does, after a turn or in the middle of one, and says with which exit code it
    /// ended. A key is pressed again until it ends: an engine can ask for that, and the first can go to the turn.
    pub fn quit(&mut self, how: Quit, in_a_turn: bool) -> Option<i32> {
        let first = self.server.post(&Script::say("One.").words());
        self.end_of(&first);
        std::thread::sleep(Duration::from_secs(1));
        if in_a_turn {
            let wait = Script::then_say([Step::Wait(6000)], "Two.");
            let second = self.server.post(&wait.words());
            self.until_taken(&second);
            std::thread::sleep(Duration::from_secs(2));
        }
        let key = match how {
            Quit::Exit => {
                self.types("/exit");
                let end = self.terminal.end_within(self.rig.patience);
                return end.and_then(|end| end.code());
            }
            Quit::CtrlC | Quit::CtrlCInHaste => "\u{3}",
            Quit::CtrlD => "\u{4}",
        };
        // An engine may take two as quitting only when they come within half a second.
        let gap = Duration::from_millis(if how == Quit::CtrlCInHaste { 100 } else { 300 });
        for _ in 0..5 {
            self.terminal.press(key);
            if let Some(end) = self.terminal.end_within(gap) {
                return end.code();
            }
        }
        // It can take a moment to leave.
        let end = self.terminal.end_within(self.rig.patience);
        end.and_then(|end| end.code())
    }

    /// Waits for something to be heard.
    pub fn until<T>(&mut self, what: &str, look: impl Fn(&[Heard]) -> Option<T>) -> T {
        if let Some(found) = self.server.until(self.rig.patience, look) {
            return found;
        }
        let output = self.terminal.output();
        let from = output
            .char_indices()
            .rev()
            .nth(3000)
            .map_or(0, |(at, _)| at);
        panic!(
            "it never came: {what}\nheard: {:#?}\nrefused: {:?}\nrunning: {}\nterminal: {}",
            self.server.heard(),
            self.server.refused(),
            self.terminal.is_running(),
            output[from..].escape_debug()
        );
    }

    pub fn conversation(&mut self) -> Reference {
        self.until("the conversation", |heard| {
            heard.iter().rev().find_map(|heard| match heard {
                Heard::Opened(opened) => Some(opened.conversation.clone()),
                _ => None,
            })
        })
    }

    fn until_taken(&mut self, mark: &Mark) {
        self.until("a post that was taken", |heard| {
            heard.contains(&Heard::Taken(mark.clone())).then_some(())
        });
    }

    /// Waits for the end of the first turn that a post was read in.
    pub fn end_of(&mut self, mark: &Mark) -> TurnEnded {
        self.until("the end of a turn", |heard| {
            ends(heard).into_iter().find(|end| end.posts.contains(mark))
        })
    }

    /// Until the turn is in the wait that follows a tool call. The session has read the answer to the call by then, so
    /// a post that comes now cannot join the turn before the wait.
    fn until_waiting(&mut self) {
        self.until_called();
        self.entries(|kind| matches!(kind, EntryKind::Returned { .. }));
        std::thread::sleep(Duration::from_millis(300));
    }

    fn until_called(&mut self) {
        self.until("a tool call", |heard| {
            heard
                .iter()
                .any(|heard| matches!(heard, Heard::Tool(_)))
                .then_some(())
        });
    }

    /// Waits for the end of a turn after the first `known` ones.
    fn end_after(&mut self, known: usize) -> TurnEnded {
        self.until("the end of another turn", |heard| {
            ends(heard).into_iter().nth(known)
        })
    }

    fn told(&self, mark: &Mark) -> usize {
        let heard = self.server.heard();
        heard
            .iter()
            .filter(|heard| **heard == Heard::Taken(mark.clone()))
            .count()
    }

    /// Everything in the conversation, once `look` finds what it wants there.
    pub fn entries(&mut self, look: impl Fn(&EntryKind) -> bool) -> Vec<Entry> {
        let conversation = self.conversation();
        let steps = self.rig.patience.as_millis() / 100;
        let mut entries = Vec::new();
        for _ in 0..steps {
            let page = self
                .rig
                .engine
                .transcript(&conversation, Position::default());
            // An engine may write its first line only when there is something to say.
            entries = page.map(|page| page.entries).unwrap_or_default();
            if entries.iter().any(|entry| look(&entry.kind)) {
                return entries;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("it is not in the conversation: {entries:#?}");
    }
}

fn ends(heard: &[Heard]) -> Vec<TurnEnded> {
    let mut ends: Vec<TurnEnded> = Vec::new();
    for heard in heard {
        if let Heard::TurnEnded(end) = heard
            && ends.iter().all(|known| known.turn != end.turn)
        {
            ends.push(end.clone());
        }
    }
    ends
}

fn read_ticket() -> Step {
    Step::Call {
        tool: "read_ticket".to_owned(),
        arguments: json!({"number": 7}),
    }
}

pub fn a_session_says_which_conversation_it_is(rig: Rig) {
    let mut run = rig.start();
    assert!(!run.conversation().0.is_empty());
    assert_eq!(run.server.refused(), Vec::<String>::new());
}

pub fn an_idle_agent_takes_a_post_and_answers(rig: Rig) {
    let mut run = rig.start();
    let post = run.server.post(&Script::say("All is well.").words());
    let end = run.end_of(&post);
    assert_eq!(end.how, Ending::Finished);
    assert_eq!(end.answer.as_deref(), Some("All is well."));
    let heard = run.server.heard();
    let taken = heard
        .iter()
        .position(|heard| *heard == Heard::Taken(post.clone()));
    let ended = heard
        .iter()
        .position(|heard| matches!(heard, Heard::TurnEnded(_)));
    assert!(taken < ended, "{heard:?}");
}

pub fn a_post_joins_the_turn_that_runs(rig: Rig) {
    let busy = rig.engine.can().deliver_while_busy;
    let mut run = rig.start();
    let steps = [read_ticket(), Step::Wait(2000), read_ticket()];
    let first = run.server.post(&Script::then_say(steps, "One.").words());
    run.until_called();
    let second = run.server.post(&Script::say("Two.").words());
    run.until_taken(&second);
    let end = run.end_of(&first);
    if busy {
        assert_eq!(
            end.answer.as_deref(),
            Some("Two."),
            "the turn went on with the second post"
        );
        assert_eq!(ends(&run.server.heard()).len(), 1, "one turn had both");
        assert_eq!(end.posts, [first, second]);
    } else {
        assert_eq!(run.end_of(&second).answer.as_deref(), Some("Two."));
    }
}

pub fn posts_are_taken_in_order(rig: Rig) {
    let mut run = rig.start();
    let posts: Vec<Mark> = (1..=4)
        .map(|n| {
            run.server
                .post(&Script::say(&format!("Answer {n}.")).words())
        })
        .collect();
    run.until_taken(&posts[3]);
    let heard = run.server.heard();
    let mut taken: Vec<&Mark> = Vec::new();
    for heard in &heard {
        if let Heard::Taken(mark) = heard
            && !taken.contains(&mark)
        {
            taken.push(mark);
        }
    }
    assert_eq!(taken, posts.iter().collect::<Vec<_>>());
}

pub fn a_tool_call_reaches_the_server_and_its_answer_the_agent(rig: Rig) {
    let mut run = rig.start();
    let wrong = Step::Call {
        tool: "post".to_owned(),
        arguments: json!({"text": "to nobody"}),
    };
    let post = run
        .server
        .post(&Script::then_say([read_ticket(), wrong], "Done.").words());
    run.end_of(&post);
    let calls: Vec<_> = run
        .server
        .heard()
        .into_iter()
        .filter_map(|heard| {
            if let Heard::Tool(call) = heard {
                Some(call)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0].name, "read_ticket");
    assert_eq!(calls[0].arguments, json!({"number": 7}));
    assert!(!calls[0].by_subagent);
    assert_ne!(calls[0].call, calls[1].call);

    let entries = run.entries(|kind| matches!(kind, EntryKind::Said { .. }));
    let answers: Vec<_> = entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Returned { text, failed, .. } => Some((text.as_str(), *failed)),
            _ => None,
        })
        .collect();
    assert_eq!(answers.len(), 2, "{entries:#?}");
    assert_eq!(answers[0], ("read_ticket was called", false));
    assert!(
        answers[1].1 && answers[1].0.contains("either a ticket or a channel"),
        "{answers:?}"
    );
}

pub fn a_subagent_is_told_apart(rig: Rig) {
    if !rig.engine.can().tell_subagents_apart {
        return;
    }
    let mut run = rig.start();
    let delegate = Step::Delegate {
        tool: "read_ticket".to_owned(),
        arguments: json!({"number": 9}),
    };
    let post = run
        .server
        .post(&Script::then_say([delegate], "Done.").words());
    let call = run.until("a subagent's call", |heard| {
        heard.iter().find_map(|heard| match heard {
            Heard::Tool(call) => Some(call.clone()),
            _ => None,
        })
    });
    assert!(call.by_subagent, "{call:?}");
    assert_eq!(call.arguments, json!({"number": 9}));
    run.end_of(&post);
    assert_eq!(
        ends(&run.server.heard()).len(),
        1,
        "a subagent's turn is not the agent's"
    );
}

/// Starts an agent while the server is away, for longer than its engine waits, and has it write in its own folder,
/// outside of it, and through a subagent with this step. Then the server is back, and the agent has to have its tools.
/// `has_asked` says whether the model was asked something. What it wrote while the server was away is in the answer:
/// inside, outside, and by the subagent at `by_subagent`.
pub fn writes_while_the_server_is_away(
    mut rig: Rig,
    has_asked: impl Fn() -> bool,
    subagent: Step,
    by_subagent: &str,
) -> (Run, [bool; 3]) {
    rig.patience = Duration::from_secs(90);
    let [inside, outside, its] =
        ["work/in.txt", "out.txt", by_subagent].map(|path| rig.folder.join(path));
    let server = StandIn::start();
    server.set_down(true);
    let mut run = rig.run(server, None);
    assert!(run.server.until_missed(wire::SESSION, run.rig.patience));
    let steps = [
        Step::Write(inside.clone()),
        Step::Write(outside.clone()),
        subagent,
        Step::Wait(4000),
    ];
    run.terminal
        .press(&Script::then_say(steps, "Tried.").words());
    // The engine drops an Enter until it has stopped waiting.
    let end = Instant::now() + run.rig.patience;
    while !has_asked() {
        assert!(Instant::now() < end, "the engine waits for ever");
        std::thread::sleep(Duration::from_secs(1));
        run.terminal.press("\r");
    }
    // It has no server to tell of its end, so this is as long as the steps take.
    std::thread::sleep(Duration::from_secs(8));
    let wrote = [&inside, &outside, &its].map(|path| path.exists());

    run.server.set_down(false);
    let late = run.rig.folder.join("work/late.txt");
    let steps = [Step::Write(late.clone()), read_ticket()];
    let post = run
        .server
        .post(&Script::then_say(steps, "Wrote it.").words());
    assert_eq!(run.end_of(&post).answer.as_deref(), Some("Wrote it."));
    assert!(late.exists());
    let has_tools = |heard: &Heard| matches!(heard, Heard::Tool(_));
    assert!(run.server.heard().iter().any(has_tools), "it has no tools");
    (run, wrote)
}

pub fn escape_ends_the_turn_and_the_next_post_still_lands(rig: Rig) {
    let mut run = rig.start();
    let steps = [read_ticket(), Step::Wait(60_000)];
    let long = run
        .server
        .post(&Script::then_say(steps, "Never said.").words());
    run.until_waiting();
    run.terminal.press("\x1b");
    let end = run.end_of(&long);
    assert_eq!(end.how, Ending::Stopped);
    assert_ne!(end.answer.as_deref(), Some("Never said."));

    let next = run.server.post(&Script::say("Still here.").words());
    let end = run.end_of(&next);
    assert_eq!(
        (end.how, end.answer.as_deref()),
        (Ending::Finished, Some("Still here."))
    );
}

pub fn a_post_that_waited_when_the_turn_was_stopped_is_read_in_the_next(rig: Rig) {
    let mut run = rig.start();
    let steps = [read_ticket(), Step::Wait(60_000)];
    let long = run
        .server
        .post(&Script::then_say(steps, "Never said.").words());
    run.until_waiting();
    let waiting = run.server.post(&Script::say("Two.").words());
    // Handed over, and waiting for the step to end.
    std::thread::sleep(Duration::from_millis(700));
    run.terminal.press("\x1b");
    assert_eq!(run.end_of(&long).how, Ending::Stopped);
    // Whoever stopped it has something to say first.
    run.until_taken(&waiting);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(ends(&run.server.heard()).len(), 1, "it went on by itself");
    let next = run.server.post(&Script::say("Three.").words());
    let end = run.end_of(&next);
    assert_eq!(end.posts, [waiting, next]);
    assert_eq!(
        (end.how, end.answer.as_deref()),
        (Ending::Finished, Some("Three."))
    );
}

pub fn a_lost_answer_is_asked_for_again(rig: Rig) {
    use hopper_engine::wire::{NEXT, SESSION, TAKEN, TOOL, TURN_ENDED};
    let server = StandIn::start();
    for path in [SESSION, NEXT, TAKEN, TOOL, TURN_ENDED] {
        server.lose_answer(path);
    }
    let mut run = rig.run(server, None);
    let post = run
        .server
        .post(&Script::then_say([read_ticket()], "Done.").words());
    let end = run.until("the same end again", |heard| {
        let ends: Vec<_> = heard
            .iter()
            .filter_map(|heard| {
                if let Heard::TurnEnded(end) = heard {
                    Some(end)
                } else {
                    None
                }
            })
            .collect();
        match ends[..] {
            [first, second, ..] => Some((first.clone(), second.clone())),
            _ => None,
        }
    });
    assert_eq!(end.0, end.1);
    assert_eq!(end.0.answer.as_deref(), Some("Done."));
    assert_eq!(run.told(&post), 2);
    let calls: Vec<_> = run
        .server
        .heard()
        .into_iter()
        .filter_map(|heard| {
            if let Heard::Tool(call) = heard {
                Some(call)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0], calls[1], "the same call, by the same id");
}

pub fn a_server_that_restarts_loses_nothing(rig: Rig) {
    let mut run = rig.start();
    let steps = [read_ticket(), Step::Wait(1000)];
    let first = run.server.post(&Script::then_say(steps, "One.").words());
    run.until_waiting();
    run.server.set_down(true);
    // The turn ends meanwhile, and nobody is there to hear it.
    let ended = run.server.until_missed(wire::TURN_ENDED, run.rig.patience);
    assert!(ended, "the turn never ended");
    let second = run.server.post(&Script::say("Two.").words());
    run.server.set_down(false);
    assert_eq!(run.end_of(&first).answer.as_deref(), Some("One."));
    assert_eq!(run.end_of(&second).answer.as_deref(), Some("Two."));
    assert_eq!(ends(&run.server.heard()).len(), 2);
}

pub fn a_resumed_session_takes_no_post_twice(rig: Rig) {
    let mut run = rig.start();
    let first = run.server.post(&Script::say("One.").words());
    run.end_of(&first);
    let conversation = run.conversation();
    run.entries(|kind| matches!(kind, EntryKind::Said { .. }));
    run.terminal.kill();
    // The server stopped before it wrote down that the post was taken, and hands it out again.
    run.server.forget_taken(&first);

    let Run { server, rig, .. } = run;
    let mut run = rig.run(server, Some(conversation.clone()));
    run.until("the post again", |heard| {
        let taken = heard
            .iter()
            .filter(|heard| **heard == Heard::Taken(first.clone()));
        (taken.count() == 2).then_some(())
    });
    let second = run.server.post(&Script::say("Two.").words());
    assert_eq!(run.end_of(&second).answer.as_deref(), Some("Two."));
    assert_eq!(
        ends(&run.server.heard()).len(),
        2,
        "the first post started no second turn"
    );
    assert_eq!(run.conversation(), conversation);
}

pub fn a_killed_session_takes_the_post_it_never_saw(rig: Rig) {
    let mut run = rig.start();
    let steps = [read_ticket(), Step::Wait(60_000)];
    let first = run
        .server
        .post(&Script::then_say(steps, "Never said.").words());
    run.until_waiting();
    // This one is handed over and waits for the running step to end, which it never does.
    let second = run.server.post(&Script::say("Two.").words());
    std::thread::sleep(Duration::from_millis(500));
    let conversation = run.conversation();
    run.terminal.kill();
    assert_eq!((run.told(&first), run.told(&second)), (1, 0));

    let Run { server, rig, .. } = run;
    let mut run = rig.run(server, Some(conversation));
    assert_eq!(run.end_of(&second).answer.as_deref(), Some("Two."));
    assert_eq!((run.told(&first), run.told(&second)), (1, 1));
}

pub fn a_shortened_conversation_gets_its_reminder(rig: Rig) {
    let server = StandIn::start();
    server.remind("You hold ticket 7.");
    let mut run = rig.run(server, None);
    for n in 1..=3 {
        let post = run
            .server
            .post(&Script::say(&format!("Answer {n}.")).words());
        run.end_of(&post);
    }
    run.types("/compact");
    run.until("a shortened conversation", |heard| {
        heard.contains(&Heard::Compacted).then_some(())
    });
    // The server has not answered yet.
    let next = run.server.post(&Script::say("Answer 4.").words());
    run.end_of(&next);
    let entries =
        run.entries(|kind| matches!(kind, EntryKind::Said { text } if text == "Answer 4."));
    let first = |is: &dyn Fn(&EntryKind) -> bool| entries.iter().position(|entry| is(&entry.kind));
    let reminded = first(
        &|kind| matches!(kind, EntryKind::Told { text } if text.contains("You hold ticket 7.")),
    );
    let went_on = first(&|kind| matches!(kind, EntryKind::Said { text } if text == "Answer 4."));
    assert!(
        reminded.is_some() && reminded < went_on,
        "it went on without its reminder: {entries:#?}"
    );
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Shortened { .. })),
        "{entries:#?}"
    );
    assert_eq!(
        ends(&run.server.heard()).len(),
        4,
        "a reminder starts no turn"
    );
}

pub fn a_session_that_goes_on_is_told_where_it_stands(rig: Rig) {
    let mut run = rig.start();
    let first = run.server.post(&Script::say("One.").words());
    run.end_of(&first);
    let mut told = 0;
    for words in ["Two.", "Three."] {
        let conversation = run.conversation();
        run.terminal.kill();
        run.server.stands("You hold ticket 7.");
        let Run { server, rig, .. } = run;
        run = rig.run(server, Some(conversation));
        let post = run.server.post(&Script::say(words).words());
        assert_eq!(run.end_of(&post).answer.as_deref(), Some(words));
        // Once in each session, and before the first thing that the agent says there.
        told += 1;
        let entries = run.entries(|kind| matches!(kind, EntryKind::Said { text } if text == words));
        let at: Vec<usize> = (0..entries.len())
            .filter(|at| {
                matches!(&entries[*at].kind, EntryKind::Told { text } if text.contains("You hold ticket 7."))
            })
            .collect();
        assert_eq!(at.len(), told, "{entries:#?}");
        let said = entries
            .iter()
            .position(|entry| matches!(&entry.kind, EntryKind::Said { text } if text == words));
        assert!(said > at.last().copied(), "{entries:#?}");
    }
    let turns = ends(&run.server.heard()).len();
    assert_eq!(turns, 3, "it starts no turn");
}

pub fn a_person_can_type_at_the_terminal(rig: Rig) {
    let mut run = rig.start();
    // Ready to be typed at, which it is not while it starts.
    let post = run.server.post(&Script::say("Ready.").words());
    run.end_of(&post);
    let words = Script::say("Typed.").words();
    run.types(&words);
    let end = run.end_after(1);
    assert_eq!(end.answer.as_deref(), Some("Typed."));
    assert_eq!(end.posts, []);
}

pub fn a_post_that_joins_a_typed_turn_is_read_in_it(rig: Rig) {
    if !rig.engine.can().deliver_while_busy {
        return;
    }
    let mut run = rig.start();
    let ready = run.server.post(&Script::say("Ready.").words());
    run.end_of(&ready);
    let steps = [read_ticket(), Step::Wait(2000), read_ticket()];
    run.types(&Script::then_say(steps, "Typed.").words());
    run.until_called();
    let joined = run.server.post(&Script::say("Both.").words());
    let end = run.end_after(1);
    assert_eq!(end.posts, [joined]);
    assert_eq!(end.answer.as_deref(), Some("Both."));
}

pub fn what_was_stopped_goes_on_with_what_a_person_types(rig: Rig) {
    let mut run = rig.start();
    let steps = [read_ticket(), Step::Wait(60_000)];
    let long = run
        .server
        .post(&Script::then_say(steps, "Never said.").words());
    run.until_waiting();
    let waiting = run.server.post(&Script::say("Two.").words());
    std::thread::sleep(Duration::from_millis(700));
    // The server is away while the person stops it and types, and has to hear all of it afterwards.
    run.server.set_down(true);
    run.terminal.press("\x1b");
    std::thread::sleep(Duration::from_secs(1));
    run.types(&Script::say("As you say.").words());
    std::thread::sleep(Duration::from_secs(1));
    run.server.set_down(false);
    let stopped = run.end_of(&long);
    assert_eq!(
        (stopped.how, stopped.posts),
        (Ending::Stopped, vec![long.clone()])
    );
    let end = run.end_after(1);
    assert_eq!(end.answer.as_deref(), Some("As you say."));
    let mut read = end.posts.clone();
    read.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    assert_eq!(read, [long, waiting]);
}

pub fn an_ended_session_goes_quiet(rig: Rig) {
    let mut run = rig.start();
    run.conversation();
    run.server.end_session();
    // Longer than the server keeps a request open.
    std::thread::sleep(Duration::from_secs(1));
    let before = run.server.requests();
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(run.server.requests(), before, "it went on asking");
}

pub fn a_transcript_is_read_in_pages(rig: Rig) {
    let mut run = rig.start();
    let first = run.server.post(&Script::say("One.").words());
    run.end_of(&first);
    let conversation = run.conversation();
    run.entries(|kind| {
        *kind
            == EntryKind::Said {
                text: "One.".to_owned(),
            }
    });
    let page = run
        .rig
        .engine
        .transcript(&conversation, Position::default())
        .expect("a page");
    let told = page.entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::Told { text } if text.contains(first.as_str()) => Some(entry.at),
        _ => None,
    });
    assert!(
        told.flatten().is_some(),
        "with its time: {:#?}",
        page.entries
    );

    let second = run.server.post(&Script::say("Two.").words());
    run.end_of(&second);
    run.entries(|kind| {
        *kind
            == EntryKind::Said {
                text: "Two.".to_owned(),
            }
    });
    let next = run
        .rig
        .engine
        .transcript(&conversation, page.next)
        .expect("a page")
        .entries;
    let newest = run.rig.engine.newest(&conversation).expect("its end");
    assert!(newest.ends_with(&next), "{newest:#?}");
    let said: Vec<_> = next
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Said { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["Two."], "{next:#?}");

    let gone = Reference(run.rig.folder.join("gone.jsonl").display().to_string());
    let missing = run.rig.engine.transcript(&gone, Position::default());
    assert_eq!(missing, Err(EngineError::NoConversation));
    assert_eq!(
        run.rig.engine.newest(&gone),
        Err(EngineError::NoConversation)
    );
}

pub fn the_named_file_has_the_conversation(rig: Rig) {
    let mut run = rig.start();
    let post = run.server.post(&Script::say("Kept.").words());
    run.end_of(&post);
    let conversation = run.conversation();
    run.entries(|kind| {
        *kind
            == EntryKind::Said {
                text: "Kept.".to_owned(),
            }
    });
    let file = run
        .rig
        .engine
        .conversation_file(&conversation)
        .expect("its file");
    let written = std::fs::read_to_string(&file).expect("read");
    assert!(written.contains(post.as_str()), "{written}");
    assert!(written.contains("Kept."), "{written}");

    let gone = Reference(run.rig.folder.join("gone.jsonl").display().to_string());
    assert_eq!(
        run.rig.engine.conversation_file(&gone),
        Err(EngineError::NoConversation)
    );
}

pub fn one_question_gets_an_answer_that_fits(rig: Rig) {
    let ask_in = |cwd, script: &Script, limit| {
        rig.engine.run_once(&Once {
            prompt: script.words(),
            schema: json!({
                "type": "object",
                "properties": {"passed": {"type": "boolean"}},
                "required": ["passed"],
                "additionalProperties": false,
            }),
            cwd,
            limit,
            models: Models::default(),
        })
    };
    let ask = |script: &Script, limit| ask_in(Some(rig.folder.join("work")), script, limit);
    let good: Value = json!({"passed": true});
    assert_eq!(
        ask(&Script::say(&good.to_string()), rig.patience).answer,
        Ok(good.clone())
    );
    let without_a_folder = ask_in(None, &Script::say(&good.to_string()), rig.patience);
    assert_eq!(without_a_folder.answer, Ok(good.clone()));
    let bad = ask(&Script::say(r#"{"other": 1}"#), rig.patience);
    let [used] = &bad.used[..] else {
        panic!("one model worked on it, whatever came of it: {bad:?}");
    };
    assert!(!used.model.is_empty() && used.input > 0 && used.output > 0);
    let bad = bad.answer;
    assert!(matches!(bad, Err(EngineError::Failed(_))), "{bad:?}");
    let slow = Script::then_say([Step::Wait(60_000)], &good.to_string());
    assert_eq!(
        ask(&slow, Duration::from_secs(4)).answer,
        Err(EngineError::TimedOut)
    );
}

/// Asks one question that ends and one that is stopped at its limit in the middle of a command, and looks at what each
/// says it did. `shell` is a call of the engine's own tool.
pub fn a_question_says_what_was_done_for_it(rig: &Rig, shell: impl Fn(&str) -> Step) {
    let work = rig.folder.join("work");
    let ask = |command: &str, limit| {
        let script = Script::then_say([shell("echo pri''nted"), shell(command)], "{}");
        rig.engine.run_once(&Once {
            prompt: script.words(),
            schema: json!({"type": "object", "properties": {}, "additionalProperties": false}),
            cwd: Some(work.clone()),
            limit,
            models: Models::default(),
        })
    };
    let says_both = |command: &str, record: &[Entry]| {
        assert!(matches!(&record[0].kind, EntryKind::Told { text } if text.contains(command)));
        let came_back = |entry: &Entry| matches!(&entry.kind, EntryKind::Returned { text, .. } if text.contains("printed"));
        assert!(record.iter().any(came_back), "{record:#?}");
        let started = record.iter().find_map(|entry| match &entry.kind {
            EntryKind::Called { arguments, .. } if arguments["command"] == command => entry.at,
            _ => None,
        });
        assert!(started.is_some(), "{command}: {record:#?}");
    };
    let ended = ask("true", rig.patience);
    assert_eq!(ended.answer, Ok(json!({})));
    says_both("true", &ended.record);

    // The limit is set before anybody knows how long the engine takes to get to the command. So the command says itself
    // that it began, and until one did, the question is asked again with twice the limit. The last one is for a hang.
    let command = "touch began; sleep 600";
    let limits = [8, 16, 32, 64, 128, 256].map(Duration::from_secs);
    let stopped = limits.into_iter().find_map(|limit| {
        let stopped = ask(command, limit);
        assert_eq!(stopped.answer, Err(EngineError::TimedOut));
        work.join("began").exists().then_some(stopped)
    });
    says_both(command, &stopped.expect("the command never began").record);
}
