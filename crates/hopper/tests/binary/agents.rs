//! Agents on the built server. The fake engine runs as it would for real, except that a pipe stands in for its
//! terminal.

use crate::machine::{Answer, Home, Server, empty_repository, example, in_address, send, until};
use hopper_domain::attachments::AttachmentType;
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::{
    AgentId, AttachmentId, Caller, FloorId, JobId, SessionId, TokenId, WorksiteKey,
};
use hopper_engine::wire::{Key, Reference};
use hopper_engine::{Engine, Launch, Role};
use hopper_fake_engine::{Fake, Script, Step};
use hopper_protocol::Attachment;
use hopper_server::now;
use hopper_store::{NewToken, Store};
use serde_json::{Value, json};
use std::io::Write;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A worksite with a floor, a job named swift, and ticket 1 in the queue.
pub struct Crew {
    pub home: Home,
    pub runs: u64,
}

/// An engine's process. It is killed when the test is done with it.
pub struct Engineer(Child);

impl Drop for Engineer {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Engineer {
    /// Presses Escape in its terminal.
    fn stop_turn(&mut self) {
        self.press("\x1b");
    }

    fn press(&mut self, text: &str) {
        let keys = self.0.stdin.as_mut().expect("its keys");
        keys.write_all(text.as_bytes())
            .and_then(|()| keys.flush())
            .expect("press");
    }
}

pub fn foreman() -> AgentId {
    AgentId::mint(2)
}

pub fn operator() -> AgentId {
    AgentId::mint(4)
}

impl Crew {
    pub fn new() -> Self {
        let home = Home::new();
        let server = home.serve();
        let repository = empty_repository(&home);
        server.post("/api/v1/worksites", &json!({"key": repository}));
        let ticket = json!({"worksite": repository, "title": "Work", "body": "Do it."});
        server.post("/api/v1/tickets", &ticket);
        server.post(&ticket_one(&server, "/act"), &json!({"action": "promote"}));
        assert!(server.stop());

        let crew = Self { home, runs: 0 };
        let store = crew.store();
        let worksite = WorksiteKey::parse(&repository).expect("a worksite");
        let (floor, job) = (FloorId::mint(1), JobId::mint(3));
        store
            .record_floor(&floor, &worksite, &foreman(), 1)
            .expect("a floor");
        store
            .record_job(&job, &floor, "swift", &operator(), 1)
            .expect("a job");
        crew
    }

    /// Nothing in the server starts agents yet, so the tests write runs down by hand.
    pub fn store(&self) -> Store {
        Store::open(&self.home.path("state/hopper.db")).expect("open")
    }

    fn secret(&self) -> String {
        format!("a key for run {}", self.runs)
    }

    /// Records a new run of an agent, after ending the one before.
    pub fn enlist(&mut self, agent: &AgentId) -> SessionId {
        let store = self.store();
        if self.runs > 0 {
            store.run_again(&Caller::Human, agent, 50).expect("end");
        }
        self.runs += 1;
        let session = SessionId::mint(self.runs);
        let secret = self.secret();
        let token = NewToken {
            id: TokenId::mint(self.runs),
            secret: &secret,
        };
        store
            .start_session(&session, agent, "fake", &token, 60)
            .expect("start");
        session
    }

    fn engine(&self) -> Fake {
        Fake::new(example("fake-engine"), self.home.path("talks"))
    }

    /// Starts the engine for the run that was recorded last.
    pub fn launch(&self, server: &Server, session: &SessionId) -> Engineer {
        self.launch_at(&server.host, session)
    }

    /// The same for an engine that is to reach its server at another address.
    fn launch_at(&self, host: &str, session: &SessionId) -> Engineer {
        std::fs::create_dir_all(self.home.path("talks")).expect("a folder");
        let resume = self.store().last_talk(&operator()).expect("look");
        let launch = Launch {
            session: session.clone(),
            role: Role::Operator,
            cwd: self.home.path(""),
            files: self.home.path("files"),
            resume: resume.map(|last| Reference(last.reference)),
            server: format!("http://{host}"),
            key: Key::new(self.secret()),
            models: hopper_engine::Models::default(),
        };
        let command = self.engine().command(&launch).expect("a command");
        let args: Vec<&str> = command.args.iter().map(String::as_str).collect();
        let mut engine = self.home.command_of(command.program.as_ref(), &args);
        for (name, value) in &command.env {
            engine.env(name, value);
        }
        let child = engine
            .current_dir(launch.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start the engine");
        Engineer(child)
    }

    /// How often these words entered a turn, in all the conversations the engine kept.
    fn heard(&self, words: &str) -> usize {
        self.kept("told", words)
    }

    /// Waits until the agent has said these words in its own chat, which ends a turn, and checks that it did once.
    fn says(&self, words: &str) {
        until(words, || (self.kept("said", words) > 0).then_some(()));
        assert_eq!(self.kept("said", words), 1, "{words}");
    }

    fn kept(&self, kind: &str, words: &str) -> usize {
        let kind = format!(r#""kind":"{kind}""#);
        let talks = std::fs::read_dir(self.home.path("talks")).expect("list");
        let all =
            talks.map(|talk| std::fs::read_to_string(talk.expect("one").path()).expect("read"));
        all.map(|talk| {
            let found = talk
                .lines()
                .filter(|line| line.contains(&kind) && line.contains(words));
            found.count()
        })
        .sum()
    }

    /// A request as the recorded run sends it.
    pub fn ask(&self, server: &Server, path: &str, body: &Value) -> Answer {
        send(&server.host, "POST", path, &[&self.key()], Some(body)).expect("an answer")
    }

    /// The header that the newest run of an agent asks with.
    pub fn key(&self) -> String {
        format!("Authorization: Bearer {}", self.secret())
    }

    pub fn tool(
        &self,
        server: &Server,
        call: &str,
        name: &str,
        arguments: Value,
    ) -> (bool, String) {
        let body =
            json!({"call": call, "name": name, "arguments": arguments, "by_subagent": false});
        let answer = self.ask(server, "/agent/v1/tool", &body);
        assert_eq!(answer.status, 200, "{}", answer.body);
        let result = answer.json();
        let text = result["text"].as_str().expect("a text").to_owned();
        (result["failed"] == false, text)
    }
}

/// An address that stays while servers come and go behind it, since a session keeps the one it was started with. A
/// server that stops lets its port go, and anything may take it before the next one asks for it.
struct Door {
    host: String,
    behind: Arc<Mutex<String>>,
}

impl Door {
    fn to(server: &Server) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let host = listener.local_addr().expect("its address").to_string();
        let behind = Arc::new(Mutex::new(server.host.clone()));
        let asked = Arc::clone(&behind);
        std::thread::spawn(move || {
            for caller in listener.incoming().flatten() {
                let host = asked.lock().expect("the address").clone();
                // With no server there, the caller is hung up on.
                if let Ok(server) = TcpStream::connect(host) {
                    join(&caller, &server);
                    join(&server, &caller);
                }
            }
        });
        Self { host, behind }
    }

    /// Leads to this server from now on.
    fn leads_to(&self, server: &Server) {
        *self.behind.lock().expect("the address") = server.host.clone();
    }
}

/// Carries what one side says to the other, until it has said all.
fn join(from: &TcpStream, to: &TcpStream) {
    let mut from = from.try_clone().expect("a second hold");
    let mut to = to.try_clone().expect("a second hold");
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut from, &mut to);
        let _ = to.shutdown(Shutdown::Write);
    });
}

/// The conversation of the operator's direct line.
fn line(server: &Server) -> i64 {
    line_of(server, &operator())
}

pub fn line_of(server: &Server, agent: &AgentId) -> i64 {
    let all = server.get("/api/v1/conversations");
    let all = all["conversations"].as_array().expect("a list").clone();
    let own = |c: &&Value| c["agent"]["agent_id"] == agent.as_str();
    all.iter().find(own).expect("a line")["id"]
        .as_i64()
        .expect("an id")
}

/// The address of ticket 1, in the only worksite there is.
fn ticket_one(server: &Server, rest: &str) -> String {
    let worksites = server.get("/api/v1/worksites");
    let key = worksites["worksites"][0]["key"].as_str().expect("a key");
    format!("/api/v1/tickets/1{rest}?worksite={}", in_address(key))
}

fn ticket_line(server: &Server) -> i64 {
    let ticket = server.get(&ticket_one(server, ""));
    ticket["conversation_id"].as_i64().expect("an id")
}

pub fn posts(server: &Server, conversation: i64) -> Vec<Value> {
    let page = server.get(&format!("/api/v1/conversations/{conversation}/posts"));
    page["posts"].as_array().expect("a list").clone()
}

pub fn say(server: &Server, conversation: i64, script: &Script) -> i64 {
    let path = format!("/api/v1/conversations/{conversation}/posts");
    let post = server.post(&path, &json!({"text": script.words()}));
    post["id"].as_i64().expect("an id")
}

/// Waits until a post got this far with its one agent.
fn progress(server: &Server, conversation: i64, post: i64, wanted: &str) -> Value {
    until(wanted, || {
        let all = posts(server, conversation);
        let post = all.into_iter().find(|p| p["id"] == post).expect("the post");
        let receipts = post["receipts"].as_array().expect("a list");
        // A ticket's foreman has one too, and does not run in most of these tests.
        receipts.iter().find(|r| r["progress"] == wanted).cloned()
    })
}

#[test]
fn an_idle_a_busy_and_a_restarted_agent_get_each_post_once() {
    let mut crew = Crew::new();
    let run = crew.enlist(&operator());
    let server = crew.home.serve();
    let line = line(&server);
    let agent = crew.launch(&server, &run);

    let idle = say(&server, line, &Script::say("idle answer"));
    crew.says("idle answer");
    progress(&server, line, idle, "taken");

    // While it works on one, the next joins the turn, and it speaks once for both.
    let long = say(&server, line, &Script::then_say([Step::Wait(600)], "long"));
    progress(&server, line, long, "taken");
    let busy = say(&server, line, &Script::say("busy answer"));
    crew.says("busy answer");
    progress(&server, line, busy, "taken");
    assert_eq!(crew.kept("said", r#""long""#), 0);

    // It dies in the middle of a turn, with a post waiting. The next run goes on with the same conversation.
    let cut = say(
        &server,
        line,
        &Script::then_say([Step::Wait(60_000)], "never said"),
    );
    progress(&server, line, cut, "taken");
    drop(agent);
    let waiting = say(&server, line, &Script::say("waited answer"));
    let run = crew.enlist(&operator());
    let _agent = crew.launch(&server, &run);
    crew.says("waited answer");
    progress(&server, line, waiting, "taken");

    assert_eq!(crew.kept("said", "never said"), 0);
    // What it says stays in its own chat.
    let all = posts(&server, line);
    assert!(all.iter().all(|post| post["author"]["kind"] == "human"));
    assert_eq!(all.len(), 5);
    for words in ["idle answer", "busy answer", "never said", "waited answer"] {
        assert_eq!(crew.heard(words), 1, "{words}");
    }
}

#[test]
fn a_server_that_dies_doubles_nothing() {
    let mut crew = Crew::new();
    let run = crew.enlist(&operator());
    let mut server = crew.home.serve();
    let line = line(&server);
    let door = Door::to(&server);
    let _agent = crew.launch_at(&door.host, &run);
    for n in 0..4 {
        let words = format!("answer {n}");
        let post = say(
            &server,
            line,
            &Script::then_say([Step::Wait(n * 15)], &words),
        );
        std::thread::sleep(Duration::from_millis(n * 10));
        server.kill();
        server = crew.home.serve();
        door.leads_to(&server);
        crew.says(&words);
        progress(&server, line, post, "taken");
        assert_eq!(crew.heard(&words), 1, "{words}");
    }
}

#[test]
fn stopping_a_long_turn_lets_the_next_post_land() {
    let mut crew = Crew::new();
    let run = crew.enlist(&operator());
    let server = crew.home.serve();
    let line = line(&server);
    let mut agent = crew.launch(&server, &run);
    let long = say(
        &server,
        line,
        &Script::then_say([Step::Wait(60_000)], "never said"),
    );
    progress(&server, line, long, "taken");
    agent.stop_turn();
    let next = say(&server, line, &Script::say("on it"));
    crew.says("on it");
    progress(&server, line, next, "taken");
    assert_eq!(crew.heard("on it"), 1);
}

#[test]
fn a_ticket_is_worked_on_and_answered_in_its_own_conversation() {
    let mut crew = Crew::new();
    let run = crew.enlist(&operator());
    let server = crew.home.serve();
    let _agent = crew.launch(&server, &run);
    let call = |tool: &str, arguments: Value| Step::Call {
        tool: tool.into(),
        arguments,
    };
    let claim = call("act_on_ticket", json!({"number": 1, "action": "claim"}));
    let line = line(&server);
    say(&server, line, &Script::then_say([claim], "claimed"));
    crew.says("claimed");
    let ticket = server.get(&ticket_one(&server, ""));
    assert_eq!(
        (&ticket["state"], &ticket["holder"]["kind"]),
        (&json!("claimed"), &json!("operator"))
    );

    // It holds the ticket, so a post there is for it without a mention. What it says in its own chat does not get
    // there, and it is told so, once.
    let conversation = ticket_line(&server);
    let asked = say(&server, conversation, &Script::say("It goes well."));
    crew.says("It goes well.");
    let notice = "without a word in ticket #1";
    until("the notice", || (crew.heard(notice) > 0).then_some(()));
    progress(&server, conversation, asked, "taken");
    let last = posts(&server, conversation).pop().expect("posts");
    assert_eq!(last["id"], asked);

    // What it posts there itself is the answer.
    let own = call("post", json!({"ticket": 1, "text": "By hand."}));
    let asked = say(
        &server,
        conversation,
        &Script::then_say([own], "I posted it."),
    );
    let by = progress(&server, conversation, asked, "answered")["by"].clone();
    let last = posts(&server, conversation).pop().expect("posts");
    assert_eq!((&last["id"], &last["text"]), (&by, &json!("By hand.")));
    crew.says("I posted it.");
    assert_eq!(crew.heard(notice), 1);
}

#[test]
fn a_call_that_comes_again_does_nothing_twice() {
    let mut crew = Crew::new();
    crew.enlist(&operator());
    let server = crew.home.serve();
    let twice = |call: &str, name: &str, arguments: Value| {
        let first = crew.tool(&server, call, name, arguments.clone());
        assert!(first.0, "{first:?}");
        assert_eq!(crew.tool(&server, call, name, arguments), first);
        first.1
    };
    twice(
        "c1",
        "file_ticket",
        json!({"title": "New", "body": "Found it."}),
    );
    twice(
        "c2",
        "act_on_ticket",
        json!({"number": 1, "action": "claim"}),
    );
    twice("c3", "post", json!({"ticket": 1, "text": "once"}));
    let block = json!({"number": 1, "action": "block", "text": "stuck"});
    twice("c4", "act_on_ticket", block.clone());
    let tickets = server.get("/api/v1/tickets");
    assert_eq!(tickets["tickets"].as_array().expect("a list").len(), 2);
    let said = posts(&server, ticket_line(&server));
    for text in ["once", "stuck"] {
        assert_eq!(
            said.iter().filter(|p| p["text"] == text).count(),
            1,
            "{text}"
        );
    }

    // Posts read with the tool count as taken, and the same call shows them again.
    let line = line(&server);
    let path = format!("/api/v1/conversations/{line}/posts");
    let post = server.post(&path, &json!({"text": "read me"}))["id"]
        .as_i64()
        .expect("an id");
    let read = twice("c5", "read_posts", json!({}));
    assert_eq!(read, "[from the person, in your direct line]\nread me");
    progress(&server, line, post, "taken");
    assert!(
        crew.tool(&server, "c6", "read_posts", json!({}))
            .1
            .contains("no new posts")
    );
    let next = crew
        .ask(&server, "/agent/v1/session", &json!({"conversation": "x"}))
        .json();
    assert_eq!(next["rules"], Value::Null);
    assert_eq!(next["tools"].as_array().expect("tools").len(), 18);
}

#[test]
fn a_refused_call_is_told_to_the_agent_and_changes_nothing() {
    let mut crew = Crew::new();
    crew.enlist(&operator());
    let server = crew.home.serve();
    for (name, arguments, word) in [
        (
            "act_on_ticket",
            json!({"number": 1, "action": "close", "reason": "merged"}),
            "",
        ),
        (
            "act_on_ticket",
            json!({"number": 9, "action": "claim"}),
            "no ticket #9",
        ),
        (
            "post",
            json!({"channel": "general", "text": "hi"}),
            "Operator",
        ),
        ("list_channels", json!({}), "no such tool"),
        ("list_routines", json!({}), "no such tool"),
        ("rm", json!({}), "no such tool"),
        ("read_ticket", json!({}), "number"),
    ] {
        let (worked, text) = crew.tool(&server, name, name, arguments);
        assert!(!worked && text.contains(word), "{name}: {text}");
    }
    let ticket = server.get(&ticket_one(&server, ""));
    assert_eq!(ticket["state"], "ready");
}

#[test]
fn each_side_has_its_own_routes_and_an_ended_run_has_none() {
    let mut crew = Crew::new();
    crew.enlist(&operator());
    let server = crew.home.serve();
    let ask = json!({"holding": []});
    server
        .ask("POST", "/agent/v1/next", Some(&ask))
        .refused(403, "forbidden");
    server
        .plain("POST", "/agent/v1/next", &[])
        .refused(401, "unauthorized");
    let key = format!("Authorization: Bearer {}", crew.secret());
    for path in ["/api/v1/me", "/api/v1/tickets", "/api/v1/changes"] {
        server.plain("GET", path, &[&key]).refused(403, "forbidden");
    }
    for (method, path) in [
        ("PATCH", "/api/v1/worksites"),
        ("GET", "/api/v1/worksites/folder?worksite=/work/a"),
        ("POST", "/api/v1/worksites/folder/look"),
        ("POST", "/api/v1/worksites/folder"),
    ] {
        let answer = server.plain(method, path, &[&key]);
        answer.refused(403, "forbidden");
    }
    crew.ask(&server, "/agent/v1/nothing", &ask)
        .refused(404, "not_found");

    // A mark that a restored store does not know is passed over, and long last words are taken.
    let taken = json!({"mark": "post_00000000000000aa"});
    assert_eq!(crew.ask(&server, "/agent/v1/taken", &taken).status, 200);
    let long = "x".repeat(1024 * 1024);
    let ended = json!({"turn": "t", "posts": [], "how": "finished", "answer": long});
    assert_eq!(
        crew.ask(&server, "/agent/v1/turn-ended", &ended).status,
        200
    );
    let reminder = crew.ask(&server, "/agent/v1/compacted", &json!({})).json();
    assert_eq!(reminder["text"], Value::Null);
    crew.tool(
        &server,
        "c",
        "act_on_ticket",
        json!({"number": 1, "action": "claim"}),
    );
    let reminder = crew.ask(&server, "/agent/v1/compacted", &json!({})).json();
    let text = reminder["text"].as_str().expect("a text");
    assert!(
        text.contains("ticket #1") && text.contains("you hold it"),
        "{text}"
    );

    // The key and the waiting for posts stay out of the log.
    let log = crew.home.log();
    assert!(log.contains("/agent/v1/tool"));
    assert!(!log.contains(&crew.secret()), "{log}");

    crew.store()
        .agent_ended(&operator(), "it stopped", (ProgramEnd::Exited(0), 70), 70)
        .expect("end");
    crew.ask(&server, "/agent/v1/next", &ask)
        .refused(401, "unauthorized");
}

#[test]
fn very_long_last_words_are_taken_and_posted_nowhere() {
    let mut crew = Crew::new();
    crew.enlist(&operator());
    let server = crew.home.serve();
    let line = line(&server);
    let path = format!("/api/v1/conversations/{line}/posts");
    let post = server.post(&path, &json!({"text": "go on"}))["id"]
        .as_i64()
        .expect("an id");
    let next = crew
        .ask(&server, "/agent/v1/next", &json!({"holding": []}))
        .json();
    let mark = next["mark"].clone();
    crew.ask(&server, "/agent/v1/taken", &json!({"mark": mark}));
    let ended =
        json!({"turn": "t", "posts": [mark], "how": "finished", "answer": "x".repeat(40_000)});
    for _ in 0..2 {
        assert_eq!(
            crew.ask(&server, "/agent/v1/turn-ended", &ended).status,
            200
        );
    }
    progress(&server, line, post, "taken");
    assert_eq!(posts(&server, line).len(), 1);
}

#[test]
fn what_a_stopped_or_failed_turn_said_stays_out_of_the_conversation() {
    let mut crew = Crew::new();
    crew.enlist(&operator());
    let server = crew.home.serve();
    let line = line(&server);
    for how in ["stopped", "failed"] {
        let post = say(&server, line, &Script::say(how));
        let next = crew
            .ask(&server, "/agent/v1/next", &json!({"holding": []}))
            .json();
        let mark = next["mark"].clone();
        crew.ask(&server, "/agent/v1/taken", &json!({"mark": mark}));
        let ended = json!({"turn": how, "posts": [mark], "how": how, "answer": "half a thou"});
        assert_eq!(
            crew.ask(&server, "/agent/v1/turn-ended", &ended).status,
            200
        );
        progress(&server, line, post, "taken");
    }
    assert_eq!(posts(&server, line).len(), 2);
}

#[test]
fn a_foreman_asks_the_person_with_a_post_and_the_answer_starts_its_next_turn() {
    let mut crew = Crew::new();
    let run = crew.enlist(&foreman());
    let server = crew.home.serve();
    let _agent = crew.launch(&server, &run);
    let line = line_of(&server, &foreman());
    let ask = Step::Call {
        tool: "post".into(),
        arguments: json!({"channel": "general", "text": "Which colour?"}),
    };
    say(&server, line, &Script::then_say([ask], "Waiting for you."));
    let all = server.get("/api/v1/conversations");
    let all = all["conversations"].as_array().expect("a list").clone();
    let general = all.iter().find(|c| c["name"] == "general");
    let general = general.expect("a channel")["id"].as_i64().expect("an id");
    until("the question", || {
        let last = posts(&server, general).pop()?;
        (last["text"] == "Which colour?").then_some(())
    });

    // The answer stands beside the question, and counts as an update like all that they write in a channel.
    say(&server, general, &Script::say("Blue it is."));
    until("the foreman hears of it", || {
        (crew.heard("1 from the person") == 1).then_some(())
    });
}

#[test]
fn a_foreman_finds_the_channel_to_post_in() {
    let mut crew = Crew::new();
    crew.enlist(&foreman());
    let server = crew.home.serve();
    let general = server.get("/api/v1/conversations")["conversations"][0].clone();
    for name in ["formats", "old"] {
        let wanted = json!({"worksite": general["worksite"], "name": name});
        let id = server.post("/api/v1/channels", &wanted)["id"].clone();
        if name == "old" {
            let path = format!("/api/v1/channels/{id}");
            let archived = server.ask("PATCH", &path, Some(&json!({"archived": true})));
            assert_eq!(archived.status, 200);
        }
    }
    let post = |call: &str, channel: &str| {
        let words = json!({"channel": channel, "text": "CSV it is."});
        crew.tool(&server, call, "post", words)
    };
    let (worked, why) = post("p1", "format");
    assert!(!worked && why.contains("list_channels"), "{why}");
    let (worked, names) = crew.tool(&server, "l", "list_channels", json!({}));
    assert!(worked, "{names}");
    assert_eq!(names, r#"[{"name":"formats"},{"name":"general"}]"#);
    let general = format!("/api/v1/channels/{}", general["id"]);
    let words = json!({"description": "The rest"});
    assert_eq!(server.ask("PATCH", &general, Some(&words)).status, 200);
    let (_, names) = crew.tool(&server, "l2", "list_channels", json!({}));
    assert_eq!(
        names,
        r#"[{"name":"formats"},{"name":"general","description":"The rest"}]"#
    );
    assert!(post("p2", "formats").0);
}

#[test]
fn a_foreman_sets_up_routines_that_the_person_switches_and_takes_away() {
    let mut crew = Crew::new();
    crew.enlist(&foreman());
    let server = crew.home.serve();
    let conversations = server.get("/api/v1/conversations");
    let worksite = conversations["conversations"][0]["worksite"].clone();
    let list = format!(
        "/api/v1/routines?worksite={}",
        worksite.as_str().expect("a folder")
    );
    assert_eq!(server.get(&list), json!({"routines": []}));

    let mut wanted = json!({
        "name": "Morning look", "words": "Look at the board.", "channel": "general",
        "days": ["monday", "tuesday"], "time": "08:00", "zone": "asia/kolkata",
    });
    let (worked, said) = crew.tool(&server, "s1", "set_routine", wanted.clone());
    assert!(worked, "{said}");
    for part in [
        r#""time":"08:00""#,
        r#""zone":"Asia/Kolkata""#,
        " at 08:00",
        "Tell the person",
    ] {
        assert!(said.contains(part), "{said}");
    }
    // Without a zone a new one takes the machine's, where the machine says which that is.
    wanted["name"] = json!("Evening look");
    wanted.as_object_mut().expect("fields").remove("zone");
    let (worked, said) = crew.tool(&server, "s2", "set_routine", wanted);
    if worked {
        let zone = server.get(&list)["routines"][0]["zone"].to_string();
        assert!(said.contains(&zone), "{said}");
        let (worked, said) = crew.tool(
            &server,
            "r",
            "remove_routine",
            json!({"name": "evening look"}),
        );
        assert!(worked, "{said}");
    } else {
        assert!(said.contains("does not say which time zone"), "{said}");
    }

    let routine = server.get(&list)["routines"][0].clone();
    assert_eq!(routine["name"], "Morning look");
    let one = format!("/api/v1/routines/{}", routine["id"]);
    let off = server.good("PATCH", &one, Some(&json!({"on": false})));
    assert_eq!(off["next_at"], Value::Null);
    let (_, listed) = crew.tool(&server, "l", "list_routines", json!({}));
    assert!(listed.contains(r#""on":false"#), "{listed}");
    assert_eq!(server.ask("DELETE", &one, None).status, 204);
    server.ask("DELETE", &one, None).refused(404, "not_found");
    assert_eq!(server.get(&list), json!({"routines": []}));
}

#[test]
fn a_foreman_written_to_in_a_ticket_is_told_to_answer_there() {
    let mut crew = Crew::new();
    let run = crew.enlist(&foreman());
    let server = crew.home.serve();
    let _agent = crew.launch(&server, &run);
    let post = |conversation: i64, words: &str| {
        let path = format!("/api/v1/conversations/{conversation}/posts");
        let post = server.post(
            &path,
            &json!({"text": words, "mentions": [foreman().as_str()]}),
        );
        progress(
            &server,
            conversation,
            post["id"].as_i64().expect("an id"),
            "taken",
        );
        assert_eq!(crew.heard(words), 1);
    };
    let hint = "(Answer it there with post, and not in this chat.)";
    // Its direct line is that chat.
    post(line_of(&server, &foreman()), "in the line");
    assert_eq!(crew.heard(hint), 0);
    post(ticket_line(&server), "in the ticket");
    assert_eq!(crew.heard(hint), 1);
}

/// Writes a file down as if it had been sent. That it can be is tested in `files.rs`.
fn file(crew: &Crew, n: u64, name: &str, kind: AttachmentType) -> String {
    let file = Attachment {
        id: AttachmentId::mint(n),
        name: name.into(),
        kind,
        size: 5,
        removed_at: None,
    };
    let store = crew.store();
    store
        .add_attachment(&Caller::Human, &file, now())
        .expect("add");
    file.id.to_string()
}

#[test]
fn an_agent_is_told_where_the_files_of_a_post_are() {
    let mut crew = Crew::new();
    crew.enlist(&operator());
    let server = crew.home.serve();
    let folder = crew.home.path("state/attachments");
    let write = |conversation: i64, text: &str, file: &str| {
        let path = format!("/api/v1/conversations/{conversation}/posts");
        server.post(&path, &json!({"text": text, "attachments": [file]}));
    };

    let image = file(&crew, 1, "the board.png", AttachmentType::Png);
    write(line(&server), "", &image);
    let next = crew.ask(&server, "/agent/v1/next", &json!({"holding": []}));
    let told = next.json()["text"].as_str().expect("a post").to_owned();
    let at = folder.join(format!("{image}.png")).display().to_string();
    assert!(
        told.contains(&format!("\"the board.png\" (image/png, 5 bytes): {at}\n")),
        "{told}"
    );
    assert!(told.contains("do not guess"), "{told}");
    let mark = next.json()["mark"].as_str().expect("a mark").to_owned();
    assert!(told.ends_with(&format!("[end of {mark}]")));

    crew.enlist(&foreman());
    let text = file(&crew, 2, "notes.txt", AttachmentType::Text);
    let at = folder.join(format!("{text}.txt")).display().to_string();
    let channel = server.get("/api/v1/conversations")["conversations"][0]["id"].clone();
    write(channel.as_i64().expect("an id"), "Read this.", &text);
    let (worked, new) = crew.tool(&server, "new", "read_posts", json!({}));
    assert!(
        worked && new.contains("Read this.\n\nOne file came with this post:"),
        "{new}"
    );
    assert!(new.contains(&at) && !new.contains("do not guess"), "{new}");
    let general = json!({"channel": "general"});
    let (worked, page) = crew.tool(&server, "page", "read_posts", general);
    assert!(
        worked && page.contains(&format!("\"path\":\"{at}\"")),
        "{page}"
    );
    assert!(page.contains("Open a file by its path"), "{page}");
}

#[test]
fn a_foreman_sends_a_job_out_and_keeps_notes() {
    let mut crew = Crew::new();
    crew.enlist(&foreman());
    let server = crew.home.serve();
    let tool = |call: &str, name: &str, arguments: Value| {
        let done = crew.tool(&server, call, name, arguments.clone());
        // The answer got lost, and the session sends the call again.
        assert_eq!(crew.tool(&server, call, name, arguments), done);
        done
    };
    let jobs = || -> Vec<String> {
        let (_, all) = crew.tool(&server, "l", "list_jobs", json!({}));
        let all: Value = serde_json::from_str(&all).expect("JSON");
        let name = |job: &Value| job["job"].as_str().expect("a name").to_owned();
        all.as_array().expect("a list").iter().map(name).collect()
    };
    let heron = json!({"job": "heron"});
    assert!(tool("o", "open_job", heron.clone()).0);
    assert!(!tool("o2", "open_job", heron).0, "the name is taken");
    assert_eq!(jobs(), ["heron", "swift"]);
    let tern = json!({"job": "tern", "level": "low"});
    assert!(tool("o3", "open_job", tern).0);
    assert!(!tool("o4", "open_job", json!({"job": "crane", "level": "odd"})).0);
    let (_, all) = crew.tool(&server, "l2", "list_jobs", json!({}));
    let all: Value = serde_json::from_str(&all).expect("JSON");
    let levels = all.as_array().expect("a list").iter();
    let levels: Vec<_> = levels.map(|job| job["level"].clone()).collect();
    assert_eq!(levels, ["default", "default", "low"]);
    let listed = crew.home.say(&["jobs"]);
    let words = |line: &str| {
        line.split_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let listed: Vec<_> = listed.lines().map(words).collect();
    assert_eq!(
        listed,
        ["JOB LEVEL", "heron default", "swift default", "tern low"]
    );

    let work =
        json!({"number": 1, "job": "Swift", "note": "This one first.", "blueprint": "not_needed"});
    assert!(tool("a", "assign_ticket", work).0);
    let said = posts(&server, ticket_line(&server));
    let told: Vec<_> = said
        .iter()
        .filter(|p| {
            p["text"]
                .as_str()
                .is_some_and(|text| text.contains("This one first."))
        })
        .collect();
    assert_eq!(told.len(), 1);
    assert_eq!(
        told[0]["receipts"][0]["agent"]["agent_id"],
        operator().as_str()
    );
    let word = json!({"ticket": 1, "text": "Look here.", "mentions": ["swift"]});
    // A foreman that hears of more than that does more than that.
    assert_eq!(tool("p", "post", word), (true, "Posted.".to_owned()));
    let last = posts(&server, ticket_line(&server)).pop().expect("a post");
    assert_eq!(
        last["receipts"][0]["agent"]["agent_id"],
        operator().as_str()
    );
    assert!(tool("w", "withdraw_assignment", json!({"number": 1})).0);

    let (_, found) = tool("f", "find_jobs", json!({"words": "swift"}));
    assert!(found.contains(r#""job":"swift""#), "{found}");
    let (worked, given) = tool("g", "get_transcript", json!({"of": "swift"}));
    assert!(worked && given.contains("Job swift"), "{given}");

    let wish =
        json!({"text": "Ask before merging.", "standing_rule": true, "evidence": "Always ask me."});
    let (_, written) = tool("n", "write_note", wish);
    assert_eq!(written, "Written as note 1.");
    assert!(
        tool("s", "search_notes", json!({"text": "merge"}))
            .1
            .contains("Ask before merging.")
    );
    assert!(
        tool("r", "read_notes", json!({"numbers": [1]}))
            .1
            .contains("Always ask me.")
    );
    let done = json!({"number": 1, "reason": "said otherwise"});
    assert!(crew.tool(&server, "x", "strike_note", done).0);
    let pad = |agent: &AgentId| format!("/api/v1/agents/{}/scratchpad", agent.as_str());
    let entry = server.get(&pad(&foreman()))["entries"][0].clone();
    assert_eq!(entry["struck_reason"], "said otherwise");
    let none = server.ask("GET", &pad(&operator()), None);
    none.refused(409, "conflict");
}
