//! The live feed.

use crate::machine::{Feed, Home, Server, open};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};

const CHANGES: &str = "/api/v1/changes";

fn key(server: &Server) -> String {
    format!("Authorization: Bearer {}", server.key)
}

fn file(server: &Server, title: &str) -> Value {
    let ticket = json!({"worksite": "/work/repo", "title": title, "body": "Do it."});
    server.post("/api/v1/tickets", &ticket)
}

#[test]
fn a_change_is_told_as_it_happens_and_carries_no_words() {
    let home = Home::new();
    let server = home.serve();
    let mut feed = Feed::open(&server, CHANGES, &[&key(&server)]);
    let ready = feed.expect("ready");
    assert_eq!(ready.data, json!({"cursor": ready.id}));

    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    file(&server, "a secret plan");
    let mut last = ready.id;
    let mut told = Vec::new();
    while told.last().is_none_or(|kind| kind != "ticket_filed") {
        let change = feed.expect("change");
        assert_eq!(change.data["id"], change.id);
        assert!(change.id > last, "changes come in order");
        assert!(!change.data.to_string().contains("secret"));
        last = change.id;
        told.push(change.data["type"].as_str().expect("a type").to_owned());
    }
    assert_eq!(told.first().map(String::as_str), Some("worksite_added"));
}

/// The header by which nginx, which holds answers back as it comes, passes each event on at once.
#[test]
fn a_proxy_is_asked_not_to_hold_the_feed_back() {
    let home = Home::new();
    let server = home.serve();
    let mut said = BufReader::new(
        open(&server.host, "GET", CHANGES, &[&key(&server)], None).expect("connect"),
    );
    let mut head = Vec::new();
    loop {
        let mut line = String::new();
        said.read_line(&mut line).expect("read the headers");
        if line.trim().is_empty() {
            break;
        }
        head.push(line.trim().to_ascii_lowercase());
    }
    assert!(
        head.contains(&"x-accel-buffering: no".to_owned()),
        "{head:?}"
    );
}

#[test]
fn whoever_comes_back_is_told_what_they_missed() {
    let home = Home::new();
    let server = home.serve();
    let key = key(&server);
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    let mut feed = Feed::open(&server, CHANGES, &[&key]);
    let seen = feed.expect("ready").id;
    drop(feed);
    for n in 0..3 {
        file(&server, &format!("ticket {n}"));
    }
    let stopped = server.stop();
    assert!(stopped);
    let server = home.serve();

    let filed = |feed: &mut Feed| {
        let mut numbers = Vec::new();
        while numbers.len() < 3 {
            let change = feed.expect("change").data;
            if change["type"] == "ticket_filed" {
                numbers.push(change["number"].as_i64().expect("a number"));
            }
        }
        numbers
    };
    let mut feed = Feed::open(&server, &format!("{CHANGES}?after={seen}"), &[&key]);
    assert_eq!(feed.expect("ready").id, seen);
    assert_eq!(filed(&mut feed), [1, 2, 3]);

    // The header is newer than the address, which a browser sends again as it was.
    let last = format!("Last-Event-ID: {seen}");
    let mut feed = Feed::open(&server, &format!("{CHANGES}?after=0"), &[&key, &last]);
    assert_eq!(feed.expect("ready").id, seen);
    assert_eq!(filed(&mut feed), [1, 2, 3]);
}

#[test]
fn a_position_that_means_nothing_reads_everything_again() {
    let home = Home::new();
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    for after in ["999999", "-5", "word"] {
        let path = format!("{CHANGES}?after={after}");
        let mut feed = Feed::open(&server, &path, &[&key(&server)]);
        let start = feed.expect("resync");
        file(&server, "next");
        assert!(feed.expect("change").id > start.id);
    }
}

#[test]
fn many_writers_at_once_lose_no_change() {
    let home = Home::new();
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    let mut feeds: Vec<Feed> = (0..3)
        .map(|_| Feed::open(&server, CHANGES, &[&key(&server)]))
        .collect();
    for feed in &mut feeds {
        feed.expect("ready");
    }
    std::thread::scope(|scope| {
        for writer in 0..4 {
            let server = &server;
            scope.spawn(move || {
                for n in 0..10 {
                    file(server, &format!("{writer}-{n}"));
                }
            });
        }
    });
    for feed in &mut feeds {
        let (mut last, mut numbers) = (0, Vec::new());
        while numbers.len() < 40 {
            let change = feed.expect("change");
            assert!(change.id > last);
            last = change.id;
            if change.data["type"] == "ticket_filed" {
                numbers.push(change.data["number"].as_i64().expect("a number"));
            }
        }
        assert_eq!(numbers, (1..=40).collect::<Vec<_>>());
    }
}
