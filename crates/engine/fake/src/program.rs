//! The fake engine's program: a terminal, a script, and an adapter in one.

use crate::http;
use crate::script::{Script, Step};
use crate::terminal::make_raw;
use hopper_engine::wire::{
    self, Ask, Brief, Delivery, Ending, Guard, Mark, Next, Opened, Reference, Reminder, Taken,
    ToolCall, ToolResult, TurnEnded,
};
use hopper_engine::{Entry, EntryKind};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const RETRY: Duration = Duration::from_millis(200);
/// How long an answer may lie there before it is seen.
const SOON: Duration = Duration::from_millis(5);
/// How often it looks for a file that it waits for.
const LOOK: Duration = Duration::from_millis(50);

enum Event {
    Post(Delivery),
    Escape,
    Line(String),
}

/// The server said that this session was ended.
struct Ended;

#[derive(Clone)]
struct Server {
    address: String,
    key: String,
}

impl Server {
    /// Asks until it is answered. A server that is restarting costs time and nothing else.
    fn ask<T: DeserializeOwned>(&self, path: &str, body: &impl Serialize) -> Result<T, Ended> {
        let answer = self.ask_on(&Open::default(), path, body)?;
        Ok(answer.expect("nobody gave it up"))
    }

    /// The same. `None` when it was given up.
    fn ask_on<T: DeserializeOwned>(
        &self,
        open: &Open,
        path: &str,
        body: &impl Serialize,
    ) -> Result<Option<T>, Ended> {
        let body = serde_json::to_string(body).expect("plain JSON");
        let limit = Duration::from_secs(wire::LONGEST_WAIT_SECONDS + 5);
        loop {
            let asked = http::ask(&self.address, path, &self.key, &body, limit);
            let answer = match asked {
                Ok(stream) if open.on(&stream) => http::answered(&stream),
                Ok(_) => return Ok(None),
                Err(error) => Err(error),
            };
            if open.lock().0 {
                return Ok(None);
            }
            match answer {
                Ok((200, answer)) => {
                    if let Ok(answer) = serde_json::from_str(&answer) {
                        return Ok(Some(answer));
                    }
                }
                Ok((401, _)) => return Err(Ended),
                Ok(_) | Err(_) => {}
            }
            thread::sleep(RETRY);
        }
    }

    fn tell(&self, path: &str, body: &impl Serialize) -> Result<(), Ended> {
        self.ask::<Value>(path, body).map(|_| ())
    }
}

/// A request that can be given up while it waits for its answer.
#[derive(Default)]
struct Open(Mutex<(bool, Option<TcpStream>)>);

impl Open {
    fn lock(&self) -> MutexGuard<'_, (bool, Option<TcpStream>)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn give_up(&self) {
        let mut open = self.lock();
        open.0 = true;
        if let Some(stream) = open.1.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
    }

    /// Whether the stream may be waited on.
    fn on(&self, stream: &TcpStream) -> bool {
        let mut open = self.lock();
        open.1 = stream.try_clone().ok();
        !open.0
    }
}

struct Agent {
    server: Server,
    events: Receiver<Event>,
    /// What came while a step was running.
    waiting: VecDeque<Delivery>,
    /// Lines that were typed meanwhile. Each starts a turn of its own.
    typed: VecDeque<String>,
    /// Posts that the next turn reads, because the last one was stopped before it could.
    unread: Vec<Mark>,
    /// Posts of the last turn, if it was stopped. They are still open when the person types what to do instead.
    cut_off: Vec<Mark>,
    holding: Arc<Mutex<Vec<Mark>>>,
    transcript: File,
    brief: Brief,
    turns: u32,
    calls: u32,
    started: u128,
}

/// Runs until the terminal closes or the session is ended.
pub fn run() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let variable = |name| std::env::var(name).ok();
    let (Some(folder), Some(address), Some(key)) = (
        args.next(),
        variable(wire::SERVER_VARIABLE),
        variable(wire::KEY_VARIABLE),
    ) else {
        eprintln!("usage: hopper-fake-engine <folder> [conversation]");
        return ExitCode::from(2);
    };
    match converse(Path::new(&folder), args.next(), Server { address, key }) {
        Ok(Ended) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn converse(folder: &Path, resume: Option<String>, server: Server) -> io::Result<Ended> {
    make_raw(&io::stdin());
    report("state=idle");
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = match resume {
        Some(path) => PathBuf::from(path),
        None => folder.join(format!("{started}-{}.jsonl", std::process::id())),
    };
    std::fs::create_dir_all(folder)?;
    let transcript = OpenOptions::new().create(true).append(true).open(&path)?;
    let conversation = Reference(path.display().to_string());
    // It listens before it asks for anything, because its terminal may go while the server is out of reach.
    let (sender, events) = channel();
    let keys = sender.clone();
    thread::spawn(move || listen(&keys));
    let Ok(brief) = server.ask(wire::SESSION, &Opened { conversation }) else {
        return Ok(Ended);
    };

    let holding = Arc::new(Mutex::new(Vec::new()));
    let ended = {
        let (server, holding) = (server.clone(), Arc::clone(&holding));
        thread::spawn(move || fetch(&server, &path, &holding, &sender))
    };
    let mut agent = Agent {
        server,
        events,
        waiting: VecDeque::new(),
        typed: VecDeque::new(),
        unread: Vec::new(),
        cut_off: Vec::new(),
        holding,
        transcript,
        brief,
        turns: 0,
        calls: 0,
        started,
    };
    if let Some(text) = agent.brief.state.take() {
        agent.record(EntryKind::Told { text });
    }
    while !ended.is_finished() {
        let kept = agent.waiting.pop_front().map(Event::Post);
        let kept = kept.or_else(|| agent.typed.pop_front().map(Event::Line));
        let event = kept.map_or_else(|| agent.events.recv_timeout(RETRY), Ok);
        let done = match event {
            Ok(Event::Post(post)) => agent.turn(Some(post), ""),
            Ok(Event::Line(line)) if line == "/compact" => agent.compact(),
            Ok(Event::Line(line)) => agent.turn(None, &line),
            Ok(Event::Escape) | Err(RecvTimeoutError::Timeout) => Ok(()),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if done.is_err() {
            break;
        }
    }
    Ok(Ended)
}

/// Fetches posts for as long as the session lasts.
fn fetch(server: &Server, transcript: &Path, holding: &Mutex<Vec<Mark>>, sender: &Sender<Event>) {
    loop {
        let held = holding
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Ok(next) = server.ask(wire::NEXT, &Ask { holding: held }) else {
            return;
        };
        let Next::Post(post) = next else {
            continue;
        };
        // It entered a turn before, and the server never heard so. The conversation is the record of that.
        let known = std::fs::read_to_string(transcript).unwrap_or_default();
        if known.contains(post.mark.as_str()) {
            if server
                .tell(wire::TAKEN, &Taken { mark: post.mark })
                .is_err()
            {
                return;
            }
            continue;
        }
        holding
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(post.mark.clone());
        if sender.send(Event::Post(post)).is_err() {
            return;
        }
    }
}

/// Turns keys into lines and escapes. A line comes whole, and an escape that starts another key is not one. Only a
/// carriage return is Enter: real engines take a line feed for a new line in what is being typed.
///
/// Ends the program when the input does: its terminal is gone then. Every other thread may be asking a server that never
/// answers again, and without a controlling terminal no signal says so.
fn listen(sender: &Sender<Event>) {
    let (mut line, mut buffer) = (Vec::new(), [0; 1024]);
    while let Ok(read @ 1..) = io::stdin().read(&mut buffer) {
        if buffer[..read] == [0x1b] {
            line.clear();
            let _ = sender.send(Event::Escape);
            continue;
        }
        for byte in &buffer[..read] {
            if *byte != b'\r' {
                line.push(*byte);
                continue;
            }
            let typed = String::from_utf8_lossy(&line).trim().to_owned();
            line.clear();
            if !typed.is_empty() {
                let _ = sender.send(Event::Line(typed));
            }
        }
    }
    std::process::exit(0);
}

/// Says what it is doing in the way that the host understands.
fn report(state: &str) {
    let mut out = io::stdout();
    let _ = write!(out, "\x1b]7501;{state}:app=fake\x07");
    let _ = out.flush();
}

/// Where a path leads, so that `..` cannot make it look as if it were inside a folder.
fn without_dots(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                plain.pop();
            }
            Component::CurDir => {}
            part => plain.push(part),
        }
    }
    plain
}

#[allow(unsafe_code)]
fn leave() {
    let mut command = Command::new("sleep");
    command.arg("120").stdin(Stdio::null());
    command.stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: both may be called between fork and exec, and touch no memory. What is ignored stays so in the program.
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            for signal in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
                libc::signal(signal, libc::SIG_IGN);
            }
            Ok(())
        });
    }
    let mut child = command.spawn().expect("run sleep");
    thread::spawn(move || child.wait());
}

impl Agent {
    fn turn(&mut self, post: Option<Delivery>, typed: &str) -> Result<(), Ended> {
        report("state=working");
        self.turns += 1;
        let turn = format!("{}-{}", self.started, self.turns);
        let cut_off = std::mem::take(&mut self.cut_off);
        let mut posts = std::mem::take(&mut self.unread);
        let mut script = match post {
            Some(post) => {
                posts.push(post.mark.clone());
                self.take(post)?
            }
            None => {
                posts.extend(cut_off);
                self.record(EntryKind::Told {
                    text: typed.to_owned(),
                });
                Script::find(typed).unwrap_or_default()
            }
        };
        let mut steps: VecDeque<Step> = script.steps.drain(..).collect();
        let how = loop {
            if self.stopped_within(Duration::ZERO) {
                break Ending::Stopped;
            }
            // Between two steps, a post joins the turn.
            while let Some(post) = self.waiting.pop_front() {
                posts.push(post.mark.clone());
                let next = self.take(post)?;
                steps.extend(next.steps);
                // One that asks for no words, such as news, leaves those that it was asked for before.
                script.say = next.say.or(script.say);
            }
            match steps.pop_front() {
                None => break Ending::Finished,
                Some(Step::Wait(ms)) => {
                    if self.stopped_within(Duration::from_millis(ms)) {
                        break Ending::Stopped;
                    }
                }
                Some(Step::Until(path)) => {
                    if !path.exists() {
                        steps.push_front(Step::Until(path));
                        if self.stopped_within(LOOK) {
                            break Ending::Stopped;
                        }
                    }
                }
                Some(Step::Call { tool, arguments }) => {
                    if self.call(tool, arguments, false)?.is_none() {
                        break Ending::Stopped;
                    }
                }
                Some(Step::Delegate { tool, arguments }) => {
                    if self.call(tool, arguments, true)?.is_none() {
                        break Ending::Stopped;
                    }
                }
                Some(Step::Write(path)) => self.write(&path),
                Some(Step::Leave) => leave(),
            }
        };
        if how == Ending::Stopped {
            // Whoever stopped it has something to say first.
            while let Some(post) = self.waiting.pop_front() {
                self.unread.push(post.mark.clone());
                self.take(post)?;
            }
            self.cut_off.clone_from(&posts);
        }
        let answer = script.say.filter(|_| how == Ending::Finished);
        if let Some(text) = answer.clone() {
            println!("{text}\r");
            self.record(EntryKind::Said { text });
        }
        let ended = TurnEnded {
            turn,
            posts,
            how,
            answer,
        };
        self.server.tell(wire::TURN_ENDED, &ended)?;
        report("state=done");
        Ok(())
    }

    /// Puts a post into the conversation, and only then says so.
    fn take(&mut self, post: Delivery) -> Result<Script, Ended> {
        let script = Script::find(&post.text).unwrap_or_default();
        self.record(EntryKind::Told { text: post.text });
        self.server.tell(
            wire::TAKEN,
            &Taken {
                mark: post.mark.clone(),
            },
        )?;
        let mut holding = self.holding.lock().unwrap_or_else(PoisonError::into_inner);
        holding.retain(|mark| *mark != post.mark);
        Ok(script)
    }

    /// Lets time pass, and answers whether somebody pressed Escape meanwhile.
    fn stopped_within(&mut self, time: Duration) -> bool {
        let end = Instant::now() + time;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(left) {
                Ok(Event::Escape) => return true,
                Ok(Event::Post(post)) => self.waiting.push_back(post),
                Ok(Event::Line(line)) => self.typed.push_back(line),
                Err(_) => return false,
            }
        }
    }

    /// `None` when somebody pressed Escape before the answer.
    fn call(
        &mut self,
        name: String,
        arguments: Value,
        by_subagent: bool,
    ) -> Result<Option<()>, Ended> {
        let call = self.record_call(&name, arguments.clone());
        let known = self.brief.tools.iter().find(|tool| tool.name == name);
        let result = if known.is_some_and(|tool| tool.for_subagents || !by_subagent) {
            let request = ToolCall {
                call: call.clone(),
                name,
                arguments,
                by_subagent,
            };
            self.wait_for(request)?
        } else {
            Some(ToolResult {
                text: format!("there is no tool {name}"),
                failed: true,
            })
        };
        let was_answered = result.as_ref().map(|_| ());
        let result = result.unwrap_or_else(|| ToolResult {
            text: "stopped".to_owned(),
            failed: true,
        });
        self.record(EntryKind::Returned {
            call,
            text: result.text,
            failed: result.failed,
        });
        Ok(was_answered)
    }

    fn wait_for(&mut self, request: ToolCall) -> Result<Option<ToolResult>, Ended> {
        let open = Arc::new(Open::default());
        let asking = {
            let (server, open) = (self.server.clone(), Arc::clone(&open));
            thread::spawn(move || server.ask_on(&open, wire::TOOL, &request))
        };
        while !asking.is_finished() {
            if self.stopped_within(SOON) {
                open.give_up();
                break;
            }
        }
        asking.join().expect("it does not panic")
    }

    fn write(&mut self, path: &Path) {
        let path = &without_dots(path);
        let call = self.record_call("write", json!({"path": path}));
        let refusal = self.brief.guards.iter().find_map(|guard| match guard {
            Guard::WritesOnlyIn { folders, reason } => {
                let inside = folders.iter().any(|folder| path.starts_with(folder));
                (!inside).then(|| reason.clone())
            }
        });
        let result = match refusal {
            Some(reason) => Err(reason),
            None => std::fs::write(path, "written\n").map_err(|error| error.to_string()),
        };
        let failed = result.is_err();
        let text = result.err().unwrap_or_else(|| "written".to_owned());
        self.record(EntryKind::Returned { call, text, failed });
    }

    fn record_call(&mut self, tool: &str, arguments: Value) -> String {
        self.calls += 1;
        let call = format!("call-{}-{}", self.started, self.calls);
        self.record(EntryKind::Called {
            call: call.clone(),
            tool: tool.to_owned(),
            arguments,
        });
        call
    }

    fn compact(&mut self) -> Result<(), Ended> {
        self.record(EntryKind::Shortened {
            summary: "what came before".to_owned(),
        });
        let reminder: Reminder = self.server.ask(wire::COMPACTED, &json!({}))?;
        if let Some(text) = reminder.text {
            self.record(EntryKind::Told { text });
        }
        Ok(())
    }

    fn record(&mut self, kind: EntryKind) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let entry = Entry {
            at: i64::try_from(now.as_millis()).ok(),
            kind,
        };
        let line = serde_json::to_string(&entry).expect("plain JSON");
        writeln!(self.transcript, "{line}").expect("the conversation can be written");
    }
}
