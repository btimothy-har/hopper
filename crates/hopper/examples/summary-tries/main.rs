//! Tries the summary for the person on a real model, on made-up channels, and counts what it misses. It costs money and
//! needs an engine that is set up, so no check runs it. README.md beside it says how, and has the numbers.
//!
//! Each try has a home of its own in a temporary folder, with Hopper's own server on it. The posts are written into its
//! store an hour old, so the server finds the channel due when it starts. The server itself has nothing from the person,
//! as in a test. Only the engine does: it runs in the environment that the login shell sets up, and the profile in the
//! try's home names the person's own home there, where the engine is set up.

use hopper_domain::channel_summaries::Point;
use hopper_domain::{AgentId, Caller, FloorId, WorksiteKey};
use hopper_protocol::{AddWorksite, ChannelSummary, OpenChannel, WritePost};
use hopper_rig::Apart;
use hopper_store::Store;
use serde_json::json;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How many tries run at once.
const AT_ONCE: usize = 6;
/// The run itself may take five minutes.
const COMES_WITHIN: Duration = Duration::from_secs(6 * 60);
const HOUR: i64 = 60 * 60 * 1000;

/// One thing in the key.
struct Expected {
    /// Whether it waits on the person. Otherwise it may be named or left out.
    waits: bool,
    post: i64,
    /// One of these is in the line that means it, in small letters.
    words: Vec<String>,
}

/// Posts that come together, and the key of what waits after them.
#[derive(Default)]
struct Stretch {
    posts: Vec<(bool, String)>,
    key: Vec<Expected>,
}

struct Channel {
    name: String,
    stretches: Vec<Stretch>,
}

fn read(path: &Path) -> Channel {
    let text = std::fs::read_to_string(path).expect("a channel");
    let mut channel = Channel {
        name: String::new(),
        stretches: vec![Stretch::default()],
    };
    let mut count = 0;
    for line in text.lines() {
        let stretch = channel.stretches.last_mut().expect("one");
        if line.starts_with('#') || matches!(line, "key:" | "none") {
        } else if let Some(name) = line.strip_prefix("channel: ") {
            name.clone_into(&mut channel.name);
        } else if line == "posts:" {
            channel.stretches.push(Stretch::default());
        } else if let Some(more) = line.strip_prefix("  ") {
            let (_, post) = stretch.posts.last_mut().expect("a post");
            write!(post, "\n{more}").expect("a string");
        } else if let Some((kind @ ("waits" | "may"), rest)) = line.split_once(' ') {
            let (post, rest) = rest.split_once(" /").expect("a post and its words");
            let (words, _) = rest.split_once('/').expect("an end of the words");
            stretch.key.push(Expected {
                waits: kind == "waits",
                post: post.parse().expect("a number"),
                words: words.split('|').map(str::to_lowercase).collect(),
            });
        } else {
            let (head, said) = line.split_once(": ").expect("a post");
            let (number, who) = head.split_once(' ').expect("a number and a letter");
            count += 1;
            assert_eq!(number, count.to_string(), "{}", path.display());
            stretch.posts.push((who == "P", said.to_owned()));
        }
    }
    channel
}

/// How a summary compares with the key.
#[derive(Default)]
struct Score {
    waits: usize,
    missing: Vec<String>,
    extra: Vec<String>,
    wrong_post: Vec<String>,
}

fn score(key: &[Expected], waiting: &[Point]) -> Score {
    let mut left: Vec<&Point> = waiting.iter().collect();
    let mut found = Score::default();
    let says = |point: &Point, expected: &Expected| {
        let text = point.text.to_lowercase();
        expected.words.iter().any(|word| text.contains(word))
    };
    let mut unmatched = Vec::new();
    // The right post first, so that a line on something near it does not take its place.
    for expected in key {
        let at = left
            .iter()
            .position(|point| point.post == expected.post && says(point, expected));
        match at {
            Some(at) => drop(left.remove(at)),
            None => unmatched.push(expected),
        }
        found.waits += usize::from(expected.waits);
    }
    for expected in unmatched {
        let named = format!("{} ({})", expected.post, expected.words[0]);
        match left.iter().position(|point| says(point, expected)) {
            Some(at) => {
                let point = left.remove(at);
                found.wrong_post.push(format!("{named} as {}", point.post));
            }
            None if expected.waits => found.missing.push(named),
            None => {}
        }
    }
    found.extra = left
        .iter()
        .map(|point| format!("{}: {}", point.post, point.text))
        .collect();
    found
}

/// Ends with the try, whatever becomes of it.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Home {
    folder: PathBuf,
    apart: Apart,
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Home {
    fn new(name: &str, model: &str, effort: &str) -> Self {
        let path = std::env::temp_dir().join(format!("hopper-try-{}-{name}", std::process::id()));
        std::fs::create_dir_all(path.join("config")).expect("a folder");
        std::fs::create_dir_all(path.join("state")).expect("a folder");
        let engine = hopper_omp::Recipe::NAME;
        let settings = json!({
            "port": 0,
            "engines": {"foreman": engine},
            "models": {engine: {"summary": {"model": model, "effort": effort}}},
        });
        let file = path.join("config/settings.json");
        std::fs::write(file, settings.to_string()).expect("write");
        let apart = Apart::new(&[&path], &path, &[]);
        let own = |name| std::env::var(name).expect("a variable of the person's");
        let profile = format!("export HOME='{}' PATH='{}'\n", own("HOME"), own("PATH"));
        std::fs::write(Path::new(&apart.vars()["HOME"]).join(".profile"), profile).expect("write");
        Self {
            folder: path,
            apart,
        }
    }

    fn store(&self) -> Store {
        Store::open(&self.folder.join("state/hopper.db")).expect("a store")
    }

    fn serve(&self) -> Server {
        // The examples are in a folder beside the binary.
        let own = std::env::current_exe().expect("this program");
        let program = own.ancestors().nth(2).expect("a folder").join("hopper");
        let mut server = self.apart.command(program);
        server
            .arg("serve")
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Server(server.spawn().expect("start the server: build it first"))
    }

    /// The lines of the log from `from` on that are about summaries.
    fn log(&self, from: usize) -> Vec<String> {
        let files = std::fs::read_dir(self.folder.join("state/logs"));
        let files = files.into_iter().flatten().flatten();
        let all: String = files
            .filter_map(|file| std::fs::read_to_string(file.path()).ok())
            .collect();
        all.lines()
            .filter(|line| line.contains("the summary of a channel for the person"))
            .skip(from)
            .map(str::to_owned)
            .collect()
    }
}

/// The number after `name=` in a line of the log.
fn number(line: &str, name: &str) -> u64 {
    line.split(' ')
        .find_map(|word| word.strip_prefix(name)?.strip_prefix('=')?.parse().ok())
        .unwrap_or(0)
}

fn shown(summary: &ChannelSummary) -> String {
    let mut text = format!("  context: {}\n", summary.says.context);
    for (part, points) in [
        ("waiting", &summary.says.waiting),
        ("recap", &summary.says.recap),
        ("decided", &summary.says.decided),
    ] {
        writeln!(text, "  {part}:").expect("a string");
        for point in points {
            writeln!(text, "    [{}] {}", point.post, point.text).expect("a string");
        }
    }
    text
}

/// One channel from its first post to its last. Answers with a line for each run, and what was written.
fn try_one(channel: &Channel, n: usize, model: &str, effort: &str) -> (Vec<String>, String) {
    let home = Home::new(&format!("{}-{n}", channel.name), model, effort);
    let store = home.store();
    let worksite = WorksiteKey::parse("/work/made-up").expect("a worksite");
    let wanted = AddWorksite {
        key: worksite.clone(),
        label: None,
    };
    store
        .add_worksite(&Caller::Human, &wanted, 1)
        .expect("a worksite");
    let foreman = Caller::Foreman {
        agent: AgentId::mint(1),
        floor: FloorId::mint(1),
    };
    let recorded = store.record_floor(&FloorId::mint(1), &worksite, &AgentId::mint(1), 1);
    recorded.expect("a floor");
    let wanted = OpenChannel {
        worksite,
        name: channel.name.clone(),
    };
    let id = store
        .open_channel(&Caller::Human, &wanted, 1)
        .expect("a channel")
        .id;

    let (mut rows, mut written, mut last, mut seen) = (Vec::new(), String::new(), 0, 0);
    for (stretch, at) in channel.stretches.iter().zip(1..) {
        for (by_person, text) in &stretch.posts {
            let caller = if *by_person { &Caller::Human } else { &foreman };
            let post = WritePost {
                text: text.clone(),
                key: None,
                mentions: vec![],
                attachments: vec![],
            };
            let post = store.write_post(caller, id, &post, hopper_server::now() - HOUR);
            last += 1;
            assert_eq!(
                post.expect("a post").id,
                last,
                "the key counts the posts from 1"
            );
        }
        let started = Instant::now();
        let server = home.serve();
        let summary = loop {
            let read = store
                .channel_summary(&Caller::Human, id)
                .expect("reads")
                .summary;
            let log = home.log(seen);
            if log.iter().any(|line| line.contains(" failed ")) {
                break Err(log.join("\n"));
            }
            // The log has what it used right after the summary is kept.
            if let Some(summary) = read.filter(|s| s.through == last && !log.is_empty()) {
                break Ok(summary);
            }
            if started.elapsed() > COMES_WITHIN {
                break Err("nothing came".to_owned());
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        drop(server);
        let log = home.log(seen);
        seen += log.len();
        let sum = |name| log.iter().map(|line| number(line, name)).sum::<u64>();
        let tokens_in = sum("input") + sum("cache_read") + sum("cache_write");
        let name = format!("{} {at}, try {n}", channel.name);
        let took = started.elapsed().as_secs();
        let (cells, what) = match &summary {
            Ok(summary) => {
                let found = score(&stretch.key, &summary.says.waiting);
                let mut what = shown(summary);
                for (label, all) in [
                    ("MISSING", &found.missing),
                    ("EXTRA", &found.extra),
                    ("WRONG POST", &found.wrong_post),
                ] {
                    for one in all {
                        writeln!(what, "  {label} {one}").expect("a string");
                    }
                }
                let cells = format!(
                    "{} | {} | {} | {} | {} | no",
                    found.waits,
                    summary.says.waiting.len(),
                    found.missing.len(),
                    found.extra.len(),
                    found.wrong_post.len()
                );
                (cells, what)
            }
            Err(why) => (
                "- | - | - | - | - | yes".to_owned(),
                format!("  THROWN AWAY {why}\n"),
            ),
        };
        rows.push(format!(
            "| {name} | {cells} | {tokens_in} | {} | {took} |",
            sum("output")
        ));
        write!(written, "== {name}\n{what}\n").expect("a string");
    }
    (rows, written)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, effort, tries, only @ ..] = args.as_slice() else {
        eprintln!("usage: summary-tries MODEL EFFORT TRIES [CHANNEL...]");
        std::process::exit(2);
    };
    let tries: usize = tries.parse().expect("how many tries");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/summary-tries/channels");
    let files = std::fs::read_dir(folder).expect("the channels");
    let mut channels: Vec<Channel> = files
        .map(|file| read(&file.expect("a file").path()))
        .collect();
    channels.retain(|channel| only.is_empty() || only.contains(&channel.name));
    channels.sort_by(|a, b| a.name.cmp(&b.name));
    let all: Vec<(&Channel, usize)> = channels
        .iter()
        .flat_map(|channel| (1..=tries).map(move |n| (channel, n)))
        .collect();
    let next = Mutex::new(all.iter().enumerate());
    let done = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE {
            scope.spawn(|| {
                loop {
                    let taken = next.lock().expect("the list").next();
                    let Some((place, (channel, n))) = taken else {
                        return;
                    };
                    let came = try_one(channel, *n, model, effort);
                    done.lock().expect("the list").push((place, came));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("the list");
    done.sort_by_key(|(place, _)| *place);
    for (_, (_, written)) in &done {
        println!("{written}");
    }
    println!(
        "| Run | Waits | Listed | Missing | Does not wait | Wrong post | Thrown away | Tokens in | Tokens out | Seconds |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for (_, (rows, _)) in &done {
        println!("{}", rows.join("\n"));
    }
}
