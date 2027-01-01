//! The server's side of the contract, with everything it heard, and ways to make it fail.

use crate::http;
use hopper_engine::Role;
use hopper_engine::tools;
use hopper_engine::wire::{
    self, Ask, Brief, Delivery, Key, Mark, Next, Opened, Reminder, Taken, ToolCall, ToolResult,
    TurnEnded,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const KEY: &str = "a-key-for-tests";
/// Shorter than a real server's, so that a test which waits for an empty answer is quick.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// One request, in the order they came. A request that was sent again is here again.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Opened(Opened),
    Taken(Mark),
    TurnEnded(TurnEnded),
    Compacted,
    Tool(ToolCall),
}

#[derive(Default)]
struct State {
    heard: Vec<Heard>,
    posts: Vec<Delivery>,
    taken: Vec<Mark>,
    reminder: Reminder,
    standing: Option<String>,
    without_rules: bool,
    /// Tools that it does not have.
    lacks: Vec<&'static str>,
    /// Paths whose next request is done but not answered.
    lose: Vec<&'static str>,
    down: bool,
    /// Paths that were asked for, answered or not.
    asked: Vec<String>,
    /// Paths that were asked for while it was down.
    missed: Vec<String>,
    ended: bool,
    refused: Vec<String>,
    requests: usize,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Clone)]
pub struct StandIn {
    shared: Arc<Shared>,
    address: String,
}

impl StandIn {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = format!("http://{}", listener.local_addr().expect("an address"));
        let shared = Arc::new(Shared {
            state: Mutex::default(),
            changed: Condvar::new(),
        });
        let server = Self { shared, address };
        let accepting = server.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let server = accepting.clone();
                thread::spawn(move || server.serve(&stream));
            }
        });
        server
    }

    pub fn address(&self) -> String {
        self.address.clone()
    }

    pub fn key(&self) -> Key {
        Key::new(KEY)
    }

    /// Queues a post and answers with its mark.
    pub fn post(&self, words: &str) -> Mark {
        let mut state = self.lock();
        // Unlike any other mark of this test, and easy to tell apart in its output.
        let mark = Mark::mint(0xb0a7_0000 + state.posts.len() as u64);
        let heading = "from the person, in ticket 7";
        state
            .posts
            .push(Delivery::new(mark.clone(), heading, words));
        self.shared.changed.notify_all();
        mark
    }

    /// Forgets that a post was taken, as if the server had stopped before it wrote that down.
    pub fn forget_taken(&self, mark: &Mark) {
        self.lock().taken.retain(|taken| taken != mark);
        self.shared.changed.notify_all();
    }

    pub fn remind(&self, text: &str) {
        self.lock().reminder.text = Some(text.to_owned());
    }

    /// What a session that opens from now on hears of where it stands.
    pub fn stands(&self, text: &str) {
        self.lock().standing = Some(text.to_owned());
    }

    /// Has no rules for the sessions that open from now on.
    pub fn has_no_rules(&self) {
        self.lock().without_rules = true;
    }

    /// Offers the sessions that open from now on all tools but these, as an older version would.
    pub fn lacks(&self, tools: &[&'static str]) {
        self.lock().lacks = tools.to_vec();
    }

    /// Does what the next request to this path asks, and hangs up instead of answering.
    pub fn lose_answer(&self, path: &'static str) {
        self.lock().lose.push(path);
    }

    /// Hangs up on everybody until it is told otherwise.
    pub fn set_down(&self, down: bool) {
        self.lock().down = down;
        self.shared.changed.notify_all();
    }

    /// Waits until somebody asked for this path, and says whether that happened in time. What is heard of a request
    /// comes before its answer, so this of a later request is how to know that an earlier answer arrived.
    pub fn until_asked(&self, path: &str, limit: Duration) -> bool {
        self.until_among(|state| &state.asked, path, limit)
    }

    /// Waits until somebody asked for this path in vain, and says whether that happened in time.
    pub fn until_missed(&self, path: &str, limit: Duration) -> bool {
        self.until_among(|state| &state.missed, path, limit)
    }

    fn until_among(
        &self,
        paths: impl Fn(&State) -> &Vec<String>,
        path: &str,
        limit: Duration,
    ) -> bool {
        let deadline = Instant::now() + limit;
        let mut state = self.lock();
        while !paths(&state).iter().any(|one| one == path) {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            state = self.wait(state, left);
        }
        true
    }

    /// Ends the session: its key no longer counts.
    pub fn end_session(&self) {
        self.lock().ended = true;
        self.shared.changed.notify_all();
    }

    pub fn heard(&self) -> Vec<Heard> {
        self.lock().heard.clone()
    }

    /// How many requests came, answered or not.
    pub fn requests(&self) -> usize {
        self.lock().requests
    }

    /// Requests that did not fit the contract.
    pub fn refused(&self) -> Vec<String> {
        self.lock().refused.clone()
    }

    /// Waits until `look` finds something in what was heard.
    pub fn until<T>(&self, limit: Duration, look: impl Fn(&[Heard]) -> Option<T>) -> Option<T> {
        let deadline = Instant::now() + limit;
        let mut state = self.lock();
        loop {
            if let Some(found) = look(&state.heard) {
                return Some(found);
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            state = self.wait(state, left);
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.shared
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>, limit: Duration) -> MutexGuard<'a, State> {
        let waited = self.shared.changed.wait_timeout(state, limit);
        waited.unwrap_or_else(PoisonError::into_inner).0
    }

    fn serve(&self, stream: &TcpStream) {
        let Ok(request) = http::receive(stream) else {
            return;
        };
        {
            let mut state = self.lock();
            state.requests += 1;
            state.asked.push(request.path.clone());
            self.shared.changed.notify_all();
            if state.down {
                state.missed.push(request.path);
                self.shared.changed.notify_all();
                return;
            }
        }
        let (status, body) = if self.lock().ended
            || request.authorization.as_deref() != Some(&format!("Bearer {KEY}"))
        {
            (
                401,
                r#"{"error":"unauthorized","message":"this session was ended"}"#.to_owned(),
            )
        } else {
            match self.handle(&request.path, &request.body) {
                Ok(body) => (200, body),
                Err(why) => {
                    self.lock().refused.push(format!("{}: {why}", request.path));
                    (
                        400,
                        r#"{"error":"invalid","message":"that does not fit"}"#.to_owned(),
                    )
                }
            }
        };
        let mut state = self.lock();
        if let Some(at) = state.lose.iter().position(|path| *path == request.path) {
            state.lose.remove(at);
            return;
        }
        if state.down {
            return;
        }
        drop(state);
        let _ = http::answer(stream, status, "application/json", &body);
    }

    fn handle(&self, path: &str, body: &str) -> Result<String, String> {
        match path {
            wire::SESSION => {
                self.hear(Heard::Opened(read(body)?));
                let state = self.lock();
                write(&Brief {
                    rules: (!state.without_rules).then(|| RULES.to_owned()),
                    tools: tools::of(Role::Foreman)
                        .into_iter()
                        .filter(|tool| !state.lacks.contains(&tool.name.as_str()))
                        .collect(),
                    state: state.standing.clone(),
                })
            }
            wire::NEXT => {
                let ask: Ask = read(body)?;
                write(&self.next(&ask))
            }
            wire::TAKEN => {
                let taken: Taken = read(body)?;
                self.lock().taken.push(taken.mark.clone());
                self.hear(Heard::Taken(taken.mark));
                Ok("{}".to_owned())
            }
            wire::TURN_ENDED => {
                self.hear(Heard::TurnEnded(read(body)?));
                Ok("{}".to_owned())
            }
            wire::COMPACTED => {
                self.hear(Heard::Compacted);
                // A real server looks at a lot before it answers, and the agent must not go on without it.
                std::thread::sleep(Duration::from_millis(500));
                write(&self.lock().reminder)
            }
            wire::TOOL => {
                let call: ToolCall = read(body)?;
                let result = match tools::read(Role::Foreman, &call) {
                    Ok(_) => ToolResult {
                        text: format!("{} was called", call.name),
                        failed: false,
                    },
                    Err(text) => ToolResult { text, failed: true },
                };
                self.hear(Heard::Tool(call));
                write(&result)
            }
            _ => Err("no such path".to_owned()),
        }
    }

    fn hear(&self, heard: Heard) {
        self.lock().heard.push(heard);
        self.shared.changed.notify_all();
    }

    fn next(&self, ask: &Ask) -> Next {
        let deadline = Instant::now() + LONGEST_WAIT;
        let mut state = self.lock();
        loop {
            let waiting = state.posts.iter().find(|post| {
                !state.taken.contains(&post.mark) && !ask.holding.contains(&post.mark)
            });
            if let Some(post) = waiting {
                return Next::Post(post.clone());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || state.down || state.ended {
                return Next::Nothing;
            }
            state = self.wait(state, left);
        }
    }
}

/// The rules that the stand-in gives every session. A test looks for them where the engine keeps its system prompt.
pub const RULES: &str = "You are a test agent of Hopper. Follow the script in each post.";

fn read<T: DeserializeOwned>(body: &str) -> Result<T, String> {
    serde_json::from_str(body).map_err(|error| error.to_string())
}

fn write<T: Serialize>(answer: &T) -> Result<String, String> {
    serde_json::to_string(answer).map_err(|error| error.to_string())
}
