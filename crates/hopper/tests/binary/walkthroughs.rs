//! Walkthroughs on the built server, as a browser and as an agent meet them. Where a test is not about making one, it
//! writes it into the store.

use crate::agents::{Crew, foreman, operator, posts};
use crate::files;
use crate::machine::{Answer, Feed, Server, in_address, send};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::walkthroughs::{ChangeKind, File, FileChange, Part};
use hopper_domain::{AgentId, Caller, JobId};
use hopper_protocol::read_draft;
use hopper_server::now;
use hopper_store::{CopyRecord, NewWalkthrough};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SVG: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>";
const PAGE: &[u8] = b"<html><script>alert(1)</script></html>";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot much of an image\xff\x00";

/// A browser that is signed in.
struct Browser<'a> {
    server: &'a Server,
    cookie: String,
}

impl<'a> Browser<'a> {
    fn new(server: &'a Server, crew: &Crew) -> Self {
        let cookie = format!("Cookie: {}", server.browser(&crew.home));
        Self { server, cookie }
    }

    fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Answer {
        let host = &self.server.host;
        let own = format!("Origin: http://{host}");
        send(host, method, path, &[&self.cookie, &own], body).expect("an answer")
    }

    fn good(&self, method: &str, path: &str, body: Option<&Value>) -> Value {
        let answer = self.ask(method, path, body);
        assert_eq!(answer.status, 200, "{method} {path}: {}", answer.body);
        answer.json()
    }

    fn get(&self, path: &str) -> Value {
        self.good("GET", path, None)
    }
}

fn caller(crew: &Crew, agent: &AgentId) -> Caller {
    crew.store().caller_for_agent(agent).expect("a caller")
}

/// Has an agent make a walkthrough of ticket 1, with a page, a picture, and one of two changed files.
fn walk(crew: &Crew, by: &AgentId) {
    let payload = json!({"title": "Thumbnails are made once", "stops": [
        {"title": "The second visit is fast", "words": "It is kept.", "show": [
            {"kind": "table", "name": "Time for one page", "versions": [
                {"name": "Before", "text": "visit,ms\nfirst,820\nsecond,790"},
                {"name": "Now", "text": "visit,ms\nfirst,820\nsecond,31"}]},
            {"kind": "code", "file": "src/thumbs.py"},
        ]},
        {"title": "It looks the same", "show": [
            {"kind": "page", "file": "try it/page.html"},
            {"kind": "pictures", "steps": [{"file": "one.svg"}, {"file": "two.png"}]},
        ]},
    ]});
    let file = |name: &str, content: &[u8]| File {
        name: name.into(),
        content: content.into(),
    };
    let change = |path: &str, kind, line: &str| FileChange {
        path: path.into(),
        was: None,
        kind,
        added: 1,
        removed: 0,
        cut: None,
        parts: vec![Part {
            now: 1,
            before: 1,
            lines: vec![line.into()],
        }],
    };
    let new = NewWalkthrough {
        ticket: TicketNumber(1),
        draft: &read_draft(&payload.to_string()).expect("a draft"),
        files: &[
            file("try it/page.html", PAGE),
            file("one.svg", SVG),
            file("two.png", PNG),
        ],
        changes: vec![
            change("README.md", ChangeKind::New, "+Read me"),
            change("src/thumbs.py", ChangeKind::Changed, "+return sha256(p)"),
        ],
        shows: None,
        key: None,
    };
    let (_, told) = crew
        .store()
        .make_walkthrough(&caller(crew, by), new, now())
        .expect("made");
    assert_eq!(told, Vec::<String>::new());
}

/// The address of something about W1, in the only worksite there is.
fn w1(server: &Server, rest: &str) -> String {
    format!("/api/v1/walkthroughs/1{rest}?{}", inside(server))
}

fn inside(server: &Server) -> String {
    let worksites = server.get("/api/v1/worksites");
    let key = worksites["worksites"][0]["key"].as_str().expect("a key");
    format!("worksite={}", in_address(key))
}

/// Row 2 of the table, as it is now.
fn on_the_table(text: &str) -> Value {
    let row = json!({"words": "second", "number": 2});
    let at = json!({"first": row, "last": row});
    json!({"place": {"on": "thing", "stop": 1, "thing": 1, "version": 2, "at": at}, "text": text})
}

fn on_the_diff(text: &str) -> Value {
    json!({"place": {"on": "file", "path": "README.md", "stop": null, "at": null}, "text": text})
}

const ON_THE_TABLE: &str = "Stop 1, \"Time for one page\", Now, row 2 \"second\"";

#[test]
fn a_walkthrough_is_found_and_read() {
    let crew = Crew::new();
    walk(&crew, &operator());
    let server = crew.home.serve();
    let (browser, inside) = (Browser::new(&server, &crew), inside(&server));

    let list = |more: &str| browser.get(&format!("/api/v1/walkthroughs?{inside}{more}"));
    let all = list("");
    let one = &all["walkthroughs"][0];
    assert_eq!(
        (
            &one["number"],
            &one["title"],
            &one["stop_count"],
            &one["newer"]
        ),
        (
            &json!(1),
            &json!("Thumbnails are made once"),
            &json!(2),
            &Value::Null
        )
    );
    assert_eq!(
        (&one["ticket"]["number"], &one["ticket"]["title"]),
        (&json!(1), &json!("Work"))
    );
    assert_eq!(all["more"], false);
    for (more, count) in [
        ("&search=thumbnale", 1),
        ("&search=W1", 1),
        ("&search=harbour", 0),
        ("&ticket=1", 1),
        ("&ticket=2", 0),
        ("&limit=1", 1),
    ] {
        let found = list(more);
        let found = found["walkthroughs"].as_array().expect("a list");
        assert_eq!(found.len(), count, "{more}");
    }
    for more in ["&limit=0", "&limit=501", "&other=1"] {
        let path = format!("/api/v1/walkthroughs?{inside}{more}");
        browser.ask("GET", &path, None).refused(400, "invalid");
    }

    let whole = browser.get(&w1(&server, ""));
    assert_eq!(whole["walkthrough"], *one);
    assert_eq!(whole["stops"][0]["show"][0]["versions"][1]["name"], "Now");
    assert_eq!(whole["comments"], json!([]));
    let files = whole["files"].as_array().expect("files");
    let files: Vec<_> = files
        .iter()
        .map(|file| (&file["name"], &file["type"]))
        .collect();
    let wanted = [
        (&json!("one.svg"), &json!("image/svg+xml")),
        (&json!("try it/page.html"), &json!("text/plain")),
        (&json!("two.png"), &json!("image/png")),
    ];
    assert_eq!(files, wanted);
    // Nobody showed the first one, and that can be seen.
    let changes = whole["changes"].as_array().expect("changes");
    let changes: Vec<_> = changes
        .iter()
        .map(|file| (&file["path"], &file["stop"]))
        .collect();
    let wanted = [
        (&json!("README.md"), &Value::Null),
        (&json!("src/thumbs.py"), &json!(1)),
    ];
    assert_eq!(changes, wanted);

    let diff = browser.get(&w1(&server, "/diff"));
    assert_eq!(diff["files"].as_array().expect("files").len(), 2);
    let path = format!("{}&path=src/thumbs.py", w1(&server, "/diff"));
    let diff = browser.get(&path);
    assert_eq!(
        diff["files"][0]["parts"][0]["lines"],
        json!(["+return sha256(p)"])
    );
    assert_eq!(diff["files"].as_array().expect("files").len(), 1);
    for path in [
        format!("{}&path=other.py", w1(&server, "/diff")),
        format!("{}&name=other.png", w1(&server, "/file")),
        format!("/api/v1/walkthroughs/2?{inside}"),
        format!("/api/v1/walkthroughs/x?{inside}"),
    ] {
        browser.ask("GET", &path, None).refused(404, "not_found");
    }
}

#[test]
fn a_file_of_a_walkthrough_cannot_run_as_a_page() {
    let crew = Crew::new();
    walk(&crew, &operator());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    for (name, kind, content, saved_as) in [
        (
            "try%20it/page.html",
            "text/plain; charset=utf-8",
            PAGE,
            "page.html",
        ),
        ("one.svg", "image/svg+xml", SVG, "one.svg"),
        ("two.png", "image/png", PNG, "two.png"),
    ] {
        let path = format!("{}&name={name}", w1(&server, "/file"));
        let got = files::ask(&server, "GET", &path, &browser.cookie, b"");
        assert_eq!((got.status, got.body.as_slice()), (200, content));
        let saved = format!("attachment; filename*=UTF-8''{saved_as}");
        for (header, value) in [
            ("content-type", kind),
            ("content-disposition", saved.as_str()),
            ("x-content-type-options", "nosniff"),
            (
                "content-security-policy",
                "default-src 'none'; frame-ancestors 'none'; sandbox",
            ),
            ("cross-origin-resource-policy", "same-origin"),
            ("cache-control", "no-store"),
        ] {
            assert_eq!(got.header(header), value, "{name}");
        }
    }
}

#[test]
fn a_comment_is_kept_in_one_browser_and_sent_from_another() {
    let crew = Crew::new();
    walk(&crew, &operator());
    let server = crew.home.serve();
    let (phone, desk) = (Browser::new(&server, &crew), Browser::new(&server, &crew));
    assert_ne!(phone.cookie, desk.cookie);
    let mut feed = Feed::open(&server, "/api/v1/changes", &[&desk.cookie]);
    feed.expect("ready");
    let keep = w1(&server, "/comments");
    let at = |number: u64| w1(&server, &format!("/comments/{number}"));
    let whole = || desk.get(&w1(&server, ""));

    let mut wanted = on_the_table("Is it so in winter?");
    wanted["key"] = json!("k-1");
    let kept = phone.good("POST", &keep, Some(&wanted));
    assert_eq!(
        (&kept["number"], &kept["label"], &kept["sent_at"]),
        (&json!(1), &json!(ON_THE_TABLE), &Value::Null)
    );
    assert_eq!(phone.good("POST", &keep, Some(&wanted)), kept);
    assert_eq!(whole()["comments"], json!([kept]));
    assert_eq!(whole()["walkthrough"]["unsent"], 1);
    let change = feed.expect("change").data;
    assert_eq!(change["type"], "walkthrough_changed", "{change}");

    desk.good("POST", &keep, Some(&on_the_diff("Say more.")));
    phone.good("POST", &keep, Some(&on_the_diff("Never mind.")));
    let changed = desk.good("PATCH", &at(1), Some(&json!({"text": "And in winter?"})));
    assert_eq!(changed["text"], "And in winter?");
    assert_eq!(desk.ask("DELETE", &at(3), None).status, 204);
    desk.ask("DELETE", &at(3), None).refused(404, "not_found");
    let odd = json!({"place": {"on": "stop", "stop": 9}, "text": "x"});
    desk.ask("POST", &keep, Some(&odd)).refused(400, "invalid");

    let sent = desk.good("POST", &w1(&server, "/send"), None);
    let brought = || {
        let ticket = desk.get(&format!("/api/v1/tickets/1?{}", inside(&server)));
        let posts = desk.get(&format!(
            "/api/v1/conversations/{}/posts",
            ticket["conversation_id"]
        ));
        let posts = posts["posts"].as_array().expect("posts").clone();
        let brought = posts.into_iter().map(|post| post["comments"].clone());
        brought
            .filter(|comments| !comments.is_null())
            .collect::<Vec<_>>()
    };
    let once = [json!({"walkthrough": 1, "comments": [1, 2]})];
    assert_eq!(brought(), once);
    assert_eq!(phone.good("POST", &w1(&server, "/send"), None), sent);
    assert_eq!(brought(), once);
    let sent = sent["comments"].as_array().expect("comments");
    let texts: Vec<_> = sent.iter().map(|one| &one["text"]).collect();
    assert_eq!(texts, ["And in winter?", "Say more."]);
    assert!(sent.iter().all(|one| one["sent_at"].is_i64()));
    assert_eq!(phone.get(&w1(&server, ""))["walkthrough"]["sent"], 2);
    let late = json!({"text": "Too late"});
    phone
        .ask("PATCH", &at(1), Some(&late))
        .refused(409, "conflict");
    phone.ask("DELETE", &at(1), None).refused(409, "conflict");

    // An agent answers, and the person reads it.
    let answer = json!({"place": {"on": "comment", "number": 1}, "text": "Yes."});
    let answer = serde_json::from_value(answer).expect("a comment");
    let (store, by) = (crew.store(), caller(&crew, &operator()));
    let Caller::Operator { worksite, .. } = &by else {
        panic!("not an operator")
    };
    let number = hopper_domain::walkthroughs::WalkthroughNumber(1);
    store
        .write_comment(&by, worksite, number, &answer, now())
        .expect("answer");
    assert_eq!(whole()["walkthrough"]["unread"], 1);
    let all = || phone.get("/api/v1/walkthroughs?limit=1");
    assert_eq!(
        (&all()["more"], &all()["unread"]),
        (&json!(false), &json!(1))
    );
    let through = json!({"through": 4});
    let read = phone.ask("POST", &w1(&server, "/read"), Some(&through));
    assert_eq!(read.status, 204, "{}", read.body);
    let now = whole();
    assert_eq!(
        (
            &now["walkthrough"]["unread"],
            &now["walkthrough"]["read_through"]
        ),
        (&json!(0), &json!(4))
    );
}

#[test]
fn nobody_gets_any_of_it_without_a_sign_in() {
    let mut crew = Crew::new();
    walk(&crew, &operator());
    crew.enlist(&operator());
    let server = crew.home.serve();
    let (edit, read) = (json!({"text": "x"}), json!({"through": 1}));
    let keep = on_the_table("x");
    for (method, rest, more, body) in [
        ("GET", "", "", None),
        ("GET", "/file", "&name=two.png", None),
        ("GET", "/diff", "", None),
        ("POST", "/comments", "", Some(&keep)),
        ("PATCH", "/comments/1", "", Some(&edit)),
        ("DELETE", "/comments/1", "", None),
        ("POST", "/send", "", None),
        ("POST", "/read", "", Some(&read)),
    ] {
        let path = format!("{}{more}", w1(&server, rest));
        let answer = send(&server.host, method, &path, &[], body).expect("an answer");
        answer.refused(401, "unauthorized");
    }
    let list = format!("/api/v1/walkthroughs?{}", inside(&server));
    server.plain("GET", &list, &[]).refused(401, "unauthorized");
    // An agent's key opens the agents' routes and none of these.
    let got = crew.ask(&server, &w1(&server, "/send"), &json!({}));
    got.refused(403, "forbidden");
}

#[test]
fn an_agent_is_handed_the_comments_themselves() {
    let mut crew = Crew::new();
    walk(&crew, &operator());
    crew.enlist(&operator());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    let keep = |wanted: &Value| browser.good("POST", &w1(&server, "/comments"), Some(wanted));
    let send = || browser.good("POST", &w1(&server, "/send"), None);

    keep(&on_the_table("Is it so\nin winter?"));
    keep(&on_the_diff("Say more."));
    let before = crew.tool(&server, "none", "read_posts", json!({}));
    assert!(before.1.contains("no new posts"), "{before:?}");
    send();
    let words = format!(
        "Comments 1 and 2 on W1.\n\nOn W1, \"Thumbnails are made once\":\n1. {ON_THE_TABLE}: Is it so\n   in winter?\n\
         2. README.md: Say more."
    );
    let next = crew
        .ask(&server, "/agent/v1/next", &json!({"holding": []}))
        .json();
    let told = next["text"].as_str().expect("a post");
    assert!(told.contains(&words), "{told}");
    let taken = json!({"mark": next["mark"]});
    assert_eq!(crew.ask(&server, "/agent/v1/taken", &taken).status, 200);
    let none = crew.tool(&server, "over", "read_posts", json!({}));
    assert!(none.1.contains("no new posts"), "it is told once: {none:?}");

    keep(&on_the_table("And at night?"));
    send();
    let (worked, new) = crew.tool(&server, "new", "read_posts", json!({}));
    let words = format!(
        "Comment 3 on W1.\n\nOn W1, \"Thumbnails are made once\":\n3. {ON_THE_TABLE}: And at night?"
    );
    assert!(worked && new.contains(&words), "{new}");

    // Where it stands, too.
    let (worked, page) = crew.tool(&server, "page", "read_posts", json!({"ticket": 1}));
    assert!(worked, "{page}");
    let page: Value = serde_json::from_str(page.lines().next().expect("a page")).expect("JSON");
    let posts = page["posts"].as_array().expect("posts");
    let brought = posts.iter().filter(|post| !post["comments"].is_null());
    let brought: Vec<_> = brought
        .map(|post| (&post["id"], &post["comments"]))
        .collect();
    let (id, comments) = brought[1];
    let wanted = json!({
        "walkthrough": "W1",
        "title": "Thumbnails are made once",
        "comments": [{"number": 3, "place": ON_THE_TABLE, "text": "And at night?"}],
    });
    assert_eq!((brought.len(), comments), (2, &wanted));
    let (worked, one) = crew.tool(&server, "one", "read_posts", json!({"post": id}));
    assert!(worked && one.contains("And at night?"), "{one}");
}

#[test]
fn the_foreman_hears_of_comments_once_the_job_is_closed() {
    let mut crew = Crew::new();
    walk(&crew, &operator());
    let store = crew.store();
    let closed = store.close_agent(&Caller::Human, &operator(), None, now());
    closed.expect("closed");
    crew.enlist(&foreman());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    browser.good(
        "POST",
        &w1(&server, "/comments"),
        Some(&on_the_diff("Say more.")),
    );
    browser.good("POST", &w1(&server, "/send"), None);
    let (_, new) = crew.tool(&server, "new", "read_posts", json!({}));
    assert!(new.contains("1. README.md: Say more."), "{new}");
}

/// The person reads at the comment, and sees nothing of an answer in the ticket.
#[test]
fn an_agent_is_told_to_answer_comments_at_the_comment() {
    let mut crew = Crew::new();
    walk(&crew, &operator());
    crew.enlist(&operator());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    let comment = |words: &str| {
        browser.good("POST", &w1(&server, "/comments"), Some(&on_the_diff(words)));
        browser.good("POST", &w1(&server, "/send"), None);
    };
    let ticket = server.get("/api/v1/conversations");
    let ticket = ticket["conversations"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|one| one["kind"] == "ticket")
        .expect("the ticket's")["id"]
        .clone();
    let post = |words: &str| {
        let path = format!("/api/v1/conversations/{ticket}/posts");
        let post = json!({"text": words, "mentions": [operator().as_str()]});
        browser.good("POST", &path, Some(&post));
    };
    let handed = |crew: &Crew| {
        let next = crew.ask(&server, "/agent/v1/next", &json!({"holding": []}));
        let next = next.json();
        let taken = json!({"mark": next["mark"]});
        assert_eq!(crew.ask(&server, "/agent/v1/taken", &taken).status, 200);
        let words = next["text"].as_str().expect("a post").to_owned();
        (words, next["mark"].clone())
    };
    let silent = |crew: &Crew, mark: Value| {
        let ended = json!({"turn": "t", "posts": [mark], "how": "finished", "answer": null});
        let answer = crew.ask(&server, "/agent/v1/turn-ended", &ended);
        assert_eq!(answer.status, 200);
    };
    let at_comment =
        "(Answer each comment with comment_on_walkthrough, and not with post or in this chat.)";
    let with_post = "(Answer it there with post, and not in this chat.)";

    comment("Say more.");
    let (told, mark) = handed(&crew);
    assert!(told.contains(at_comment), "{told}");
    silent(&crew, mark);
    let (told, _) = handed(&crew);
    assert!(
        told.contains("answer each comment with comment_on_walkthrough"),
        "{told}"
    );

    post("And the ticket?");
    let (told, mark) = handed(&crew);
    assert!(
        !told.contains(at_comment) && !told.contains(with_post),
        "{told}"
    );
    silent(&crew, mark);
    let (told, _) = handed(&crew);
    assert!(told.contains("answer there with post"), "{told}");

    // An answer at the comment is an answer to the post that brought it, so nothing follows.
    comment("Why?");
    let (_, mark) = handed(&crew);
    let answer = json!({"number": 1, "answers": 2, "text": "It is kept."});
    assert!(crew.tool(&server, "a", "comment_on_walkthrough", answer).0);
    silent(&crew, mark);
    let (_, new) = crew.tool(&server, "after", "read_posts", json!({}));
    assert!(!new.contains("without a word"), "{new}");

    // The Job is open and holds nothing, as after it finished its ticket. Only it answers.
    crew.enlist(&foreman());
    let (_, new) = crew.tool(&server, "new", "read_posts", json!({}));
    assert!(
        new.contains("has the comments too") && !new.contains(at_comment),
        "{new}"
    );
    assert!(
        new.contains(with_post),
        "the plain post keeps its line: {new}"
    );
}

#[test]
fn a_foreman_answers_comments_on_its_own_walkthrough_at_the_comment() {
    let mut crew = Crew::new();
    walk(&crew, &foreman());
    crew.enlist(&foreman());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    let wanted = on_the_diff("Say more.");
    browser.good("POST", &w1(&server, "/comments"), Some(&wanted));
    browser.good("POST", &w1(&server, "/send"), None);
    let line =
        "(Answer each comment with comment_on_walkthrough, and not with post or in this chat.)";
    let (_, new) = crew.tool(&server, "new", "read_posts", json!({}));
    assert!(new.contains(line), "{new}");
    let (_, page) = crew.tool(&server, "page", "read_posts", json!({"ticket": 1}));
    assert!(!page.contains("post, and not in this chat"), "{page}");
}

pub fn git(folder: &Path, args: &[&str]) {
    let who = [
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "-c",
        "commit.gpgsign=false",
    ];
    let mut git = Command::new("git");
    git.args(who).args(args).current_dir(folder);
    git.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null");
    let done = git.output().expect("git runs");
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

/// Gives the operator a working copy with a change in it, and writes a payload beside it. Answers with its folder.
fn work(crew: &Crew) -> PathBuf {
    let (main, copy) = (crew.home.path("repo"), crew.home.path("copy"));
    fs::write(main.join("thumbs.py"), "def key(p):\n    return name\n").expect("write");
    git(&main, &["add", "-A"]);
    git(&main, &["commit", "-q", "-m", "x"]);
    let path = copy.display().to_string();
    git(&main, &["worktree", "add", "-q", "-b", "job/x", &path]);
    fs::write(
        copy.join("thumbs.py"),
        "def key(p):\n    return sha256(p)\n",
    )
    .expect("write");
    let record = CopyRecord {
        path,
        branch: "job/x".into(),
        base: "refs/heads/main".into(),
        subfolder: None,
    };
    let kept = crew.store().keep_copy(&JobId::mint(3), &record, None, 2);
    kept.expect("a copy");

    let folder = crew.home.path("walk");
    fs::create_dir(&folder).expect("a folder");
    let rows: String = (1..=5000)
        .map(|n| format!("visit {n},{}\n", n * 7))
        .collect();
    fs::write(folder.join("times.csv"), format!("visit,ms\n{rows}")).expect("write");
    fs::write(folder.join("log.txt"), "made 40\nkept 40\nmade 0\n").expect("write");
    let payload = json!({"title": "Thumbnails are made once", "stops": [
        {"title": "The second visit is fast", "words": "Why.\n\n(A) Kept.\n\n(B) Nowhere.\n\n(C) Made.", "show": [
            {"kind": "table", "name": "Times", "from": "Measured", "file": "times.csv", "points": {"A": "visit 2"}},
            {"kind": "text", "name": "Two visits", "file": "log.txt", "points": {"C": "made"}},
            {"kind": "code", "name": "The key", "file": "thumbs.py", "lines": "2"},
        ]},
        {"title": "Nothing else changed"},
    ]});
    fs::write(folder.join("walkthrough.json"), payload.to_string()).expect("write");
    folder
}

#[test]
fn an_agent_makes_one_and_hears_what_does_not_fit() {
    let mut crew = Crew::new();
    let folder = work(&crew);
    crew.enlist(&operator());
    let server = crew.home.serve();
    let ticket = server.get(&format!("/api/v1/tickets/1?{}", inside(&server)));
    let conversation = ticket["conversation_id"].as_i64().expect("an id");
    let before = posts(&server, conversation);
    let make = |call: &str, folder: &Value| {
        let wanted = json!({"ticket": 1, "folder": folder});
        crew.tool(&server, call, "make_walkthrough", wanted)
    };

    let (worked, why) = make("relative", &json!("walk"));
    assert!(!worked && why.contains("the full path"), "{why}");
    let log = folder.join("log.txt");
    let content = fs::read(&log).expect("read");
    fs::remove_file(&log).expect("remove");
    let (worked, why) = make("missing", &json!(folder));
    assert!(
        !worked && why.contains("the file log.txt is not beside"),
        "{why}"
    );
    fs::write(&log, content).expect("write");

    let first = make("one", &json!(folder));
    let (worked, said) = &first;
    assert!(*worked && said.starts_with("Made as W1."), "{said}");
    assert!(
        said.contains("The diff has 1 file: your work in progress."),
        "{said}"
    );
    for wanted in [
        "stop 1: (B) has no place",
        "stop 1, thing 2: the place of (C) stands there 2 times, and the first one counts",
    ] {
        assert!(said.contains(wanted), "{said}");
    }
    assert!(!said.contains("(A)"), "{said}");
    assert_eq!(make("one", &json!(folder)).1, *said, "it is the same call");
    let found = crew.tool(&server, "find", "find_walkthroughs", json!({}));
    assert_eq!(found.1.matches("\"walkthrough\":").count(), 1, "{found:?}");
    assert_eq!(
        posts(&server, conversation),
        before,
        "the agent tells of it itself"
    );
}

#[test]
fn another_agent_finds_it_and_reads_all_of_it() {
    let mut crew = Crew::new();
    let folder = work(&crew);
    crew.enlist(&operator());
    let server = crew.home.serve();
    let wanted = json!({"ticket": 1, "folder": folder});
    assert!(crew.tool(&server, "make", "make_walkthrough", wanted).0);
    crew.enlist(&foreman());

    let good = |name: &str, wanted: Value| {
        let (worked, said) = crew.tool(&server, &wanted.to_string(), name, wanted);
        assert!(worked, "{said}");
        said
    };
    let found = good("find_walkthroughs", json!({"words": "thumbnale"}));
    let found: Value = serde_json::from_str(&found).expect("JSON");
    let one = &found["walkthroughs"][0];
    assert_eq!(
        (
            &one["walkthrough"],
            &one["title"],
            &one["ticket"],
            &one["made_by"]
        ),
        (
            &json!("W1"),
            &json!("Thumbnails are made once"),
            &json!("#1 Work"),
            &json!("the Operator of swift")
        )
    );
    let none = good("find_walkthroughs", json!({"words": "harbour"}));
    assert!(none.contains("No walkthrough here matches"), "{none}");

    let read = |wanted: Value| good("read_walkthrough", wanted);
    let whole = read(json!({"number": 1}));
    for wanted in [
        "## Stop 1: The second visit is fast\nWhy.",
        "- \"Times\", table (from: Measured): 81 KB",
        "- thumbs.py, changed, +1 -1, shown at stop 1",
        "## Stop 2: Nothing else changed",
    ] {
        assert!(whole.contains(wanted), "{wanted}\n{whole}");
    }
    assert!(!whole.contains("visit 1,7"), "the contents only when asked");

    let mut stop = String::new();
    for page in 1.. {
        let one = read(json!({"number": 1, "stop": 1, "page": page}));
        stop.push_str(&one);
        if one.ends_with("the last.)") {
            break;
        }
        assert!(one.contains("Read on with"), "{one}");
    }
    for n in 1..=5000 {
        assert!(stop.contains(&format!("visit {n},{}\n", n * 7)), "{n}");
    }
    assert!(stop.contains("made 40\nkept 40\nmade 0\n"));
    let code = "      -    return name\n    2 +    return sha256(p)\n";
    assert!(stop.contains(code), "the lines that are shown");
    assert!(!stop.contains("def key(p)"), "and no others");

    let file = read(json!({"number": 1, "file": "thumbs.py"}));
    assert_eq!(
        file,
        format!("thumbs.py:\n    1  def key(p):\n{}", code.trim_end())
    );
    for wanted in [
        json!({"number": 2}),
        json!({"number": 1, "stop": 3}),
        json!({"number": 1, "file": "other.py"}),
        json!({"number": 1, "page": 2}),
    ] {
        let (worked, why) = crew.tool(&server, &wanted.to_string(), "read_walkthrough", wanted);
        assert!(!worked, "{why}");
    }
}

#[test]
fn an_agent_comments_and_another_answers_at_the_same_place() {
    let mut crew = Crew::new();
    let folder = work(&crew);
    crew.enlist(&operator());
    let server = crew.home.serve();
    let wanted = json!({"ticket": 1, "folder": folder});
    assert!(crew.tool(&server, "make", "make_walkthrough", wanted).0);

    crew.enlist(&foreman());
    let comment = |crew: &Crew, call: &str, mut wanted: Value| {
        wanted["number"] = json!(1);
        crew.tool(&server, call, "comment_on_walkthrough", wanted)
    };
    for (n, (wanted, place)) in (1..).zip([
        (json!({"stop": 2}), "Stop 2"),
        (
            json!({"stop": 1, "thing": "Times", "place": "visit 4321"}),
            "Stop 1, \"Times\", row 4321 \"visit 4321\"",
        ),
        (
            json!({"thing": "Two visits", "place": "2-3"}),
            "Stop 1, \"Two visits\", lines 2-3 \"kept 40\" to \"made 0\"",
        ),
        (
            json!({"thing": "thumbs.py", "place": "sha256"}),
            "thumbs.py, line 2",
        ),
    ]) {
        let mut wanted = wanted;
        wanted["text"] = json!(format!("Question {n}"));
        let said = comment(&crew, place, wanted.clone());
        assert_eq!(
            said,
            (true, format!("Written as comment {n} on W1: {place}."))
        );
        assert_eq!(comment(&crew, place, wanted), said, "it is the same call");
    }
    for (wanted, says) in [
        (json!({}), "say what it is about"),
        (
            json!({"stop": 1, "thing": "Times", "place": "harbour"}),
            "is not there",
        ),
        (json!({"thing": "harbour"}), "read the walkthrough"),
        (json!({"answers": 9}), "no comment with that number"),
    ] {
        let mut wanted = wanted;
        wanted["text"] = json!("x");
        let (worked, why) = comment(&crew, says, wanted);
        assert!(!worked && why.contains(says), "{why}");
        assert!(!why.contains("harbour"), "{why}");
    }

    // Its maker hears of them, and answers one where it stands.
    crew.enlist(&operator());
    let (_, new) = crew.tool(&server, "new", "read_posts", json!({}));
    let question = "2. Stop 1, \"Times\", row 4321 \"visit 4321\": Question 2";
    assert!(new.contains(question), "{new}");
    let answer = json!({"answers": 2, "text": "It was cold.", "stop": 2});
    let said = comment(&crew, "answer", answer);
    assert_eq!(
        said,
        (
            true,
            "Written as comment 5 on W1: Answer to comment 2.".into()
        )
    );
    let (_, whole) = crew.tool(&server, "read", "read_walkthrough", json!({"number": 1}));
    let wanted = "5. the Operator of swift, Answer to comment 2: It was cold.";
    assert!(whole.contains(wanted), "{whole}");
}

#[test]
fn a_foreman_makes_one_of_a_plan_without_a_diff() {
    let mut crew = Crew::new();
    let folder = work(&crew);
    crew.enlist(&foreman());
    let server = crew.home.serve();
    // What somebody left in the person's folder is no work of the Foreman's.
    fs::write(crew.home.path("repo/thumbs.py"), "left here\n").expect("write");
    let (worked, said) = crew.tool(
        &server,
        "make",
        "make_walkthrough",
        json!({"ticket": 1, "folder": folder}),
    );
    assert!(worked, "{said}");
    assert!(!said.contains("diff"), "a plan has none: {said}");
    let (_, whole) = crew.tool(&server, "read", "read_walkthrough", json!({"number": 1}));
    assert!(whole.contains("made by the Foreman"), "{whole}");
    assert!(
        whole.contains("- thumbs.py, unchanged, shown at stop 1"),
        "{whole}"
    );
    let file = json!({"number": 1, "file": "thumbs.py"});
    let (_, file) = crew.tool(&server, "file", "read_walkthrough", file);
    assert_eq!(
        file,
        "thumbs.py:\n    1  def key(p):\n    2      return name"
    );
}

/// Its Job began after the merge, so there is no work in its copy.
#[test]
fn a_change_that_is_merged_is_shown_by_its_commit() {
    let mut crew = Crew::new();
    let folder = work(&crew);
    let (main, copy) = (crew.home.path("repo"), crew.home.path("copy"));
    git(&copy, &["commit", "-q", "-a", "-m", "the change"]);
    git(&main, &["merge", "-q", "--ff-only", "job/x"]);
    let head = fs::read_to_string(main.join(".git/refs/heads/main")).expect("its id");
    let head = head.trim();
    crew.enlist(&operator());
    let server = crew.home.serve();
    let make = |call: &str| {
        let wanted = json!({"ticket": 1, "folder": folder});
        let (worked, said) = crew.tool(&server, call, "make_walkthrough", wanted);
        assert!(worked, "{said}");
        said
    };
    let said = make("without");
    assert!(
        said.contains("The diff is empty") && said.contains("name it in `change`"),
        "{said}"
    );

    let payload = folder.join("walkthrough.json");
    let raw = fs::read(&payload).expect("read");
    let mut draft: Value = serde_json::from_slice(&raw).expect("JSON");
    draft["change"] = json!({"to": &head[..8], "pulls": ["https://git.example/pulls/12"]});
    fs::write(&payload, draft.to_string()).expect("write");
    let said = make("named");
    let wanted = format!(
        "The diff has 1 file, 1 commit:\n- {} the change",
        &head[..7]
    );
    assert!(said.contains(&wanted), "{said}");

    let (_, whole) = crew.tool(&server, "read", "read_walkthrough", json!({"number": 2}));
    assert!(
        whole.contains("It shows https://git.example/pulls/12, compared from "),
        "{whole}"
    );
    assert!(
        whole.contains("- thumbs.py, changed, +1 -1, shown at stop 1"),
        "{whole}"
    );
    let detail = server.get(&format!("/api/v1/walkthroughs/2?{}", inside(&server)));
    assert_eq!(detail["shows"]["to"], json!(head));
}
