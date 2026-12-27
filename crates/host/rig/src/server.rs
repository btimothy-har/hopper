use crate::{Program, until_or};
use hopper_fake_engine::Script;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

/// A running server, and the person's own way to ask it.
pub struct Server {
    /// `None` when the system keeps it running.
    child: Option<Child>,
    host: String,
    key: String,
}

#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    pub body: Value,
}

fn read(home: &Path, file: &str) -> String {
    let text = std::fs::read_to_string(home.join(file)).expect("what the server wrote");
    text.trim().to_owned()
}

impl Server {
    /// Says its process id as soon as there is one, before it listens.
    pub(crate) fn start(mut command: Program, home: &Path, started: impl FnOnce(u32)) -> Self {
        let child = command.arg("serve").stdout(Stdio::piped()).spawn();
        let mut child = child.expect("start the server");
        started(child.id());
        let mut said = BufReader::new(child.stdout.take().expect("its output"));
        let host = loop {
            let mut line = String::new();
            let read = said.read_line(&mut line).expect("read its output");
            assert!(read > 0, "the server ended before it listened");
            if let Some((_, host)) = line.trim().split_once("listening on http://") {
                break host.to_owned();
            }
        };
        Self {
            child: Some(child),
            host,
            key: read(home, "config/key"),
        }
    }

    /// The one that was installed.
    pub(crate) fn installed(home: &Path) -> Self {
        let address = read(home, "state/server.url");
        Self {
            child: None,
            host: address
                .strip_prefix("http://")
                .expect("an address")
                .to_owned(),
            key: read(home, "config/key"),
        }
    }

    /// `None` when the system keeps it running.
    #[cfg(test)]
    pub(crate) fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(Child::id)
    }

    /// TRY75: as an upgrade does. Answers with how long it took.
    pub(crate) fn stop(mut self) -> Duration {
        let child = self.child.as_mut().expect("a server of the test's own");
        let since = Instant::now();
        let mut kill = std::process::Command::new("kill");
        assert!(
            kill.args(["-TERM", &child.id().to_string()])
                .status()
                .expect("run kill")
                .success()
        );
        while child.try_wait().expect("wait").is_none() {
            if since.elapsed() > Duration::from_secs(45) {
                child.kill().expect("kill");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        since.elapsed()
    }

    /// TRY75: waits until it ended by itself.
    pub(crate) fn ends(mut self) {
        self.child
            .as_mut()
            .expect("a server of the test's own")
            .wait()
            .expect("wait");
    }

    /// As a crash or a power cut would.
    pub fn kill(mut self) {
        let child = self.child.as_mut().expect("a server of the test's own");
        child.kill().expect("kill");
        child.wait().expect("wait");
    }

    pub fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Answer {
        let mut stream = TcpStream::connect(&self.host).expect("the server");
        // Closing an agent waits for its program to end.
        let limit = Some(Duration::from_secs(60));
        stream.set_read_timeout(limit).expect("a time limit");
        let body = body.map(Value::to_string).unwrap_or_default();
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAuthorization: Bearer {}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            self.host,
            self.key,
            body.len()
        );
        stream.write_all(request.as_bytes()).expect("ask");
        let mut raw = String::new();
        stream.read_to_string(&mut raw).expect("an answer");
        let (head, body) = raw.split_once("\r\n\r\n").expect("a whole answer");
        let status = head.split(' ').nth(1).and_then(|s| s.parse().ok());
        Answer {
            status: status.expect("a status"),
            body: serde_json::from_str(body).unwrap_or(Value::Null),
        }
    }

    fn good(&self, method: &str, path: &str, body: Option<&Value>) -> Value {
        let answer = self.ask(method, path, body);
        assert_eq!(answer.status / 100, 2, "{method} {path}: {}", answer.body);
        answer.body
    }

    pub fn get(&self, path: &str) -> Value {
        self.good("GET", path, None)
    }

    pub fn post(&self, path: &str, body: &Value) -> Value {
        self.good("POST", path, Some(body))
    }

    pub fn open_floor(&self, worksite: &Path) -> Agent<'_> {
        self.post("/api/v1/worksites", &json!({"key": worksite}));
        Agent::new(
            self,
            &self.post("/api/v1/foremen", &json!({"worksite": worksite})),
        )
    }

    pub fn open_job(&self, worksite: &Path, name: &str) -> Agent<'_> {
        let wanted = json!({"worksite": worksite, "name": name});
        Agent::new(self, &self.post("/api/v1/jobs", &wanted))
    }

    pub fn agent(&self, id: &str) -> Agent<'_> {
        Agent::new(self, &self.get(&format!("/api/v1/agents/{id}")))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// One agent, as the person sees it.
pub struct Agent<'a> {
    server: &'a Server,
    pub id: String,
    line: i64,
}

impl<'a> Agent<'a> {
    fn new(server: &'a Server, seen: &Value) -> Self {
        Self {
            server,
            id: seen["person"]["agent_id"]
                .as_str()
                .expect("an id")
                .to_owned(),
            line: seen["conversation_id"].as_i64().expect("a line"),
        }
    }

    pub fn path(&self, what: &str) -> String {
        format!("/api/v1/agents/{}{what}", self.id)
    }

    pub fn now(&self) -> Value {
        self.server.get(&self.path(""))
    }

    /// Waits for one of these states.
    pub fn reaches(&self, wanted: &[&str]) -> Value {
        let mut blocked = None;
        let look = || {
            let now = self.now();
            let state = now["state"].as_str().expect("a state");
            if wanted.contains(&state) {
                return Some(now);
            }
            let over = ["failed", "ended"].contains(&state);
            assert!(!over, "{now}\n{}", self.screen());
            self.waits_for_nobody(&now, &mut blocked);
            None
        };
        let what = format!("{wanted:?} of {}", self.id);
        until_or(&what, look, || format!("{}\n{}", self.now(), self.screen()))
    }

    /// Nobody would answer. An engine may still ask and answer itself a moment later.
    fn waits_for_nobody(&self, now: &Value, blocked: &mut Option<Instant>) {
        if now["state"] != "blocked" {
            *blocked = None;
            return;
        }
        let since = blocked.get_or_insert_with(Instant::now);
        let passes = since.elapsed() < Duration::from_secs(5);
        assert!(passes, "{now}\n{}", self.screen());
    }

    pub fn screen(&self) -> String {
        let answer = self.server.ask("GET", &self.path("/screen"), None);
        let text = answer.body["text"].as_str().map(str::to_owned);
        text.unwrap_or_else(|| answer.body.to_string())
    }

    /// Where it works, once it has its working copy.
    pub fn folder(&self) -> std::path::PathBuf {
        let now = self.now();
        now["copy"]["path"].as_str().expect("a copy").into()
    }

    pub fn act(&self, what: &str) -> Value {
        self.server.good("POST", &self.path(what), None)
    }

    /// Posts in its direct line and answers with the post's id.
    pub fn tell(&self, script: &Script) -> i64 {
        let path = format!("/api/v1/conversations/{}/posts", self.line);
        let post = self.server.post(&path, &json!({"text": script.words()}));
        post["id"].as_i64().expect("an id")
    }

    /// Everything said in its direct line, oldest first.
    pub fn line(&self) -> Vec<Value> {
        let path = format!("/api/v1/conversations/{}/posts?limit=200", self.line);
        let page = self.server.get(&path);
        page["posts"].as_array().expect("posts").clone()
    }

    /// Waits until a post got this far.
    pub fn progress(&self, post: i64, wanted: &str) {
        let mut blocked = None;
        let look = || {
            let all = self.line();
            let post = all.iter().find(|p| p["id"] == post).expect("the post");
            if post["receipts"][0]["progress"] == wanted {
                return Some(());
            }
            self.waits_for_nobody(&self.now(), &mut blocked);
            None
        };
        let what = format!("{wanted} for {post} of {}", self.id);
        until_or(&what, look, || self.explain());
    }

    /// What it is doing, for a failure.
    pub(crate) fn explain(&self) -> String {
        let entries = self.transcript();
        let last = &entries[entries.len().saturating_sub(4)..];
        format!("{}\n{}\n{last:#?}", self.now(), self.screen())
    }

    /// Has it say these words, and waits until it has, once.
    pub fn answers(&self, words: &str) {
        let post = self.tell(&Script::say(words));
        self.progress(post, "taken");
        self.said_once(words);
    }

    /// Waits until it has said these words in its own chat and its turn is over. It was told to once and said them once,
    /// and nobody posted them.
    pub fn said_once(&self, words: &str) {
        let mut blocked = None;
        let look = || {
            if self.times_said(words) > 0 {
                return Some(());
            }
            self.waits_for_nobody(&self.now(), &mut blocked);
            None
        };
        until_or(&format!("{words:?} of {}", self.id), look, || {
            self.explain()
        });
        self.reaches(&["idle", "done"]);
        let times = (self.times_told(words), self.times_said(words));
        assert_eq!(times, (1, 1), "{words}: {}", self.explain());
        let line = self.line();
        let is_posted = line.iter().any(|post| post["text"] == words);
        assert!(!is_posted, "{words}: {line:#?}");
    }

    /// How often a script that has it say these words entered a turn.
    pub fn times_told(&self, words: &str) -> usize {
        let entries = self.transcript();
        entries.iter().filter(|entry| tells(entry, words)).count()
    }

    /// How often it said exactly these words in its own chat, when it was told to. A stand-in for a model says its last
    /// words again in a turn over news, which has no script.
    pub fn times_said(&self, words: &str) -> usize {
        let (mut is_told, mut times) = (false, 0);
        for entry in self.transcript() {
            is_told |= tells(&entry, words);
            if entry["kind"] == "said" {
                let is_it = entry["text"].as_str().map(str::trim) == Some(words);
                times += usize::from(is_told && is_it);
                is_told = false;
            }
        }
        times
    }

    /// Its conversation from the beginning.
    pub fn transcript(&self) -> Vec<Value> {
        let page = self.server.get(&self.path("/transcript"));
        page["entries"].as_array().expect("entries").clone()
    }
}

/// Whether an entry of a transcript has a script with these words.
fn tells(entry: &Value, words: &str) -> bool {
    let quoted = json!(words).to_string();
    entry["kind"] == "told"
        && entry["text"]
            .as_str()
            .is_some_and(|text| text.contains(&quoted))
}
