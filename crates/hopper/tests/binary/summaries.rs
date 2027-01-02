//! The summaries of channels on the built server, which writes them by itself.

use crate::machine::{Home, Server, send, until};
use hopper_domain::channel_summaries::QUIET_MS;
use hopper_domain::{AgentId, Caller, FloorId, SessionId, TokenId, WorksiteKey};
use hopper_fake_engine::Script;
use hopper_protocol::{ChangeBody, WritePost};
use hopper_store::{NewToken, Store, Summary};
use serde_json::{Value, json};

const WORKSITE: &str = "/work/repo";

fn say(server: &Server, text: &str) -> i64 {
    let general = &server.get("/api/v1/conversations")["conversations"][0]["id"];
    let path = format!("/api/v1/conversations/{general}/posts");
    let post = server.post(&path, &json!({"text": text}));
    post["id"].as_i64().expect("an id")
}

/// The running summary of the worksite's `general`.
fn general_summary(store: &Store) -> Option<Summary> {
    let worksite = WorksiteKey::parse(WORKSITE).expect("a worksite");
    let general = store.channel(&Caller::Human, &worksite, "general").ok()?;
    let read = store.read_channel(&Caller::Human, general);
    read.expect("reads").summary
}

/// More than stays in a channel as it is. The fake engine then answers with this summary.
fn fill(server: &Server, summary: &str) -> i64 {
    let script = Script::say(&json!({"summary": summary}).to_string());
    say(server, &format!("{}\n{}", script.words(), "a".repeat(7000)));
    let last = say(server, &"b".repeat(7000));
    for n in 0..10 {
        say(server, &format!("new {n}"));
    }
    last
}

#[test]
fn the_server_folds_a_long_channel_by_itself_and_catches_up_when_it_starts() {
    let home = Home::with_agents();
    let summary = || {
        let store = Store::open(&home.path("state/hopper.db")).expect("open");
        general_summary(&store)
    };
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": WORKSITE}));
    let through = fill(&server, "First.");
    let first = until("a summary", summary);
    assert_eq!(first.text, "First.");
    assert_eq!(first.through, through);

    // Whoever looks at the channel in the app sees every post as before.
    let posts = server.get("/api/v1/conversations/1/posts");
    assert_eq!(posts["posts"].as_array().map(Vec::len), Some(12));
    assert_eq!(
        posts["posts"][0]["text"]
            .as_str()
            .map(|text| text.len() > 7000),
        Some(true)
    );

    // The settings name an engine that nobody has, so nothing can be written until that is put right.
    let settings = home.path("config/settings.json");
    let before = std::fs::read_to_string(&settings).ok();
    std::fs::write(&settings, r#"{"engines": {"foreman": "nobody"}}"#).expect("write");
    let through = fill(&server, "Second.");
    assert!(server.stop());
    assert_eq!(summary().expect("the first").text, "First.");
    match before {
        Some(before) => std::fs::write(&settings, before).expect("write"),
        None => std::fs::remove_file(&settings).expect("remove"),
    }
    let _server = home.serve();
    let second = until("the next one", || {
        summary().filter(|summary| summary.text == "Second.")
    });
    assert_eq!(second.through, through);
}

#[test]
fn the_server_writes_the_summary_for_the_person_once_a_channel_is_quiet() {
    let home = Home::with_agents();
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": WORKSITE}));
    let general = server.get("/api/v1/conversations")["conversations"][0]["id"].clone();
    let general = general.as_i64().expect("an id");
    let path = format!("/api/v1/channels/{general}/summary");
    let store = Store::open(&home.path("state/hopper.db")).expect("open");
    let write = |text: &str, at| {
        let post = WritePost {
            text: text.to_owned(),
            key: None,
            mentions: vec![],
            attachments: vec![],
        };
        let post = store.write_post(&Caller::Human, general, &post, at);
        post.expect("a post").id
    };
    // It becomes due by the time alone, two seconds from now, and nothing changes then.
    let at = hopper_server::now() - QUIET_MS + 2000;
    let script = Script::say(&json!({"summary": "Which tea?"}).to_string());
    for _ in 0..14 {
        write("more", at);
    }
    let before = store.changes_after(None).expect("reads").cursor;
    write(&script.words(), at);
    // The posts went in behind the server's back. This change makes it look, and then it waits for the time.
    server.post(
        "/api/v1/channels",
        &json!({"worksite": WORKSITE, "name": "wake"}),
    );
    let summary = until("a summary", || {
        let summary = server.get(&path)["summary"].clone();
        (!summary.is_null()).then_some(summary)
    });
    assert_eq!(summary["text"], "Which tea?");
    assert_eq!(summary["posts_since"], 0);
    assert!(summary["as_of"].as_i64() >= Some(at + QUIET_MS));
    let changes = store.changes_after(Some(before)).expect("reads").changes;
    let told = ChangeBody::SummaryChanged {
        conversation_id: general,
    };
    assert_eq!(changes.iter().filter(|c| c.body == told).count(), 1);
}

/// A server with a worksite, and its Foreman's calls.
struct Channel {
    home: Home,
    server: Server,
}

impl Channel {
    fn new() -> Self {
        let home = Home::with_agents();
        let server = home.serve();
        server.post("/api/v1/worksites", &json!({"key": WORKSITE}));
        let channel = Self { home, server };
        channel.foreman(1);
        channel
    }

    fn store(&self) -> Store {
        Store::open(&self.home.path("state/hopper.db")).expect("open")
    }

    /// Its key is `foreman 1`, `foreman 2` and so on. The one before it is closed.
    fn foreman(&self, n: u64) {
        let store = self.store();
        if n > 1 {
            let before = AgentId::mint(n - 1);
            let closed = store.close_agent(&hopper_domain::Caller::Human, &before, None, 1);
            closed.expect("close");
        }
        let (floor, agent) = (FloorId::mint(n), AgentId::mint(n));
        let worksite = WorksiteKey::parse(WORKSITE).expect("a worksite");
        let opened = store.open_floor(
            &hopper_domain::Caller::Human,
            &worksite,
            (&floor, &agent),
            1,
        );
        opened.expect("a floor");
        let token = NewToken {
            id: TokenId::mint(n),
            secret: &format!("foreman {n}"),
        };
        let started = store.start_session(&SessionId::mint(n), &agent, "fake", &token, 60);
        started.expect("a session");
    }

    fn ask(&self, n: u64, path: &str, body: &Value) -> Value {
        let key = format!("Authorization: Bearer foreman {n}");
        let answer = send(&self.server.host, "POST", path, &[&key], Some(body));
        answer.expect("an answer").json()
    }

    /// What `read_posts` says to a Foreman, or to its subagent.
    fn read_as(&self, n: u64, call: &str, arguments: &Value, by_subagent: bool) -> String {
        let body = json!({
            "call": call, "name": "read_posts", "arguments": arguments, "by_subagent": by_subagent,
        });
        let answer = self.ask(n, "/agent/v1/tool", &body);
        assert_eq!(answer["failed"], false, "{answer}");
        answer["text"].as_str().expect("words").to_owned()
    }

    fn read(&self, call: &str, arguments: &Value) -> String {
        self.read_as(1, call, arguments, false)
    }

    fn summed_up(&self, text: &str) {
        until("the summary", || {
            general_summary(&self.store()).filter(|summary| summary.text == text)
        });
    }
}

/// The page itself, and what is said about it.
fn page(said: &str) -> (Value, &str) {
    let mut found = serde_json::Deserializer::from_str(said).into_iter::<Value>();
    let page = found.next().expect("a page").expect("JSON");
    (page, &said[found.byte_offset()..])
}

fn ids(page: &Value) -> Vec<i64> {
    let posts = page["posts"].as_array().expect("posts").iter();
    posts
        .map(|post| post["id"].as_i64().expect("an id"))
        .collect()
}

fn here() -> Value {
    json!({"channel": "general"})
}

#[test]
fn a_foreman_reads_the_summary_and_the_newest_posts_and_still_gets_what_it_has_not_read() {
    let channel = Channel::new();
    let first = say(&channel.server, "hello");
    let said = channel.read("a", &here());
    let (all, notes) = page(&said);
    assert_eq!((ids(&all), &all["older"]), (vec![first], &json!(false)));
    assert!(
        all.get("summary").is_none() && !notes.contains("summary"),
        "{notes}"
    );

    let through = fill(&channel.server, "They want tea.");
    channel.summed_up("They want tea.");
    let said = channel.read_as(1, "b", &here(), true);
    let (all, notes) = page(&said);
    assert_eq!(all["summary"], "They want tea.");
    assert_eq!(all["summary_through"], through);
    assert_eq!(ids(&all), (through + 1..=through + 10).collect::<Vec<_>>());
    assert_eq!(all["older"], true);
    assert!(notes.contains("open the post behind it"), "{notes}");
    assert!(
        notes.contains("(12 of the posts for you"),
        "a subagent saw them: {notes}"
    );

    // What stands in the summary was never read, so it still comes, and whole.
    let said = channel.read("c", &here());
    assert!(page(&said).1.contains("(2 of the posts for you"), "{said}");
    let new = channel.read("d", &json!({}));
    assert!(new.contains(&"a".repeat(7000)) && new.contains(&"b".repeat(7000)));
    assert!(
        !page(&channel.read("e", &here()))
            .1
            .contains("of the posts for you")
    );

    let one = channel.read("f", &json!({"post": through, "channel": "general"}));
    assert_eq!(page(&one).0["posts"][0]["text"], "b".repeat(7000));
    let before = channel.read("g", &json!({"channel": "general", "before": through + 1}));
    assert_eq!(ids(&page(&before).0), [first, through - 1, through]);
}

#[test]
fn a_foreman_knows_each_post_by_its_number_in_its_worksite() {
    let channel = Channel::new();
    let server = &channel.server;
    let own = server.get("/api/v1/conversations")["conversations"][0]["id"].clone();
    // Another worksite writes first, so that no post here has its id as its number.
    server.post("/api/v1/worksites", &json!({"key": "/work/other"}));
    let all = server.get("/api/v1/conversations")["conversations"].clone();
    let all = all.as_array().expect("conversations").iter();
    let there = all.map(|one| &one["id"]).max_by_key(|id| id.as_i64());
    let path = |id: &Value| format!("/api/v1/conversations/{id}/posts");
    let there = path(there.expect("the other channel"));
    for n in 0..20 {
        server.post(&there, &json!({"text": format!("not for you {n}")}));
    }
    let ask = |text: &str| server.post(&path(&own), &json!({"text": text}));
    let hello = ask("hello");
    assert_eq!((&hello["id"], &hello["number"]), (&json!(21), &json!(1)));

    // What answered a post is known by its number too.
    channel.read("a", &here());
    let answer = json!({"call": "b", "name": "post", "arguments": {"channel": "general", "text": "hi"}, "by_subagent": false});
    let answered = channel.ask(1, "/agent/v1/tool", &answer);
    assert_eq!(answered["failed"], false, "{answered}");
    let all = page(&channel.read("c", &here())).0;
    assert_eq!(ids(&all), [1, 2]);
    assert_eq!(all["posts"][0]["receipts"][0]["by"], 2);
    assert!(
        all["posts"][0].get("number").is_none(),
        "one number is enough"
    );

    let script = Script::say(&json!({"summary": "They want tea (post 3)."}).to_string());
    ask(&format!("{}\n{}", script.words(), "a".repeat(7000)));
    ask(&"b".repeat(7000));
    for n in 0..10 {
        ask(&format!("new {n}"));
    }
    channel.summed_up("They want tea (post 3).");
    let all = page(&channel.read("d", &here())).0;
    assert_eq!(
        (&all["summary_through"], ids(&all)),
        (&json!(4), (5..=14).collect())
    );
    let one = channel.read("e", &json!({"post": 4}));
    assert_eq!(page(&one).0["posts"][0]["text"], "b".repeat(7000));
    let before = channel.read("f", &json!({"channel": "general", "before": 5}));
    assert_eq!(ids(&page(&before).0), [1, 2, 3, 4]);
    // The other worksite has a post 20, and there is none here.
    let body =
        json!({"call": "g", "name": "read_posts", "arguments": {"post": 20}, "by_subagent": false});
    let refused = channel.ask(1, "/agent/v1/tool", &body);
    assert_eq!(refused["failed"], true, "{refused}");

    // The app goes on by ids.
    let page = server.get(&format!("{}?before=23", path(&own)));
    let found: Vec<_> = page["posts"]
        .as_array()
        .expect("posts")
        .iter()
        .map(|post| &post["id"])
        .collect();
    assert_eq!(found, [21, 22]);
}

#[test]
fn a_foreman_is_told_the_open_channels_and_reads_the_summary_in_one() {
    let channel = Channel::new();
    let server = &channel.server;
    fill(server, "They want tea.");
    channel.summed_up("They want tea.");
    server.post("/api/v1/worksites", &json!({"key": "/work/other"}));
    let open = |worksite: &str, name: &str, description: &str| {
        let wanted = json!({"worksite": worksite, "name": name, "description": description});
        let opened = server.post("/api/v1/channels", &wanted);
        opened["id"].as_i64().expect("an id")
    };
    open(WORKSITE, "release", "Versions and when they go out");
    open(WORKSITE, "design", "");
    let gone = open(WORKSITE, "gone", "Not any more");
    let archived = channel
        .store()
        .archive_channel(&Caller::Human, gone, true, 1);
    archived.expect("archive");
    open("/work/other", "elsewhere", "Not yours");

    let list = "The open channels of this worksite. `read_posts` opens one.\n- #design\n- #general\n\
                - #release: Versions and when they go out";
    let told = channel.ask(1, "/agent/v1/compacted", &json!({}));
    let told = told["text"].as_str().expect("a text").to_owned();
    assert!(told.contains("Not read yet"), "{told}");
    assert!(told.ends_with(list), "{told}");
    assert!(!told.contains("They want tea."), "{told}");

    channel.foreman(2);
    let brief = channel.ask(2, "/agent/v1/session", &json!({"conversation": "one"}));
    let told = brief["state"].as_str().expect("a text");
    assert!(told.ends_with(list), "{told}");
    assert!(!told.contains("They want tea."), "{told}");

    let said = channel.read_as(2, "a", &here(), false);
    assert_eq!(page(&said).0["summary"], "They want tea.");
}

#[test]
fn a_foreman_is_told_what_is_missing_when_no_summary_can_be_written() {
    let channel = Channel::new();
    let settings = channel.home.path("config/settings.json");
    std::fs::write(settings, r#"{"engines": {"foreman": "nobody"}}"#).expect("write");
    let long = "é".repeat(7000);
    let last = (0..14).fold(0, |_, _| say(&channel.server, &long));
    let newest: Vec<i64> = (last - 9..=last).collect();
    let said = channel.read("a", &here());
    let (all, notes) = page(&said);
    assert_eq!(ids(&all), newest);
    assert!(all.get("summary").is_none());
    let expected = format!(
        "(4 older posts are missing here, and no summary has them yet. Read them with before {}",
        newest[0]
    );
    assert!(notes.contains(&expected), "{notes}");

    // Ten long ones are too much at once. Those that are cut do not count as read.
    let cut = |all: &Value| {
        let posts = all["posts"].as_array().expect("posts").clone();
        posts
            .iter()
            .map(|post| post["cut"] == true)
            .collect::<Vec<_>>()
    };
    assert_eq!(cut(&all), [[true; 6].as_slice(), &[false; 4]].concat());
    assert!(said.chars().count() < 45_000, "{}", said.len());
    assert!(
        notes.contains("only the beginning") && notes.contains("(10 of the posts for you"),
        "{notes}"
    );
    let older = channel.read("b", &json!({"channel": "general", "before": newest[0]}));
    assert_eq!(
        ids(&page(&older).0),
        (last - 13..newest[0]).collect::<Vec<_>>()
    );
    let opened = channel.read("c", &json!({"post": newest[0]}));
    assert_eq!(page(&opened).0["posts"][0]["text"], json!(long));
    let new = channel.read("d", &json!({}));
    assert_eq!(new.matches(&long).count(), 5);
    assert!(
        !channel
            .read("e", &json!({}))
            .contains("call read_posts again")
    );
}
