//! A Hopper of its own in a temporary folder, and a client that sends exactly what a test says.

use hopper_rig::{Apart, Keeper, Program};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);
/// For what comes by itself. A foreman hears of updates only every ten seconds, so ten are not enough.
const COMES_WITHIN: Duration = Duration::from_secs(30);
static NEXT: AtomicU32 = AtomicU32::new(0);

/// The path of one of this crate's examples. They are built here, once: cargo builds them only when all of a crate's tests
/// are asked for, so one that is there could be missing or old.
pub fn example(name: &str) -> PathBuf {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    let build = || {
        let binary = PathBuf::from(env!("CARGO_BIN_EXE_hopper"));
        let folder = binary.parent().expect("a folder");
        let mut cargo = Command::new(env!("CARGO"));
        cargo.args(["build", "--quiet", "--locked", "-p", "hopper", "--examples"]);
        cargo
            .arg("--target-dir")
            .arg(folder.parent().expect("the target folder"));
        if !cfg!(debug_assertions) {
            cargo.arg("--release");
        }
        assert!(cargo.status().expect("run cargo").success());
        folder.join("examples")
    };
    BUILT.get_or_init(build).join(name)
}

pub fn until<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let waiting = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(waiting.elapsed() < COMES_WITHIN, "{what} never came");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Where a program is that the person finds by its name.
fn on_the_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    let mut all = std::env::split_paths(&path).map(|folder| folder.join(name));
    all.find(|program| program.is_file())
}

/// Goes when the test does, also when something of the test's own is refused.
struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Where one Hopper keeps its files. Outlives the servers started on it.
pub struct Home {
    /// Only for a home that is installed from.
    keeper: Option<Keeper>,
    folder: Folder,
    program: PathBuf,
    apart: Apart,
}

impl Home {
    pub fn new() -> Self {
        Self::with(r#"{"port": 0}"#)
    }

    pub fn with(settings: &str) -> Self {
        Self::at(settings, false)
    }

    /// For a test that installs. What it installed and its folder go when the test does, also when the test is killed,
    /// at whatever moment. Such a test runs its programs through `runs`, `run`, `say` or `fail`, so that the keeper
    /// knows of them.
    pub fn kept() -> Self {
        Self::kept_with(r#"{"port": 0}"#)
    }

    pub fn kept_with(settings: &str) -> Self {
        Self::at(settings, true)
    }

    fn at(settings: &str, is_kept: bool) -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("hopper-run-{}-{n}", std::process::id()));
        let folder = Folder(path.clone());
        let tools = format!("{}/tools:/usr/bin:/bin", path.display());
        let env = [
            ("PATH".to_owned(), tools),
            ("HOME".to_owned(), path.display().to_string()),
        ];
        // The keeper makes the folder, so it comes before anything is written there.
        let (apart, keeper) = if is_kept {
            let apart = Apart::unmade(&[&path], &path, &env).with_services();
            let keeper = Keeper::making(&apart, &path);
            (apart, Some(keeper))
        } else {
            (Apart::new(&[&path], &path, &env).with_services(), None)
        };
        // An `Apart` that made nothing has no folder for temporary files yet.
        std::fs::create_dir_all(&apart.vars()["TMPDIR"]).expect("make a folder");
        std::fs::create_dir_all(path.join("config")).expect("make a folder");
        std::fs::write(path.join("config/settings.json"), settings).expect("write settings");
        // Found before any other, so that no test ever starts a core.
        std::fs::create_dir_all(path.join("tools")).expect("make a folder");
        let core = path
            .join("tools")
            .join(hopper_host::terminals::CORE_PROGRAM);
        let refuses =
            "#!/bin/sh\n[ \"$1\" = --version ] || { echo 'not in a test' >&2; exit 5; }\n";
        std::fs::write(&core, refuses).expect("write a program");
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(&core, mode).expect("make it run");
        // Not the person's engines either: one that the server asks something may outlive it, and then writes into a
        // home that is gone. Their git may be anywhere.
        if let Some(git) = on_the_path("git") {
            std::os::unix::fs::symlink(git, path.join("tools/git")).expect("a link");
        }
        let profile = format!("PATH='{}'\n", apart.vars()["PATH"]);
        std::fs::write(path.join(".profile"), profile).expect("write");
        Self {
            apart,
            program: env!("CARGO_BIN_EXE_hopper").into(),
            keeper,
            folder,
        }
    }

    /// With the fake engine for its agents.
    pub fn with_agents() -> Self {
        let mut home = Self::new();
        home.program = example("fake-hopper");
        home
    }

    pub fn folder(&self) -> &Path {
        &self.folder.0
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.0.join(name)
    }

    pub fn command(&self, args: &[&str]) -> Program {
        self.command_of(&self.program, args)
    }

    /// The same of another program, such as a newer Hopper.
    pub fn command_of(&self, program: &Path, args: &[&str]) -> Program {
        let mut command = self.apart.command(program);
        command.args(args);
        command
    }

    /// One of the system's programs: a service manager by its name, any other by its path.
    pub fn system(&self, program: &str) -> Program {
        self.apart.command(program)
    }

    pub fn run(&self, args: &[&str]) -> Output {
        self.runs(&mut self.command(args))
    }

    /// Runs a program of this home to its end. A kept home's keeper waits for it before it takes anything away, so it
    /// knows of one at a time.
    pub fn runs(&self, program: &mut Program) -> Output {
        match &self.keeper {
            Some(keeper) => keeper.runs(program),
            None => program.output().expect("run a program of the test"),
        }
    }

    /// The output of a command that has to work.
    pub fn say(&self, args: &[&str]) -> String {
        let done = self.run(args);
        let errors = String::from_utf8_lossy(&done.stderr);
        assert!(done.status.success(), "{args:?} failed: {errors}");
        String::from_utf8(done.stdout).expect("text")
    }

    /// The complaint of a command that has to fail.
    pub fn fail(&self, args: &[&str]) -> String {
        let done = self.run(args);
        assert!(!done.status.success(), "{args:?} worked");
        String::from_utf8(done.stderr).expect("text")
    }

    pub fn key(&self) -> String {
        let raw = std::fs::read_to_string(self.path("config/key")).expect("read the key");
        raw.trim().to_owned()
    }

    pub fn log(&self) -> String {
        let files = std::fs::read_dir(self.path("state/logs")).expect("list the logs");
        files
            .map(|file| std::fs::read_to_string(file.expect("a log").path()).expect("read"))
            .collect()
    }

    pub fn serve(&self) -> Server {
        let mut child = self
            .command(&["serve"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("start the server");
        let mut said = BufReader::new(child.stdout.take().expect("its output"));
        let host = loop {
            let mut line = String::new();
            let read = said.read_line(&mut line).expect("read its output");
            assert!(read > 0, "the server ended before it listened");
            if let Some((_, host)) = line.trim().split_once("listening on http://") {
                break host.to_owned();
            }
        };
        Server {
            child,
            host,
            key: self.key(),
        }
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let Some(keeper) = &mut self.keeper else {
            return;
        };
        let has_ended = keeper.finish();
        if !std::thread::panicking() {
            assert!(has_ended, "the keeper did not finish");
        }
    }
}

pub struct Server {
    child: Child,
    pub host: String,
    pub key: String,
}

impl Server {
    pub fn signal(&mut self, signal: libc::c_int) {
        let pid = libc::pid_t::try_from(self.child.id()).expect("a process id");
        // SAFETY: the child has not been waited for, so its id still belongs to it.
        #[allow(unsafe_code)]
        let sent = unsafe { libc::kill(pid, signal) };
        assert_eq!(sent, 0);
    }

    /// Asks it to stop, and answers whether it said that it stopped well.
    pub fn stop(mut self) -> bool {
        self.signal(libc::SIGTERM);
        self.child.wait().expect("wait").success()
    }

    /// As a crash or a power cut would.
    pub fn kill(mut self) {
        self.child.kill().expect("kill");
        self.child.wait().expect("wait");
    }

    /// A request as the person's command line sends it.
    pub fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Answer {
        let key = format!("Authorization: Bearer {}", self.key);
        send(&self.host, method, path, &[&key], body).expect("an answer")
    }

    /// The body of a request that has to work.
    pub fn good(&self, method: &str, path: &str, body: Option<&Value>) -> Value {
        let answer = self.ask(method, path, body);
        assert_eq!(answer.status, 200, "{method} {path}: {}", answer.body);
        answer.json()
    }

    pub fn get(&self, path: &str) -> Value {
        self.good("GET", path, None)
    }

    pub fn post(&self, path: &str, body: &Value) -> Value {
        self.good("POST", path, Some(body))
    }

    /// Any request without the key.
    pub fn plain(&self, method: &str, path: &str, headers: &[&str]) -> Answer {
        send(&self.host, method, path, headers, None).expect("an answer")
    }

    /// Signs a new browser in and answers with its cookie, as `name=value`.
    pub fn browser(&self, home: &Home) -> String {
        let link = home.say(&["link"]);
        let path = link.trim().strip_prefix(&format!("http://{}", self.host));
        let answer = self.plain("GET", path.expect("this server"), &[]);
        assert_eq!(answer.status, 303);
        let cookie = answer.header("set-cookie").expect("a cookie");
        cookie.split(';').next().expect("a pair").to_owned()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    head: String,
    pub body: String,
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().skip(1).find_map(|line| {
            let (known, value) = line.split_once(':')?;
            known.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|e| panic!("{e}: {}", self.body))
    }

    /// Checks a refusal and answers with its message.
    pub fn refused(&self, status: u16, error: &str) -> String {
        assert_eq!(self.status, status, "{}", self.body);
        let body = self.json();
        assert_eq!(body["error"], error);
        let message = body["message"].as_str().expect("a message");
        assert!(!message.is_empty());
        message.to_owned()
    }
}

/// Asks, and leaves the answer to whoever reads on. Dropping it hangs up.
pub fn open(
    host: &str,
    method: &str,
    path: &str,
    headers: &[&str],
    body: Option<&Value>,
) -> std::io::Result<TcpStream> {
    let mut stream = TcpStream::connect(host)?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut head = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    if !headers.iter().any(|h| h.starts_with("Host:")) {
        head.push_str(&format!("Host: {host}\r\n"));
    }
    for header in headers {
        head.push_str(&format!("{header}\r\n"));
    }
    let body = body.map(Value::to_string);
    if let Some(body) = &body {
        head.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body.len()
        ));
    }
    head.push_str("\r\n");
    head.push_str(body.as_deref().unwrap_or_default());
    stream.write_all(head.as_bytes())?;
    Ok(stream)
}

/// One request on a connection of its own. Fails when no whole answer came back.
pub fn send(
    host: &str,
    method: &str,
    path: &str,
    headers: &[&str],
    body: Option<&Value>,
) -> std::io::Result<Answer> {
    let mut raw = Vec::new();
    open(host, method, path, headers, body)?.read_to_end(&mut raw)?;
    let raw = String::from_utf8(raw).expect("text");
    let cut = || std::io::Error::other("the answer was cut short");
    let (head, body) = raw.split_once("\r\n\r\n").ok_or_else(cut)?;
    let status = head.split(' ').nth(1).and_then(|s| s.parse().ok());
    let answer = Answer {
        status: status.ok_or_else(cut)?,
        head: head.to_owned(),
        body: body.to_owned(),
    };
    let length = answer.header("content-length").map(str::parse::<usize>);
    match length {
        Some(Ok(length)) if method != "HEAD" && length != body.len() => Err(cut()),
        _ => Ok(answer),
    }
}

#[derive(Debug, PartialEq)]
pub struct Event {
    pub name: String,
    pub id: i64,
    pub data: Value,
}

/// An open live feed.
pub struct Feed(BufReader<TcpStream>);

impl Feed {
    pub fn open(server: &Server, path: &str, headers: &[&str]) -> Self {
        let stream = open(&server.host, "GET", path, headers, None).expect("connect");
        let mut feed = Self(BufReader::new(stream));
        let head = feed.line().expect("a status");
        assert!(head.contains(" 200 "), "{head}");
        while !feed.line().expect("the headers").is_empty() {}
        feed
    }

    fn line(&mut self) -> Option<String> {
        let mut line = String::new();
        let read = self.0.read_line(&mut line).expect("read the feed");
        (read > 0).then(|| line.trim_end().to_owned())
    }

    /// The next event, or `None` once the server has ended the feed.
    pub fn next(&mut self) -> Option<Event> {
        let (mut name, mut id) = (None, None);
        loop {
            // Lines that belong to the transfer have none of these in front.
            let line = self.line()?;
            if let Some(value) = line.strip_prefix("event: ") {
                name = Some(value.to_owned());
            } else if let Some(value) = line.strip_prefix("id: ") {
                id = value.parse().ok();
            } else if let Some(value) = line.strip_prefix("data: ") {
                return Some(Event {
                    name: name.expect("a name comes first"),
                    id: id.expect("an id comes first"),
                    data: serde_json::from_str(value).expect("JSON"),
                });
            }
        }
    }

    pub fn expect(&mut self, name: &str) -> Event {
        let event = self.next().expect("the feed is open");
        assert_eq!(event.name, name, "{event:?}");
        event
    }
}

/// An empty repository in a home of the tests, for what has to look at one.
pub fn empty_repository(home: &Home) -> String {
    let folder = home.path("repo");
    let made = std::process::Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .arg(&folder)
        .status();
    assert!(made.expect("run git").success());
    folder.display().to_string()
}

/// A worksite as an address names it.
pub fn in_address(worksite: &str) -> String {
    worksite.replace('/', "%2F")
}
