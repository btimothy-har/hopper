//! The outbox on the built server, as the person's browsers and an agent's key meet it. Nothing can file a text yet, so
//! a test writes it into the store, where the test also stands in for whoever sends.

use crate::agents::{Crew, operator, posts};
use crate::machine::{Answer, Feed, Server, in_address, send};
use hopper_domain::outbox::{Content, Outcome, STOP_FOR};
use hopper_domain::tickets::TicketNumber;
use hopper_server::now;
use hopper_store::NewText;
use serde_json::{Value, json};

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
    let store = crew.store();
    let due = store.due_texts().expect("due");
    let [one] = due.as_slice() else {
        panic!("not one: {due:?}");
    };
    let started = store.start_sending(one.text, one.approval, now() + STOP_FOR);
    assert!(started.expect("starts").is_some());
    let said = String::new();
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

fn comment(text: &str) -> Value {
    json!({"version": 1, "place": {"on": "text", "first": 1, "last": 1}, "text": text})
}

#[test]
fn a_comment_is_kept_in_one_browser_and_sent_back_from_the_other() {
    let crew = Crew::new();
    file(&crew, "One");
    let server = crew.home.serve();
    let (phone, desk) = (Browser::new(&server, &crew), Browser::new(&server, &crew));
    let mut feed = Feed::open(&server, "/api/v1/changes", &[&desk.cookie]);
    feed.expect("ready");
    let keep = at(&crew, 1, "/comments");
    let one = |number: u32| at(&crew, 1, &format!("/comments/{number}"));
    let whole = || desk.get(&at(&crew, 1, ""));

    let mut wanted = comment("Warmer, please.");
    wanted["key"] = json!("k-1");
    let kept = phone.act(&keep, &wanted);
    assert_eq!(
        (&kept["number"], &kept["label"], &kept["sent_at"]),
        (
            &json!(1),
            &json!("Version 1, line 1 \"Thank you.\""),
            &Value::Null
        )
    );
    assert_eq!(phone.act(&keep, &wanted), kept);
    assert_eq!(whole()["comments"], json!([kept]));
    assert_eq!(whole()["text"]["unsent"], 1);
    changed(&mut feed, 1);

    let words = json!({"text": "Much warmer."});
    let answer = desk.ask("PATCH", &one(1), Some(&words));
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.json()["text"], "Much warmer.");
    assert_eq!(phone.get(&at(&crew, 1, ""))["comments"][0], answer.json());
    changed(&mut feed, 1);

    phone.act(&keep, &comment("Never mind."));
    changed(&mut feed, 1);
    assert_eq!(desk.ask("DELETE", &one(2), None).status, 204);
    desk.ask("DELETE", &one(2), None).refused(404, "not_found");
    changed(&mut feed, 1);
    let mut nowhere = comment("x");
    nowhere["place"]["last"] = json!(9);
    desk.ask("POST", &keep, Some(&nowhere))
        .refused(400, "invalid");

    let back = desk.act(&at(&crew, 1, "/act"), &json!({"action": "send_back"}));
    assert_eq!(back["text"]["standing"]["stage"]["state"], "returned");
    assert_eq!(back["comments"][0]["text"], "Much warmer.");
    assert!(back["comments"][0]["sent_at"].is_i64(), "{back}");
    assert_eq!(phone.get(&at(&crew, 1, "")), back);
    changed(&mut feed, 1);
    let inside = in_address(&worksite(&crew));
    let ticket = desk.get(&format!("/api/v1/tickets/1?worksite={inside}"));
    let posts = posts(&server, ticket["conversation_id"].as_i64().expect("an id"));
    let brought: Vec<_> = posts
        .iter()
        .filter_map(|post| post.get("text_comments"))
        .collect();
    assert_eq!(brought, [&json!({"text": 1, "comments": [1]})]);
    desk.ask("PATCH", &one(1), Some(&words))
        .refused(409, "conflict");
    desk.ask("DELETE", &one(1), None).refused(409, "conflict");
}

#[test]
fn only_the_signed_in_person_gets_any_of_it() {
    let mut crew = Crew::new();
    file(&crew, "One");
    crew.enlist(&operator());
    let server = crew.home.serve();
    let browser = Browser::new(&server, &crew);
    browser.act(&at(&crew, 1, "/comments"), &comment("Mine to see."));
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
    let (keep, one) = (at(&crew, 1, "/comments"), at(&crew, 1, "/comments/1"));
    let words = json!({"text": "Theirs."});
    for (method, path, body) in [
        ("POST", &keep, Some(comment("Theirs."))),
        ("PATCH", &one, Some(words)),
        ("DELETE", &one, None),
    ] {
        let body = body.as_ref();
        let answer = send(&server.host, method, path, &[], body).expect("an answer");
        answer.refused(401, "unauthorized");
        let key = crew.key();
        let answer = send(&server.host, method, path, &[&key], body).expect("an answer");
        answer.refused(403, "forbidden");
    }
    assert_eq!(browser.get(&at(&crew, 1, "")), before);
}
