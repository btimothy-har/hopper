//! A worksite that moves from one Hopper to another, over HTTP and as the person does it.

use crate::agents::{Crew, line_of, posts, say};
use crate::files::{Got, ask, key, sent};
use crate::machine::{Home, Server, empty_repository, in_address, until};
use hopper_domain::Caller::{self, Human};
use hopper_domain::routines::{Days, TimeOfDay, Weekday, Zones};
use hopper_domain::{AgentId, FloorId, JobId, SessionId, TokenId, WorksiteKey};
use hopper_fake_engine::{Script, Step};
use hopper_store::{NewToken, SetRoutine, Store, WriteEntry};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Write;
use std::net::{Shutdown, TcpStream};
use std::path::Path;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot much of an image\xff\x00";
const SETUP: &str = "make ready && touch done";
const EXPORTS: &str = "/api/v1/exports";
const IMPORTS: &str = "/api/v1/imports";

struct Utc;

impl Zones for Utc {
    fn own(&self) -> Option<String> {
        Some("UTC".into())
    }

    fn find(&self, name: &str) -> Option<String> {
        (name == "UTC").then(|| name.to_owned())
    }

    fn offset(&self, _: &str, _: i64) -> Option<i64> {
        Some(0)
    }
}

fn worksite(folder: &str) -> WorksiteKey {
    WorksiteKey::parse(folder).expect("a worksite")
}

fn store(home: &Home) -> Store {
    Store::open(&home.path("state/hopper.db")).expect("open")
}

/// A Hopper with a worksite that has something of everything, and with settings for it. Its Foreman and one Job are
/// open. Answers with the folder.
fn first() -> (Home, String) {
    let home = Home::new();
    let repository = empty_repository(&home);
    let settings = json!({
        "port": 0,
        "worksite_engines": {&repository: {"operator": "not-on-the-other-machine"}},
        "worksite_models": {&repository: {"fake": {"foreman": {"model": "large", "effort": "high"}}}},
        "copies": {&repository: {"folder": home.path("copies"), "only": ["libs/shared"]}},
        "setup": {&repository: SETUP},
    });
    std::fs::write(home.path("config/settings.json"), settings.to_string()).expect("settings");
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/before"}));
    server.post(
        "/api/v1/worksites",
        &json!({"key": repository, "label": "Shop"}),
    );
    let all = server.get("/api/v1/worksites");
    assert_eq!(all["worksites"].as_array().map(Vec::len), Some(2));
    let general = channel(&server, &repository, "general");
    let files = [
        sent(&server, "board.png", PNG),
        sent(&server, "notes.txt", b"words"),
    ];
    let post = json!({"text": "Look at these", "attachments": [files[0]["id"], files[1]["id"]]});
    server.post(&format!("/api/v1/conversations/{general}/posts"), &post);
    server.post(
        "/api/v1/channels",
        &json!({"worksite": repository, "name": "ideas"}),
    );
    for (title, waits_for) in [("One", json!([])), ("Two", json!([1]))] {
        let ticket = json!({
            "worksite": repository, "title": title, "body": "Do it.", "labels": ["bug"], "waits_for": waits_for,
        });
        server.post("/api/v1/tickets", &ticket);
    }
    assert!(server.stop());

    let store = store(&home);
    let (floor, agent) = (FloorId::mint(501), AgentId::mint(501));
    let key = worksite(&repository);
    store
        .record_floor(&floor, &key, &agent, 1)
        .expect("a floor");
    store
        .record_job(&JobId::mint(502), &floor, "swift", &AgentId::mint(502), 1)
        .expect("a job");
    let token = NewToken {
        id: TokenId::mint(501),
        secret: "the key of a run",
    };
    let session = SessionId::mint(501);
    store
        .start_session(&session, &agent, "fake", &token, 1)
        .expect("a run");
    let by = Caller::Foreman {
        agent,
        floor: floor.clone(),
    };
    for text in ["Ask before a release.", "Blue is the colour."] {
        let note = WriteEntry {
            text: text.into(),
            evidence: None,
            standing_rule: true,
            key: None,
        };
        store.write_entry(&by, &floor, &note, 2).expect("a note");
    }
    let routine = SetRoutine {
        name: "Morning look".into(),
        words: "Look at the board.".into(),
        channel: "general".into(),
        days: Days::try_from(Weekday::ALL.to_vec()).expect("days"),
        time: TimeOfDay::parse("08:00").expect("a time"),
        zone: None,
        on: None,
    };
    store
        .set_routine(&Human, &key, &routine, &Utc, hopper_server::now())
        .expect("a routine");
    (home, repository)
}

/// Another Hopper, with a worksite of its own, a file in it, and a clone that is no worksite yet.
fn second() -> (Home, String) {
    let home = Home::with(r#"{"port": 0, "log_days": 3, "setup": {"/work/theirs": "true"}}"#);
    let clone = empty_repository(&home);
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/theirs"}));
    let file = sent(&server, "theirs.png", PNG);
    let post = json!({"text": "theirs", "attachments": [file["id"]]});
    server.post("/api/v1/conversations/1/posts", &post);
    let ticket = json!({"worksite": "/work/theirs", "title": "Theirs", "body": "Do it."});
    server.post("/api/v1/tickets", &ticket);
    assert!(server.stop());
    (home, clone)
}

fn talks(server: &Server, worksite: &str) -> Vec<Value> {
    let path = format!("/api/v1/conversations?worksite={}", in_address(worksite));
    let all = server.get(&path);
    all["conversations"].as_array().expect("a list").clone()
}

fn channel(server: &Server, worksite: &str, name: &str) -> i64 {
    let all = talks(server, worksite);
    let found = all.iter().find(|talk| talk["name"] == name);
    found.expect("a channel")["id"].as_i64().expect("an id")
}

/// All that the web app shows of a worksite, without what only one store knows.
fn shown(server: &Server, worksite: &str) -> Value {
    fn strip(json: &mut Value) {
        match json {
            Value::Object(fields) => {
                for only_here in ["conversation_id", "worksite", "read_through"] {
                    fields.remove(only_here);
                }
                if fields.get("id").is_some_and(Value::is_number) {
                    fields.remove("id");
                }
                fields.values_mut().for_each(strip);
            }
            Value::Array(all) => all.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let at = in_address(worksite);
    let tickets = server.get(&format!("/api/v1/tickets?worksite={at}"));
    let each = tickets["tickets"].as_array().expect("a list").iter();
    let details: Vec<Value> = each
        .map(|t| server.get(&format!("/api/v1/tickets/{}?worksite={at}", t["number"])))
        .collect();
    // The line of an agent is listed only while the agent is open, and none is after a move.
    let said: Vec<Value> = talks(server, worksite)
        .into_iter()
        .filter(|talk| talk["kind"] != "direct")
        .map(|talk| {
            let posts = posts(server, talk["id"].as_i64().expect("an id"));
            json!([talk, posts])
        })
        .collect();
    let mut all = json!({
        "tickets": tickets,
        "details": details,
        "talks": said,
        "labels": server.get(&format!("/api/v1/labels?worksite={at}")),
        "routines": server.get(&format!("/api/v1/routines?worksite={at}")),
    });
    strip(&mut all);
    all
}

/// Every file under a folder with its bytes, but the store, the logs and what tells of the running server.
fn files_of(home: &Home) -> BTreeMap<String, Vec<u8>> {
    fn look(folder: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
        // The server may be taking a folder away just now.
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let (path, name) = (entry.path(), entry.path().display().to_string());
            let is_the_servers = [
                "/hopper.db",
                "/logs",
                "/server.",
                "/backups",
                "/tools",
                "/.git",
            ]
            .iter()
            .any(|part| name.contains(part));
            if is_the_servers {
                continue;
            }
            if path.is_dir() {
                look(&path, found);
            } else {
                found.insert(name, std::fs::read(&path).unwrap_or_default());
            }
        }
    }
    let mut found = BTreeMap::new();
    look(home.folder(), &mut found);
    found
}

/// All that an import that does not happen has to leave as it was.
fn state(home: &Home, server: &Server) -> (Value, Value, BTreeMap<String, Vec<u8>>) {
    let worksites = server.get("/api/v1/worksites");
    (worksites, shown(server, "/work/theirs"), files_of(home))
}

fn export(server: &Server, folder: &str) -> (Value, Vec<u8>) {
    let export = server.post(EXPORTS, &json!({"worksite": folder}));
    let path = format!("{EXPORTS}/{}", export["id"].as_str().expect("an id"));
    let got = ask(server, "GET", &path, &key(server), b"");
    assert_eq!(got.status, 200);
    assert_eq!(got.body.len(), export["size"]);
    assert_eq!(
        got.header("content-disposition"),
        "attachment; filename*=UTF-8''Shop.hopper"
    );
    (export, got.body)
}

fn arrive(server: &Server, file: &[u8]) -> Got {
    ask(server, "POST", IMPORTS, &key(server), file)
}

fn arrived(server: &Server, file: &[u8]) -> Value {
    let got = arrive(server, file);
    assert_eq!(got.status, 200, "{}", String::from_utf8_lossy(&got.body));
    got.json()
}

fn taking(import: &Value) -> String {
    format!("{IMPORTS}/{}", import["id"].as_str().expect("an id"))
}

fn words(got: &Got) -> String {
    got.json()["message"].as_str().expect("words").to_owned()
}

#[test]
fn a_worksite_moves_to_another_hopper_and_its_foreman_works_on() {
    let ((old, folder), (new, clone)) = (first(), second());
    // As a file from an older Hopper has it: no engine for two of the roles.
    let mut by_hand: Value = serde_json::from_str(
        &std::fs::read_to_string(old.path("config/settings.json")).expect("settings"),
    )
    .expect("JSON");
    by_hand["worksite_engines"] = json!({&folder: {"operator": "not-on-the-other-machine"}});
    std::fs::write(old.path("config/settings.json"), by_hand.to_string()).expect("settings");
    let from = old.serve();
    let to = new.serve();
    let theirs = shown(&to, "/work/theirs");
    // What the other machine has set for all, which is not its default.
    let there = to.get("/api/v1/settings");
    let set_there = &there["known_engines"][1];
    let for_all = json!({"foreman": set_there, "operator": set_there, "checker": set_there});
    let change = json!({"version": there["version"], "engines": for_all});
    to.good("PATCH", "/api/v1/settings", Some(&change));

    let (export, file) = export(&from, &folder);
    assert_eq!(export["open_jobs"], json!(["swift"]));
    let import = arrived(&to, &file);
    let was = [&import["name"], &import["folder"], &import["open_jobs"]];
    assert_eq!(was, [&json!("Shop"), &json!(folder), &json!(["swift"])]);
    for (what, count) in [
        ("channels", 2),
        ("tickets", 2),
        ("notes", 2),
        ("routines", 1),
    ] {
        assert_eq!(import[what], count, "{what}");
    }
    assert_eq!(
        (&import["setup"], &import["had_copies_folder"]),
        (&json!(SETUP), &json!(true))
    );
    // Nothing has happened yet.
    assert_eq!(
        to.get("/api/v1/worksites")["worksites"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );

    let added = to.post(&taking(&import), &json!({"folder": clone}));
    assert_eq!(added, json!({"key": clone, "label": "Shop", "former": []}));
    let mut before = shown(&from, &folder);
    let mut after = shown(&to, &clone);
    for part in ["tickets", "details", "talks", "labels", "routines"] {
        assert_eq!(before[part].take(), after[part].take(), "{part}");
    }
    assert_eq!(shown(&to, "/work/theirs"), theirs);

    // The settings, but for the folder of the old machine and the command that nobody agreed to.
    let settings = to.get("/api/v1/settings");
    assert_eq!(settings["problem"], Value::Null);
    let engines =
        json!({"foreman": set_there, "operator": "not-on-the-other-machine", "checker": set_there});
    assert_eq!(settings["worksite_engines"][&clone], engines);
    let model = &settings["worksite_models"][&clone]["fake"]["foreman"];
    assert_eq!(model, &json!({"model": "large", "effort": "high"}));
    assert_eq!(
        settings["copies"][&clone],
        json!({"folder": null, "only": ["libs/shared"]})
    );
    assert_eq!(settings["setup"], json!({"/work/theirs": "true"}));
    assert_eq!(settings["log_days"], 3);

    // The files of its posts.
    let general = channel(&to, &clone, "general");
    let post = &posts(&to, general)[0];
    for (n, bytes) in [PNG, b"words"].into_iter().enumerate() {
        let id = post["attachments"][n]["id"].as_str().expect("an id");
        let got = ask(
            &to,
            "GET",
            &format!("/api/v1/attachments/{id}"),
            &key(&to),
            b"",
        );
        assert_eq!((got.status, got.body.as_slice()), (200, bytes));
    }

    // A Foreman starts there, finds the notes and the ticket, and goes on with the next numbers.
    let agent = AgentId::mint(700);
    let mut crew = Crew { home: new, runs: 0 };
    let (floor, key) = (FloorId::mint(700), worksite(&clone));
    crew.store()
        .open_floor(&Human, &key, (&floor, &agent), hopper_server::now())
        .expect("a Foreman");
    let run = crew.enlist(&agent);
    let _engineer = crew.launch(&to, &run);
    let call = |tool: &str, arguments: Value| Step::Call {
        tool: tool.into(),
        arguments,
    };
    let steps = [
        call(
            "file_ticket",
            json!({"title": "Three", "body": "The next one."}),
        ),
        call("write_note", json!({"text": "It goes on."})),
        call("post", json!({"channel": "general", "text": "I am here."})),
    ];
    let line = line_of(&to, &agent);
    say(&to, line, &Script::then_say(steps, "done"));
    until("its post", || {
        let last = posts(&to, general).pop()?;
        (last["text"] == "I am here.").then_some(())
    });
    let ticket = to.get(&format!(
        "/api/v1/tickets/3?worksite={}",
        in_address(&clone)
    ));
    assert_eq!(ticket["title"], "Three");
    let notes = to.get(&format!("/api/v1/agents/{agent}/scratchpad"));
    let notes: Vec<_> = notes["entries"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|note| (note["id"].clone(), note["text"].clone()))
        .collect();
    let expected = [
        (1, "Ask before a release."),
        (2, "Blue is the colour."),
        (3, "It goes on."),
    ];
    assert_eq!(notes, expected.map(|(id, text)| (json!(id), json!(text))));
}

#[test]
fn the_set_up_command_comes_along_only_when_the_person_says_so() {
    let ((old, folder), (new, clone)) = (first(), second());
    let (_, file) = export(&old.serve(), &folder);
    let server = new.serve();
    let import = arrived(&server, &file);
    assert_eq!(import["setup"], SETUP);
    server.post(
        &taking(&import),
        &json!({"folder": clone, "with_setup": true}),
    );
    let settings = server.get("/api/v1/settings");
    assert_eq!(
        settings["setup"],
        json!({"/work/theirs": "true", clone: SETUP})
    );
}

/// Whatever no import would take is said while the worksite is still where it was, and there is no file to fetch.
#[test]
fn an_export_gives_out_only_what_an_import_takes() {
    let (home, folder) = first();
    let server = home.serve();
    let title = "This title is put wrong by hand";
    let ticket = json!({"worksite": folder, "title": title, "body": "Do it."});
    assert_eq!(server.post("/api/v1/tickets", &ticket)["number"], 3);
    assert!(server.stop());
    // Something that no rule lets through today, in the store itself and as long as what was there.
    let put = |what: &str, instead: &str| {
        assert_eq!(what.len(), instead.len());
        // Whoever closes a store last puts all of it into the one file.
        drop(store(&home));
        let path = home.path("state/hopper.db");
        let mut bytes = std::fs::read(&path).expect("the store");
        let places: Vec<usize> = (0..bytes.len() - what.len())
            .filter(|at| bytes[*at..].starts_with(what.as_bytes()))
            .collect();
        assert!(!places.is_empty(), "it is not in the store");
        for at in places {
            bytes[at..at + what.len()].copy_from_slice(instead.as_bytes());
        }
        std::fs::write(&path, bytes).expect("the store");
    };
    let wrong = title.replace("This", "Odd\n");
    put(title, &wrong);
    let server = home.serve();
    let before = files_of(&home);
    let ask = |server: &Server| server.ask("POST", EXPORTS, Some(&json!({"worksite": folder})));
    let refused = |server: &Server, named: &str| {
        let why = ask(server).refused(400, "invalid");
        assert!(why.starts_with(named), "{named}: {why}");
        assert!(why.contains("put that right"), "{why}");
        assert!(!why.contains("Odd"), "{why}");
        assert_eq!(files_of(&home).len(), before.len(), "no file is left");
    };
    refused(&server, "the title of ticket 3 ");
    assert!(server.stop());
    put(&wrong, title);
    let server = home.serve();

    let config = home.path("config/settings.json");
    let right = std::fs::read_to_string(&config).expect("settings");
    let wrong = right.replace(SETUP, r"Odd\u202e");
    assert_ne!(right, wrong);
    std::fs::write(&config, wrong).expect("settings");
    refused(&server, "the set-up command");
    std::fs::write(&config, right).expect("settings");

    // Put right, it goes out, and only the file itself waits.
    let export = ask(&server);
    assert_eq!(export.status, 200);
    let mut after = files_of(&home);
    after.retain(|name, _| !before.contains_key(name));
    assert_eq!(after.len(), 1, "{:?}", after.keys());
    assert!(after.keys().all(|name| name.ends_with("worksite.hopper")));
}

/// The file with one text in it changed, and the sum that is right for that.
fn forged(file: &[u8], what: &str, instead: &str) -> Vec<u8> {
    let end = br#"{"end":"#;
    let end = file
        .windows(end.len())
        .rposition(|w| w == end)
        .expect("an end");
    let what = what.as_bytes();
    let at = file
        .windows(what.len())
        .position(|w| w == what)
        .expect("the text");
    let mut out = file[..at].to_vec();
    out.extend(instead.as_bytes());
    out.extend(&file[at + what.len()..end]);
    let sum: String = Sha256::digest(&out)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    out.extend(format!("{{\"end\":\"{sum}\"}}\n").as_bytes());
    out
}

#[test]
fn an_import_is_refused_in_words_and_can_be_tried_again() {
    let ((old, folder), (new, clone)) = (first(), second());
    let (_, file) = export(&old.serve(), &folder);
    let server = new.serve();
    let before = state(&new, &server);

    // What is no file of ours, or is too large. Nobody sends the whole of that.
    let got = arrive(&server, b"PK a zip");
    assert_eq!(got.status, 400);
    assert!(
        words(&got).contains("choose the file that Export gave you"),
        "{}",
        words(&got)
    );
    let too_long = format!("{}\r\nX-Rest: 1\r\nExpect: nothing", key(&server));
    let large = claims_to_be_large(&server, &too_long);
    assert!(large.starts_with("HTTP/1.1 413 "), "{large}");
    assert!(
        large.contains("larger than one that Hopper writes"),
        "{large}"
    );

    // Names that lead out of the folder for files, and settings that would be wrong here.
    for (what, instead) in [
        (r#""id":"at_"#, r#""id":"../at_"#),
        (r#"{"file":"at_"#, r#"{"file":"../../at_"#),
        (r#""name":"board.png""#, r#""name":"../../../board.png""#),
        (r#""only":["libs/shared"]"#, r#""only":["../../elsewhere"]"#),
        (r#""model":"large""#, r#""model":"--run this""#),
        (SETUP, r"make \u202e"),
    ] {
        let got = arrive(&server, &forged(&file, what, instead));
        assert_eq!(got.status, 400, "{instead}");
        assert!(words(&got).contains("export"), "{instead}: {}", words(&got));
    }
    assert_eq!(state(&new, &server), before);

    // It is chosen once, and a folder that will not do can be put right.
    let import = arrived(&server, &file);
    let take = |folder: &str| {
        let body = json!({"folder": folder});
        server.ask("POST", &taking(&import), Some(&body))
    };
    let plain = new.path("plain");
    std::fs::create_dir(&plain).expect("a folder");
    let why = take(plain.to_str().expect("text")).refused(400, "invalid");
    assert!(why.contains("not in a git repository"), "{why}");
    let why = take("/not/there").refused(400, "invalid");
    assert!(why.contains("there is no folder"), "{why}");
    assert_eq!(state(&new, &server).0, before.0);
    server.post("/api/v1/worksites", &json!({"key": clone}));
    let ticket = json!({"worksite": clone, "title": "In use", "body": "Do it."});
    server.post("/api/v1/tickets", &ticket);
    let why = take(&clone).refused(409, "conflict");
    assert!(why.contains("choose the folder of another clone"), "{why}");
    let other = new.path("other");
    std::fs::create_dir(&other).expect("a folder");
    std::fs::rename(new.path("repo/.git"), other.join(".git")).expect("another clone");
    let other = other.to_str().expect("text");
    assert_eq!(take(other).status, 200);
    // It is used up, and another copy of it is not taken.
    let why = take(other).refused(404, "not_found");
    assert!(why.contains("choose it again"), "{why}");
    let import = arrived(&server, &file);
    let again = server.ask("POST", &taking(&import), Some(&json!({"folder": other})));
    again.refused(409, "conflict");
}

/// The answer to a request that says it has three gigabytes to send, and sends nothing.
fn claims_to_be_large(server: &Server, credential: &str) -> String {
    let mut stream = TcpStream::connect(&server.host).expect("connect");
    let head = format!(
        "POST {IMPORTS} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n{credential}\r\nContent-Length: 3221225472\r\n\r\n",
        server.host
    );
    stream.write_all(head.as_bytes()).expect("write");
    let mut said = Vec::new();
    let _ = std::io::Read::read_to_end(&mut stream, &mut said);
    String::from_utf8(said).expect("text")
}

#[test]
fn an_import_that_is_cut_off_leaves_everything_as_it_was() {
    let ((old, folder), (new, clone)) = (first(), second());
    let (_, file) = export(&old.serve(), &folder);
    let server = new.serve();
    let before = state(&new, &server);

    // The connection goes in the middle of the file.
    let mut stream = TcpStream::connect(&server.host).expect("connect");
    let head = format!(
        "POST {IMPORTS} HTTP/1.1\r\nHost: {}\r\n{}\r\nContent-Length: {}\r\n\r\n",
        server.host,
        key(&server),
        file.len()
    );
    stream.write_all(head.as_bytes()).expect("write");
    stream.write_all(&file[..file.len() / 2]).expect("write");
    until("the first half", || {
        let moving = std::fs::read_dir(new.path("state/moving")).ok()?;
        (moving.count() > 0).then_some(())
    });
    stream.shutdown(Shutdown::Both).expect("hang up");
    until("the half to go", || {
        (files_of(&new) == before.2).then_some(())
    });
    assert_eq!(state(&new, &server), before);
    // Half of it that says it is all.
    let got = arrive(&server, &file[..file.len() / 2]);
    assert!(words(&got).contains("cut off"), "{}", words(&got));
    assert_eq!(state(&new, &server), before);

    // The second of the two files cannot be written, once the first one is.
    let import = arrived(&server, &file);
    let ids: Vec<String> = file
        .split(|b| *b == b'\n')
        .filter_map(|line| serde_json::from_slice::<Value>(line).ok())
        .filter_map(|line| Some(line["file"].as_str()?.to_owned()))
        .collect();
    let in_the_way = new
        .path("state/attachments")
        .join(format!("{}.txt", ids[1]));
    std::fs::create_dir(&in_the_way).expect("a folder");
    let take = || {
        server.ask(
            "POST",
            &taking(&import),
            Some(&json!({"folder": clone, "with_setup": true})),
        )
    };
    take().refused(500, "internal");
    std::fs::remove_dir(&in_the_way).expect("out of the way");
    let without_waiting =
        |(worksites, theirs, mut files): (Value, Value, BTreeMap<String, Vec<u8>>)| {
            files.retain(|name, _| !name.contains("/state/moving/"));
            (worksites, theirs, files)
        };
    assert_eq!(without_waiting(state(&new, &server)), before);

    // The settings cannot be written, and those are the last thing before the end.
    let config = new.path("config");
    let mode = |mode| {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
        std::fs::set_permissions(&config, mode).expect("set");
    };
    mode(0o500);
    let why = take().refused(503, "unavailable");
    mode(0o700);
    assert!(
        why.contains("settings.json") || why.contains("settings.part"),
        "{why}"
    );
    assert_eq!(without_waiting(state(&new, &server)), before);

    // The server dies while the file waits for the yes.
    let import = arrived(&server, &file);
    server.kill();
    let server = new.serve();
    assert_eq!(state(&new, &server), before);
    let take =
        |import: &Value| server.ask("POST", &taking(import), Some(&json!({"folder": clone})));
    take(&import).refused(404, "not_found");
    // And after all that it can still be done.
    assert_eq!(take(&arrived(&server, &file)).status, 200);
}

#[test]
fn only_the_person_who_is_signed_in_exports_and_imports() {
    let (home, folder) = first();
    let server = home.serve();
    let (export, _) = export(&server, &folder);
    let fetch = format!("{EXPORTS}/{}", export["id"].as_str().expect("an id"));
    let wanted = json!({"worksite": folder}).to_string();
    let take = json!({"folder": folder}).to_string();
    let json = "Content-Type: application/json";
    let routes = [
        ("POST", EXPORTS, wanted.as_bytes()),
        ("GET", &fetch, b""),
        ("POST", IMPORTS, b"hopper-worksite 1\n"),
        ("POST", "/api/v1/imports/1", take.as_bytes()),
    ];
    let cookie = server.browser(&home);
    for (method, path, body) in routes {
        for (who, status) in [
            ("X-None: 1".to_owned(), 401),
            // The run of a Foreman of this very worksite.
            ("Authorization: Bearer the key of a run".to_owned(), 403),
        ] {
            let got = ask(&server, method, path, &format!("{who}\r\n{json}"), body);
            assert_eq!(got.status, status, "{method} {path} {who}");
        }
        // Another page in the person's browser.
        if method == "POST" {
            let foreign = format!("Cookie: {cookie}\r\nOrigin: https://example.com\r\n{json}");
            assert_eq!(ask(&server, method, path, &foreign, body).status, 403);
        }
    }
    let got = ask(&server, "GET", &fetch, &format!("Cookie: {cookie}"), b"");
    assert_eq!(got.status, 200);
    let path = format!("{EXPORTS}/0123456789abcdef");
    assert_eq!(ask(&server, "GET", &path, &key(&server), b"").status, 404);
}
