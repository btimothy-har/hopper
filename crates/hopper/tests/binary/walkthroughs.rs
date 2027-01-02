//! Walkthroughs on the built server, as a browser and as an agent meet them. Agents have no tool for them yet, so the
//! tests write them into the store.

use crate::agents::{Crew, foreman, operator};
use crate::files;
use crate::machine::{Answer, Feed, Server, in_address, send};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::walkthroughs::{ChangeKind, File, FileChange, Part};
use hopper_domain::{AgentId, Caller};
use hopper_protocol::read_draft;
use hopper_server::now;
use hopper_store::NewWalkthrough;
use serde_json::{Value, json};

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
