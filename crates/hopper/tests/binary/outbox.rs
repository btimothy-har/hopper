//! The outbox on the built server, as the person's browsers and agents meet it. Where a test is not about filing, it
//! writes the text into the store, where it also stands in for whoever sends.

use crate::agents::{Crew, foreman, operator, posts};
use crate::machine::{Answer, Feed, Server, in_address, send};
use crate::walkthroughs::git;
use hopper_domain::outbox::{Content, Outcome, STOP_FOR};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::{Caller, JobId};
use hopper_server::now;
use hopper_store::{CopyRecord, NewText};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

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

    fn get(&self, path: &str) -> Value {
        let answer = self.ask("GET", path, None);
        assert_eq!(answer.status, 200, "{path}: {}", answer.body);
        answer.json()
    }

    fn act(&self, path: &str, wanted: &Value) -> Value {
        let answer = self.ask("POST", path, Some(wanted));
        assert_eq!(answer.status, 200, "{wanted}: {}", answer.body);
        answer.json()
    }
}

fn worksite(crew: &Crew) -> String {
    let worksites = crew.store().worksites().expect("worksites");
    worksites[0].key.as_str().to_owned()
}

/// Has the Operator file a text for ticket 1. Its command could only write into the test's own folder.
fn file(crew: &Crew, title: &str) {
    let content = Content {
        title: title.into(),
        to: "Tomas Reed".into(),
        context: "It says thank you. Nothing else.".into(),
        text: "Thank you.".into(),
        remarks: vec![],
        evidence: None,
        command: format!("cat > '{}'", crew.home.path("sent").display()),
        last_line: true,
    };
    let new = NewText {
        ticket: TicketNumber(1),
        content: &content,
        key: None,
    };
    let store = crew.store();
    let by = store.caller_for_agent(&operator()).expect("a caller");
    store.file_text(&by, &new, now()).expect("filed");
}

/// The address of something about one text of the only worksite.
fn at(crew: &Crew, number: u32, rest: &str) -> String {
    let inside = in_address(&worksite(crew));
    format!("/api/v1/outbox/{number}{rest}?worksite={inside}")
}

fn approve(version: u32, approvals: u32) -> Value {
    json!({"action": "approve", "version": version, "approvals": approvals})
}

/// Does what whoever sends will do with the only approved text: starts it, and says how its command ended.
fn stand_in(crew: &Crew, code: i32) {
    ends_with(crew, code, "");
}

fn ends_with(crew: &Crew, code: i32, said: &str) {
    let store = crew.store();
    let due = store.due_texts().expect("due");
    let [one] = due.as_slice() else {
        panic!("not one: {due:?}");
    };
    let started = store.start_sending(one.text, one.approval, now() + STOP_FOR);
    assert!(started.expect("starts").is_some());
    let said = said.to_owned();
    let outcome = Outcome::Ended { code, said };
    let ended = store.end_sending(one.text, one.approval, outcome, now() + STOP_FOR);
    ended.expect("ends");
}

fn changed(feed: &mut Feed, number: u32) -> i64 {
    loop {
        let event = feed.expect("change");
        // What an act says in the ticket is a change of its own.
        if event.data["type"] == "outbox_changed" {
            assert_eq!(event.data["number"], number, "{event:?}");
            return event.id;
        }
    }
}

#[test]
fn the_list_and_a_text_are_read() {
    let crew = Crew::new();
    file(&crew, "One");
    file(&crew, "Two");
    let server = crew.home.serve();
    let (phone, desk) = (Browser::new(&server, &crew), Browser::new(&server, &crew));
    assert_ne!(phone.cookie, desk.cookie);
    let inside = format!("worksite={}", in_address(&worksite(&crew)));

    let all = phone.get("/api/v1/outbox");
    assert_eq!((&all["waiting"], &all["more"]), (&json!(2), &json!(false)));
    assert_eq!(all["texts"][0]["title"], "Two");
    assert_eq!(all["texts"][1]["purpose"], "It says thank you.");
    let of_ticket = desk.get(&format!("/api/v1/outbox?{inside}&ticket=1"));
    assert_eq!(of_ticket["texts"], all["texts"]);
    let cut = desk.get("/api/v1/outbox?limit=1");
    assert_eq!((&cut["waiting"], &cut["more"]), (&json!(2), &json!(true)));

    let whole = desk.get(&at(&crew, 1, ""));
    assert_eq!(whole["text"], all["texts"][1]);
    assert_eq!(whole["versions"][0]["content"]["text"], "Thank you.");
    assert_eq!(whole["comments"], json!([]));

    for path in ["/api/v1/outbox?ticket=1", "/api/v1/outbox?other=1"] {
        desk.ask("GET", path, None).refused(400, "invalid");
    }
    for path in [at(&crew, 3, ""), format!("/api/v1/outbox/x?{inside}")] {
        desk.ask("GET", &path, None).refused(404, "not_found");
    }
}

#[test]
fn what_one_browser_does_the_other_sees() {
    let crew = Crew::new();
    for title in ["One", "Two"] {
        file(&crew, title);
    }
    let server = crew.home.serve();
    let (phone, desk) = (Browser::new(&server, &crew), Browser::new(&server, &crew));
    let mut feed = Feed::open(&server, "/api/v1/changes", &[&desk.cookie]);
    feed.expect("ready");
    let one = at(&crew, 1, "/act");
    let seen = || desk.get(&at(&crew, 1, ""));
    let stage = |text: &Value| text["text"]["standing"]["stage"]["state"].clone();

    let edit = json!({"action": "edit", "on": 1, "text": "Thanks."});
    let edited = phone.act(&one, &edit);
    assert_eq!(edited["versions"][1]["content"]["text"], "Thanks.");
    assert_eq!(edited["versions"][1]["author"]["kind"], "human");
    assert_eq!(seen(), edited);
    changed(&mut feed, 1);

    // What was on the screen is old.
    for old in [approve(1, 0), approve(2, 1)] {
        phone.ask("POST", &one, Some(&old)).refused(409, "conflict");
    }
    assert_eq!(seen(), edited);

    let approved = phone.act(&one, &approve(2, 0));
    assert_eq!(stage(&approved), "approved");
    assert!(approved["text"]["stop_within"].is_u64(), "{approved}");
    assert_eq!(seen()["text"]["standing"], approved["text"]["standing"]);
    assert_eq!(desk.get("/api/v1/outbox")["waiting"], 1);
    changed(&mut feed, 1);

    let stopped = desk.act(&one, &json!({"action": "stop"}));
    assert_eq!(stage(&stopped), stage(&edited));
    assert_eq!(phone.get(&at(&crew, 1, "")), stopped);
    let last = changed(&mut feed, 1);

    // It is not known whether it was sent, and the person has it sent again.
    phone.act(&one, &approve(2, 1));
    let approval = changed(&mut feed, 1);
    assert!(approval > last);
    stand_in(&crew, 75);
    // Another process wrote that, so a new connection reads it without waiting for the next beat.
    let path = format!("/api/v1/changes?after={approval}");
    let mut after = Feed::open(&server, &path, &[&desk.cookie]);
    after.expect("ready");
    changed(&mut after, 1);
    changed(&mut after, 1);
    assert_eq!(stage(&seen()), "unknown");
    assert_eq!(desk.get("/api/v1/outbox")["waiting"], 2);

    let mut feed = Feed::open(&server, "/api/v1/changes", &[&desk.cookie]);
    feed.expect("ready");
    phone.act(&one, &approve(2, 2));
    changed(&mut feed, 1);
    stand_in(&crew, 75);
    let settle = json!({"action": "settle", "approvals": 3, "was_sent": true});
    let mut feed = Feed::open(&server, "/api/v1/changes", &[&desk.cookie]);
    feed.expect("ready");
    let sent = desk.act(&one, &settle);
    changed(&mut feed, 1);
    assert_eq!(stage(&sent), "sent");
    assert_eq!(phone.get(&at(&crew, 1, "")), sent);

    let two = at(&crew, 2, "/act");
    let mut feed = Feed::open(&server, "/api/v1/changes", &[&phone.cookie]);
    feed.expect("ready");
    let no = desk.act(&two, &json!({"action": "refuse", "why": "Not now."}));
    assert_eq!(stage(&no), "refused");
    assert_eq!(no["text"]["standing"]["stage"]["why"], "Not now.");
    assert_eq!(phone.get(&at(&crew, 2, "")), no);
    changed(&mut feed, 2);
    assert_eq!(phone.get("/api/v1/outbox")["waiting"], 0);
}

#[test]
fn only_the_signed_in_person_gets_any_of_it() {
    let mut crew = Crew::new();
    file(&crew, "One");
    crew.enlist(&operator());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    let before = browser.get(&at(&crew, 1, ""));
    let edit = json!({"action": "edit", "on": 1, "text": "Mine."});

    let list = "/api/v1/outbox".to_owned();
    for path in [&list, &at(&crew, 1, "")] {
        server.plain("GET", path, &[]).refused(401, "unauthorized");
        let key = crew.key();
        let answer = send(&server.host, "GET", path, &[&key], None).expect("an answer");
        answer.refused(403, "forbidden");
    }
    let act = at(&crew, 1, "/act");
    for wanted in [approve(1, 0), edit] {
        let answer = send(&server.host, "POST", &act, &[], Some(&wanted)).expect("an answer");
        answer.refused(401, "unauthorized");
        crew.ask(&server, &act, &wanted).refused(403, "forbidden");
    }
    assert_eq!(browser.get(&at(&crew, 1, "")), before);
}

/// A change in the operator's working copy, and a folder outside it with a text about that change.
struct Work {
    folder: PathBuf,
    draft: Value,
}

impl Work {
    fn new(crew: &Crew) -> Self {
        let (main, copy) = (crew.home.path("repo"), crew.home.path("copy"));
        fs::write(main.join("key.py"), "def key(p):\n    return name\n").expect("write");
        git(&main, &["add", "-A"]);
        git(&main, &["commit", "-q", "-m", "x"]);
        let path = copy.display().to_string();
        git(&main, &["worktree", "add", "-q", "-b", "job/x", &path]);
        let changed = "def key(p):\n    return sha256(p)\n";
        fs::write(copy.join("key.py"), changed).expect("write");
        git(&copy, &["commit", "-q", "-a", "-m", "y"]);
        let head = fs::read_to_string(main.join(".git/refs/heads/job/x")).expect("its id");
        let record = CopyRecord {
            path,
            branch: "job/x".into(),
            base: "refs/heads/main".into(),
            subfolder: None,
        };
        let kept = crew.store().keep_copy(&JobId::mint(3), &record, None, 2);
        kept.expect("a copy");

        let folder = crew.home.path("text");
        fs::create_dir(&folder).expect("a folder");
        let sent = crew.home.path("sent");
        let script = format!("cat > \"$to\"\n# It goes to {}\n", sent.display());
        fs::write(folder.join("send.sh"), script).expect("write");
        let draft = json!({
            "title": "Review of pull request 63",
            "to": "Tomas Reed",
            "context": "Tomas asked for a review. It asks for one change.",
            "text": "Thank you.\n\nOne question.",
            "change": {"to": head.trim()},
            "remarks": [
                {"path": "key.py", "lines": "2", "text": "Is this fast enough?"},
                {"path": "key.py", "side": "before", "lines": "2", "text": "It was the name.",
                 "answers": {"id": "T_1", "who": "Nora Lind", "text": "What was it?"}},
            ],
            "evidence": "The tests pass.",
            "command": format!("to='{}'", sent.display()),
            "script": "send.sh",
        });
        Self { folder, draft }
    }

    fn write(&self, draft: &Value) {
        fs::write(self.folder.join("outbox.json"), draft.to_string()).expect("write");
    }
}

/// Files the text that is in the folder now, for ticket 1 or in the place of a version.
fn files(
    crew: &Crew,
    server: &Server,
    (call, work): (&str, &Work),
    replaces: Option<(u32, u32)>,
) -> (bool, String) {
    let wanted = match replaces {
        None => json!({"folder": work.folder, "ticket": 1}),
        Some((number, version)) => {
            json!({"folder": work.folder, "replaces": {"number": number, "version": version}})
        }
    };
    crew.tool(server, call, "file_outbox_text", wanted)
}

fn reads(crew: &Crew, server: &Server, more: &Value) -> String {
    let (worked, said) = crew.tool(server, &more.to_string(), "read_outbox_text", more.clone());
    assert!(worked, "{said}");
    said
}

#[test]
fn an_agent_files_a_text_and_its_next_version() {
    let mut crew = Crew::new();
    let work = Work::new(&crew);
    crew.enlist(&operator());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    let conversation = posts(&server, ticket_line(&browser, &crew));

    work.write(&work.draft);
    let first = files(&crew, &server, ("one", &work), None);
    let (worked, said) = &first;
    assert!(*worked && said.starts_with("Filed as O1."), "{said}");
    for wanted in [
        "in ticket #1",
        "1. key.py, line 2, at ",
        "+    return sha256(p)",
        "2. key.py, line 2 before the change, at ",
        "-    return name",
    ] {
        assert!(said.contains(wanted), "{wanted}: {said}");
    }
    let again = files(&crew, &server, ("one", &work), None);
    assert_eq!(again, first, "it is the same call");
    assert_eq!(browser.get("/api/v1/outbox")["waiting"], 1);
    let whole = browser.get(&at(&crew, 1, ""));
    let content = &whole["versions"][0]["content"];
    let sent = crew.home.path("sent").display().to_string();
    let command = format!("to='{sent}'\ncat > \"$to\"\n# It goes to {sent}");
    assert_eq!(content["command"], command);
    assert_eq!(content["remarks"][1]["answers"]["id"], "T_1");

    let mut next = work.draft.clone();
    next["text"] = json!("Thanks.");
    work.write(&next);
    let (worked, said) = files(&crew, &server, ("two", &work), Some((1, 1)));
    assert!(
        worked && said.starts_with("Filed as version 2 of O1."),
        "{said}"
    );
    // The person's own version is the newest, and the agent has not read it.
    let edit = json!({"action": "edit", "on": 2, "text": "Thanks a lot."});
    browser.act(&at(&crew, 1, "/act"), &edit);
    let (worked, why) = files(&crew, &server, ("three", &work), Some((1, 2)));
    assert!(
        !worked && why.contains("version 3 is the newest now"),
        "{why}"
    );

    let said = reads(&crew, &server, &json!({"number": 1}));
    for wanted in [
        "O1 \"Review of pull request 63\", for Tomas Reed\nFor ticket #1 \"Work\", filed by the Operator of swift on ",
        "\nIt waits for the person.\n\nVersion 3 of 3, by the person.\n\n## Context\nTomas asked",
        "\n\n## Text\nThanks a lot.\n\n## Remarks\n1. key.py, line 2, at ",
        "\n   Nora Lind wrote (T_1): What was it?\n   The remark: It was the name.",
        "\n\n## Evidence\nThe tests pass.\n\n## What sends it\nto='",
    ] {
        assert!(said.contains(wanted), "{wanted}: {said}");
    }
    let old = reads(&crew, &server, &json!({"number": 1, "version": 1}));
    assert!(
        old.contains("Version 1 of 3, by the Operator of swift.") && old.contains("One question.")
    );

    let after = posts(&server, ticket_line(&browser, &crew));
    assert_eq!(after, conversation, "the agent tells of it itself");
    assert!(!crew.home.path("sent").exists(), "nobody said yes");
}

/// The number of the conversation of ticket 1.
fn ticket_line(browser: &Browser<'_>, crew: &Crew) -> i64 {
    let inside = in_address(&worksite(crew));
    let ticket = browser.get(&format!("/api/v1/tickets/1?worksite={inside}"));
    ticket["conversation_id"].as_i64().expect("an id")
}

#[test]
fn what_cannot_be_filed_says_what_to_do() {
    let mut crew = Crew::new();
    let work = Work::new(&crew);
    crew.enlist(&operator());
    let server = crew.home.serve();
    let (worked, why) = files(&crew, &server, ("none", &work), None);
    assert!(
        !worked && why.contains("there is no outbox.json in that folder"),
        "{why}"
    );
    let relative = json!({"folder": "text", "ticket": 1});
    let (worked, why) = crew.tool(&server, "relative", "file_outbox_text", relative);
    assert!(!worked && why.contains("the full path"), "{why}");
    for (field, wrong, says) in [
        ("script", json!("secret.sh"), "there is no file at `script`"),
        ("context", json!(""), "a text needs a `context`"),
        ("change", json!({"to": "1234567"}), "remark 1: "),
        (
            "remarks",
            json!([{"path": "key.py", "lines": "9", "text": "x"}]),
            "On that side it has of that file: 1-2",
        ),
    ] {
        let mut draft = work.draft.clone();
        draft[field] = wrong;
        work.write(&draft);
        let (worked, why) = files(&crew, &server, (field, &work), None);
        assert!(!worked && why.contains(says), "{why}");
        assert!(!why.contains("secret"), "{why}");
    }
    let browser = Browser::new(&server, &crew);
    assert_eq!(browser.get("/api/v1/outbox")["texts"], json!([]));
}

#[test]
fn a_foreman_files_one_too_and_takes_it_back() {
    let mut crew = Crew::new();
    let work = Work::new(&crew);
    crew.enlist(&foreman());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    // Its checkout has the commits of every Job.
    work.write(&work.draft);
    let (worked, said) = files(&crew, &server, ("one", &work), None);
    assert!(worked && said.contains("+    return sha256(p)"), "{said}");

    let back = |call: &str| crew.tool(&server, call, "take_back_outbox_text", json!({"number": 1}));
    let first = back("back");
    assert!(
        first.0 && first.1.starts_with("O1 is taken back"),
        "{first:?}"
    );
    assert_eq!(back("back"), first, "it is the same call");
    assert!(!back("another").0);
    assert_eq!(browser.get("/api/v1/outbox")["waiting"], 0);
    let said = reads(&crew, &server, &json!({"number": 1}));
    assert!(said.contains("\nIt was taken back.\n"), "{said}");
}

const ON_LINE_1: &str = "Version 1, line 1 \"Thank you.\"";
const WITH_VERSION: &str = "(Answer them with the next version, filed with file_outbox_text, and not with post or in this chat.)";

/// Writes a comment down as the person, who has not sent it then.
fn comment(crew: &Crew, text: &str) {
    let store = crew.store();
    let by = store.caller_for_agent(&operator()).expect("a caller");
    let Caller::Operator { worksite, .. } = by else {
        panic!("not an operator");
    };
    let place = json!({"on": "text", "first": 1, "last": 1});
    let wanted = json!({"version": 1, "place": place, "text": text});
    let wanted = serde_json::from_value(wanted).expect("a comment");
    let number = hopper_domain::outbox::OutboxNumber(1);
    let kept = store.write_text_comment(&Caller::Human, &worksite, number, &wanted, now());
    kept.expect("kept");
}

/// What the newest run of an agent is handed next, which it takes.
fn handed(crew: &Crew, server: &Server) -> (String, Value) {
    let next = crew.ask(server, "/agent/v1/next", &json!({"holding": []}));
    let next = next.json();
    let taken = json!({"mark": next["mark"]});
    assert_eq!(crew.ask(server, "/agent/v1/taken", &taken).status, 200);
    let words = next["text"].as_str().expect("a post").to_owned();
    (words, next["mark"].clone())
}

#[test]
fn an_agent_is_handed_the_comments_and_answers_with_the_next_version() {
    let mut crew = Crew::new();
    file(&crew, "One");
    crew.enlist(&operator());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    let act = at(&crew, 1, "/act");

    comment(&crew, "Say what\nfor.");
    let said = reads(&crew, &server, &json!({"number": 1}));
    assert!(
        !said.contains("Comments") && !said.contains("Say what"),
        "{said}"
    );
    comment(&crew, "Shorter.");
    browser.act(&act, &json!({"action": "send_back"}));
    let words = format!(
        "Comments 1 and 2 on O1.\n\nOn O1, \"One\":\n1. {ON_LINE_1}: Say what\n   for.\n2. {ON_LINE_1}: Shorter.\n\
         {WITH_VERSION}"
    );
    let (told, mark) = handed(&crew, &server);
    assert!(told.contains(&words), "{told}");
    let said = reads(&crew, &server, &json!({"number": 1, "version": 1}));
    assert!(
        said.contains("The person sent it back with comments."),
        "{said}"
    );
    assert!(
        said.contains(&format!("2. {ON_LINE_1}: Shorter.")),
        "{said}"
    );

    // Nobody reads what it says in its own chat.
    let ended = json!({"turn": "t", "posts": [mark], "how": "finished", "answer": null});
    let answer = crew.ask(&server, "/agent/v1/turn-ended", &ended);
    assert_eq!(answer.status, 200);
    let (told, _) = handed(&crew, &server);
    assert!(
        told.contains("file the text's next version with file_outbox_text"),
        "{told}"
    );

    // The Foreman leaves them to the Operator.
    crew.enlist(&foreman());
    let (_, new) = crew.tool(&server, "new", "read_posts", json!({}));
    assert!(
        new.contains("The Operator that filed the text has the comments too"),
        "{new}"
    );
    assert!(!new.contains(WITH_VERSION), "{new}");

    // Where the post stands, its comments are there as well, and nothing more is wanted after a no.
    crew.enlist(&operator());
    let (_, page) = crew.tool(&server, "page", "read_posts", json!({"ticket": 1}));
    let page: Value = serde_json::from_str(page.lines().next().expect("a page")).expect("JSON");
    let all = page["posts"].as_array().expect("posts");
    let brought = all.iter().find(|post| !post["text_comments"].is_null());
    let brought = &brought.expect("the post")["text_comments"];
    let second = json!({"number": 2, "place": ON_LINE_1, "text": "Shorter."});
    assert_eq!(
        (&brought["text"], &brought["comments"][1]),
        (&json!("O1"), &second)
    );
    comment(&crew, "Too late.");
    browser.act(&act, &json!({"action": "refuse", "why": "Not now."}));
    let (told, _) = handed(&crew, &server);
    assert!(
        told.contains("O1 is not to be sent: Not now.") && told.contains("Too late."),
        "{told}"
    );
    assert!(!told.contains(WITH_VERSION), "{told}");
}

#[test]
fn an_agent_hears_how_a_sending_ended_and_reads_what_was_printed() {
    let mut crew = Crew::new();
    file(&crew, "One");
    crew.enlist(&operator());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    for (approvals, (code, post, standing)) in (0..).zip([
        (1, "O1 could not be sent.", "Its command failed"),
        (
            75,
            "Nobody knows whether O1 was sent.",
            "its command got no answer",
        ),
        (
            0,
            "O1 was sent.",
            "It was sent. Its command printed:\nthe end",
        ),
    ]) {
        browser.act(&at(&crew, 1, "/act"), &approve(1, approvals));
        ends_with(&crew, code, "the end");
        let (_, new) = crew.tool(&server, post, "read_posts", json!({}));
        assert!(new.contains(post), "{new}");
        let call = json!({"number": 1, "version": null, "page": 1});
        let (_, said) = crew.tool(&server, standing, "read_outbox_text", call);
        assert!(
            said.contains(standing) && said.contains("printed:\nthe end"),
            "{said}"
        );
    }
}
