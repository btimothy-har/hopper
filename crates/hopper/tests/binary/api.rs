//! Every route, and the shape of its refusals. What the rules allow is tested in the domain and the store.

use crate::machine::{Home, Server, empty_repository, in_address, send};
use hopper_domain::channel_summaries::QUIET_MS;
use hopper_domain::{AgentId, FloorId, JobId, WorksiteKey};
use hopper_store::{Store, Summing};
use serde_json::{Value, json};

const TICKETS: &str = "/api/v1/tickets";

fn add_worksite(server: &Server) {
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
}

fn file(server: &Server, title: &str) -> Value {
    let ticket =
        json!({"worksite": "/work/repo", "title": title, "body": "Do it.", "labels": ["one"]});
    server.post(TICKETS, &ticket)
}

fn one(number: u32, rest: &str) -> String {
    format!("{TICKETS}/{number}{rest}?worksite=%2Fwork%2Frepo")
}

#[test]
fn worksites_tickets_and_labels() {
    let home = Home::new();
    let server = home.serve();
    let added = server.post(
        "/api/v1/worksites",
        &json!({"key": "/work/repo", "label": "Repo"}),
    );
    assert_eq!(added["label"], "Repo");
    assert_eq!(server.get("/api/v1/worksites")["worksites"], json!([added]));

    let first = file(&server, "first");
    assert_eq!(
        (&first["number"], &first["state"]),
        (&json!(1), &json!("new"))
    );
    file(&server, "second");
    let act = |number, body: Value| server.post(&one(number, "/act"), &body);
    assert_eq!(act(2, json!({"action": "promote"}))["rank"], 1);
    assert_eq!(act(1, json!({"action": "promote", "rank": 1}))["rank"], 1);
    let titles = |query: &str| -> Vec<String> {
        let found = server.get(&format!("{TICKETS}{query}"));
        let tickets = found["tickets"].as_array().expect("a list").clone();
        let title = |t: &Value| t["title"].as_str().expect("a title").to_owned();
        tickets.iter().map(title).collect()
    };
    assert_eq!(
        titles("?state=ready&worksite=%2Fwork%2Frepo"),
        ["first", "second"]
    );
    assert_eq!(titles("?limit=1"), ["first"]);
    assert_eq!(server.get(&format!("{TICKETS}?limit=1"))["more"], true);
    act(1, json!({"action": "close", "reason": "dropped"}));
    assert_eq!(titles(""), ["second"]);
    assert_eq!(titles("?state=closed,ready&label=one").len(), 2);

    let edit = json!({"title": "better", "labels": []});
    let edited = server.good("PATCH", &one(2, ""), Some(&edit));
    assert_eq!(edited, server.get(&one(2, "")));
    assert_eq!(
        (&edited["title"], &edited["labels"]),
        (&json!("better"), &json!([]))
    );
    let labels = server.get("/api/v1/labels?worksite=%2Fwork%2Frepo");
    assert!(labels["labels"].is_array());
}

#[test]
fn settings_are_changed_in_a_browser_but_for_the_port() {
    let home = Home::new();
    let server = home.serve();
    let path = "/api/v1/settings";
    let first = server.get(path);
    assert_eq!(
        (&first["backups"], &first["problem"]),
        (&json!(7), &Value::Null)
    );
    let version = &first["version"];
    let change = json!({"version": version, "backups": 2, "engines": {"operator": "other"}});
    let changed = server.good("PATCH", path, Some(&change));
    assert_eq!(changed["backups"], 2);
    assert_eq!(changed["engines"]["operator"], "other");
    assert_eq!(server.get(path), changed);
    assert_eq!(server.ask("PATCH", path, Some(&change)).status, 409);

    let change = json!({"version": changed["version"], "setup": {"/work/repo": "make"}});
    let changed = server.good("PATCH", path, Some(&change));
    assert_eq!(changed["setup"], json!({"/work/repo": "make"}));

    let version = &changed["version"];
    for (name, value) in [
        ("port", json!(1)),
        ("hosts", json!(["https://box.example.net"])),
    ] {
        let change = json!({"version": version, name: value});
        assert_eq!(
            server.ask("PATCH", path, Some(&change)).status,
            400,
            "{name}"
        );
    }
    assert_eq!(server.get(path), changed);

    let engines = server.get("/api/v1/engines");
    let engines = engines["engines"].as_array().expect("a list").clone();
    let names: Vec<_> = engines.iter().map(|engine| &engine["name"]).collect();
    assert_eq!(server.get(path)["known_engines"], json!(names));
    assert_eq!(names.len(), 2, "{names:?}");
    for engine in engines {
        assert_ne!(
            engine["version"].is_null(),
            engine["problem"].is_null(),
            "{engine}"
        );
    }
}

#[test]
fn conversations_and_posts() {
    let home = Home::new();
    let server = home.serve();
    add_worksite(&server);
    let wanted = json!({"worksite": "/work/repo", "name": "plans"});
    let channel = server.post("/api/v1/channels", &wanted);
    let id = channel["id"].as_i64().expect("an id");
    let posts = format!("/api/v1/conversations/{id}/posts");
    let said = json!({"text": "héllo", "key": "k-1"});
    let post = server.post(&posts, &said);
    assert_eq!(
        server.post(&posts, &said),
        post,
        "sent again, it is the same post"
    );
    server.post(&posts, &json!({"text": "more"}));

    let page = server.get(&format!("{posts}?limit=1"));
    assert_eq!(
        (&page["posts"][0]["text"], &page["older"]),
        (&json!("more"), &json!(true))
    );
    let before = page["posts"][0]["id"].as_i64().expect("an id");
    let page = server.get(&format!("{posts}?before={before}"));
    assert_eq!(page["posts"], json!([post]));

    let read = json!({"through": before});
    let read = server.ask(
        "POST",
        &format!("/api/v1/conversations/{id}/read"),
        Some(&read),
    );
    assert_eq!((read.status, read.body.as_str()), (204, ""));

    let names = |query: &str| {
        let found = server.get(&format!("/api/v1/conversations{query}"));
        found["conversations"].as_array().expect("a list").len()
    };
    assert_eq!(names("?worksite=%2Fwork%2Frepo"), 2);
    let path = format!("/api/v1/channels/{id}");
    server.good("PATCH", &path, Some(&json!({"archived": true})));
    assert_eq!((names(""), names("?archived=true")), (1, 2));
}

#[test]
fn the_summary_of_a_channel() {
    let home = Home::new();
    let server = home.serve();
    add_worksite(&server);
    let id = server.get("/api/v1/conversations")["conversations"][0]["id"].clone();
    let path = format!("/api/v1/channels/{id}/summary");
    assert_eq!(server.get(&path), json!({"summary": null}));

    let posts = format!("/api/v1/conversations/{id}/posts");
    let ids: Vec<Value> = (0..15)
        .map(|n| server.post(&posts, &json!({"text": format!("post {n}")}))["id"].clone())
        .collect();
    let store = Store::open(&home.path("state/hopper.db")).expect("open");
    // Long after the posts, so that nobody has to wait for them to be quiet.
    let later = 100_000_000_000_000 + QUIET_MS;
    let due = store.due_summary(&std::collections::HashMap::new(), later);
    let Ok(Summing::Now(due)) = due else {
        panic!("nothing is due: {due:?}");
    };
    let says = "Tea.\n\nWhich one?";
    store.keep_summary(&due, says, later).expect("kept");
    server.post(&posts, &json!({"text": "Green."}));
    let summary = json!({"summary": {
        "text": "Tea.\n\nWhich one?",
        "through": ids[14],
        "as_of": later,
        "posts_since": 1,
    }});
    assert_eq!(server.get(&path), summary);

    let signed_out = send(&server.host, "GET", &path, &[], None).expect("an answer");
    assert_eq!(signed_out.status, 401);
    let ticket = file(&server, "a ticket")["conversation_id"].clone();
    let ticket = format!("/api/v1/channels/{ticket}/summary");
    assert_eq!(server.ask("GET", &ticket, None).status, 404);
}

#[test]
fn a_ticket_is_handed_to_a_job_and_taken_back() {
    let home = Home::new();
    let server = home.serve();
    let repository = empty_repository(&home);
    let one = |rest: &str| {
        let worksite = in_address(&repository);
        format!("{TICKETS}/1{rest}?worksite={worksite}")
    };
    server.post("/api/v1/worksites", &json!({"key": repository}));
    let ticket = json!({"worksite": repository, "title": "work", "body": "Do it."});
    server.post(TICKETS, &ticket);
    server.post(&one("/act"), &json!({"action": "promote"}));
    assert!(server.stop());

    // Nothing starts jobs yet, so one is written down by hand.
    let job = JobId::mint(3);
    let store = Store::open(&home.path("state/hopper.db")).expect("open");
    let worksite = WorksiteKey::parse(&repository).expect("a worksite");
    let floor = FloorId::mint(1);
    store
        .record_floor(&floor, &worksite, &AgentId::mint(2), 1)
        .expect("a floor");
    store
        .record_job(&job, &floor, "swift", &AgentId::mint(4), 1)
        .expect("a job");
    drop(store);

    let server = home.serve();
    let wanted = json!({"job_id": job.as_str()});
    let done = server.post(&one("/assign"), &wanted);
    assert_eq!(done["assigned"], true);
    assert_eq!(done["ticket"]["assigned_to"]["name"], "swift");
    // The job is told what to do also when the person says nothing with it.
    let posts = done["ticket"]["conversation_id"].clone();
    let posts = server.get(&format!("/api/v1/conversations/{posts}/posts"));
    let told = posts["posts"]
        .as_array()
        .and_then(|all| all.last())
        .expect("a post");
    let told = told["text"].as_str().expect("words");
    assert!(
        told.contains("finish the ticket with the commit. Your Foreman will look"),
        "{told}"
    );
    assert!(
        !told.contains("Where to start") && !told.contains("## Blueprint"),
        "{told}"
    );
    let back = server.good("POST", &one("/withdraw"), None);
    assert_eq!(back["assigned_to"], Value::Null);
}

#[test]
fn a_refusal_says_what_kind_it_is() {
    let home = Home::new();
    let server = home.serve();
    add_worksite(&server);
    file(&server, "work");
    let ask = |method: &str, path: &str, body: Value| server.ask(method, path, Some(&body));

    // Not found.
    let gone = "/api/v1/conversations/99/posts";
    server.ask("GET", gone, None).refused(404, "not_found");
    server
        .ask("GET", &one(9, ""), None)
        .refused(404, "not_found");
    server
        .ask("GET", &format!("{TICKETS}/x?worksite=%2Fwork%2Frepo"), None)
        .refused(404, "not_found");

    // Out of step.
    ask(
        "POST",
        &one(1, "/act"),
        json!({"action": "finish", "text": "done"}),
    )
    .refused(409, "conflict");

    // Malformed.
    for (method, path, body) in [
        ("POST", "/api/v1/worksites", json!({"key": "relative"})),
        (
            "POST",
            "/api/v1/worksites",
            json!({"key": "/work/x", "colour": 1}),
        ),
        ("POST", "/api/v1/worksites", json!([])),
        ("POST", &one(1, "/act"), json!({"action": "explode"})),
        ("PATCH", &one(1, ""), json!({"state": "done"})),
    ] {
        ask(method, path, body).refused(400, "invalid");
    }
    for path in [
        format!("{TICKETS}/1"),
        format!("{TICKETS}?state=asleep"),
        format!("{TICKETS}?limit=0"),
        format!("{TICKETS}?limit=1001"),
        format!("{TICKETS}?colour=red"),
        "/api/v1/conversations?archived=maybe".to_owned(),
        "/api/v1/changes?since=3".to_owned(),
    ] {
        server.ask("GET", &path, None).refused(400, "invalid");
    }
    server
        .ask("DELETE", "/api/v1/worksites", None)
        .refused(405, "invalid");

    // No body where one is needed, and one that is too large.
    server
        .ask("POST", "/api/v1/worksites", None)
        .refused(415, "invalid");
    let large = json!({"key": "/work/x", "label": "x".repeat(256 * 1024)});
    ask("POST", "/api/v1/worksites", large).refused(413, "invalid");

    assert_eq!(
        server.get("/api/v1/worksites")["worksites"]
            .as_array()
            .expect("a list")
            .len(),
        1
    );
}

#[test]
fn the_log_has_every_request_and_no_secret_or_words() {
    let home = Home::new();
    let server = home.serve();
    let cookie = server.browser(&home);
    let secret = cookie.split_once('=').expect("a pair").1.to_owned();
    let own = format!("Origin: http://{}", server.host);
    let body = json!({"key": "/work/quiet-worksite"});
    let headers = [&format!("Cookie: {cookie}"), own.as_str()];
    let added = send(
        &server.host,
        "POST",
        "/api/v1/worksites",
        &headers,
        Some(&body),
    );
    assert_eq!(added.expect("an answer").status, 200);
    server.ask("GET", "/api/v1/tickets?label=quiet-label", None);
    server.plain("GET", "/api/v1/me", &[]);
    server
        .follow("/sign-in#t=quiet-guess", &[&own])
        .refused(403, "forbidden");
    let code = home.say(&["code"]);
    let code = code.trim_end();
    let wrong = if code == "271828" { "314159" } else { "271828" };
    for (code, status) in [(wrong, 403), (code, 204)] {
        let body = json!({"code": code});
        let tried = send(
            &server.host,
            "POST",
            "/api/v1/sign-in",
            &[&own],
            Some(&body),
        );
        assert_eq!(tried.expect("an answer").status, status);
    }
    let key = server.key.clone();
    assert!(server.stop());

    let log = home.log();
    for line in [
        " POST /api/v1/worksites 200 ",
        " GET /api/v1/tickets 200 ",
        " GET /api/v1/me 401 ",
        " POST /api/v1/sign-in-by-link 204 ",
        " POST /api/v1/sign-in-by-link 403 ",
        " POST /api/v1/sign-in-codes 200 ",
        " POST /api/v1/sign-in 403 ",
        " POST /api/v1/sign-in 204 ",
    ] {
        assert_eq!(log.matches(line).count(), 1, "{line}");
    }
    assert!(log.contains("ms human\n") && log.contains("ms anonymous\n"));
    assert!(log.contains(" start version=") && log.trim_end().ends_with(" stop"));
    for hidden in [key.as_str(), &secret, "quiet", code, wrong] {
        assert!(!log.contains(hidden), "{log}");
    }
}

#[test]
fn a_worksite_gets_another_name_and_says_whether_its_folder_is_there() {
    let home = Home::new();
    let server = home.serve();
    let folder = crate::machine::empty_repository(&home);
    for key in [folder.as_str(), "/work/gone"] {
        server.post("/api/v1/worksites", &json!({"key": key}));
        let asked = format!("/api/v1/worksites/folder?worksite={key}");
        assert_eq!(server.get(&asked)["is_there"], key == folder);
    }
    let wanted = json!({"worksite": folder, "label": "Shop"});
    let renamed = server.ask("PATCH", "/api/v1/worksites", Some(&wanted));
    assert_eq!(
        renamed.json(),
        json!({"key": folder, "label": "Shop", "former": []})
    );
    // Without a name it has that of its folder again.
    let blank = json!({"worksite": folder, "label": " "});
    let answer = server.ask("PATCH", "/api/v1/worksites", Some(&blank));
    assert_eq!(answer.json()["label"], "repo");
    server
        .ask("GET", "/api/v1/worksites/folder?worksite=/work/other", None)
        .refused(404, "not_found");
}
