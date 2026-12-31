//! Files with posts on the built server, as a browser and as an agent meet them.

use crate::machine::{Home, Server};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot much of an image\xff\x00";
const POSTS: &str = "/api/v1/conversations/1/posts";
const LARGEST: usize = 10 * 1024 * 1024;

/// An answer with a body of any bytes.
pub struct Got {
    pub status: u16,
    head: String,
    pub body: Vec<u8>,
}

impl Got {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("JSON")
    }

    pub fn header(&self, name: &str) -> String {
        let line = self.head.lines().find_map(|line| {
            let (known, value) = line.split_once(": ")?;
            known.eq_ignore_ascii_case(name).then(|| value.to_owned())
        });
        line.unwrap_or_else(|| panic!("no {name} in {}", self.head))
    }
}

pub fn ask(server: &Server, method: &str, path: &str, credential: &str, body: &[u8]) -> Got {
    let mut stream = TcpStream::connect(&server.host).expect("connect");
    let patience = Some(Duration::from_secs(10));
    stream.set_read_timeout(patience).expect("set");
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n{credential}\r\nContent-Length: {}\r\n\r\n",
        server.host,
        body.len()
    );
    stream.write_all(head.as_bytes()).expect("write");
    // A server that refuses a large body does not read all of it.
    let _ = stream.write_all(body);
    let mut raw = Vec::new();
    let _ = stream.read_to_end(&mut raw);
    let cut = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("a head");
    let head = String::from_utf8(raw[..cut].to_vec()).expect("text");
    Got {
        status: head
            .split(' ')
            .nth(1)
            .expect("a status")
            .parse()
            .expect("a number"),
        head,
        body: raw[cut + 4..].to_vec(),
    }
}

pub fn key(server: &Server) -> String {
    format!("Authorization: Bearer {}", server.key)
}

fn send(server: &Server, name: &str, body: &[u8]) -> Got {
    let path = format!("/api/v1/attachments?name={name}");
    ask(server, "POST", &path, &key(server), body)
}

pub fn sent(server: &Server, name: &str, body: &[u8]) -> Value {
    let got = send(server, name, body);
    assert_eq!(got.status, 200, "{}", String::from_utf8_lossy(&got.body));
    got.json()
}

fn path_of(file: &Value) -> String {
    format!(
        "/api/v1/attachments/{}",
        file["id"].as_str().expect("an id")
    )
}

#[test]
fn a_file_goes_with_a_post_and_outlives_a_crash() {
    let home = Home::new();
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    let image = sent(&server, "the%20board.png", PNG);
    let page = b"<html><script>alert(1)</script></html>";
    let text = sent(&server, "..%2Fpage.html", page);
    assert_eq!(
        (&image["type"], &image["size"], &image["name"]),
        (
            &json!("image/png"),
            &json!(PNG.len()),
            &json!("the board.png")
        )
    );
    assert_eq!(
        (&text["type"], &text["name"]),
        (&json!("text/plain"), &json!("page.html"))
    );
    let post = json!({"text": "", "attachments": [image["id"], text["id"]]});
    let post = server.post(POSTS, &post);
    assert_eq!(post["attachments"], json!([image, text]));

    let folder = home.path("state/attachments");
    let mode = |path| std::fs::metadata(path).expect("there").permissions().mode() & 0o777;
    assert_eq!(mode(folder.clone()), 0o700);
    let stored = format!("{}.html", text["id"].as_str().expect("an id"));
    assert_eq!(mode(folder.join(stored)), 0o600);

    server.kill();
    let server = home.serve();
    assert_eq!(server.get(POSTS)["posts"], json!([post]));
    let got = ask(&server, "GET", &path_of(&image), &key(&server), b"");
    assert_eq!((got.status, got.body.as_slice()), (200, PNG));
    assert_eq!(got.header("content-type"), "image/png");
    assert!(got.header("content-disposition").starts_with("inline;"));
    let got = ask(&server, "GET", &path_of(&text), &key(&server), b"");
    assert_eq!((got.status, got.body.as_slice()), (200, page.as_slice()));
    assert_eq!(got.header("content-type"), "text/plain; charset=utf-8");
    assert!(got.header("content-disposition").starts_with("attachment;"));
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; frame-ancestors 'none'; sandbox",
        ),
        ("cross-origin-resource-policy", "same-origin"),
        ("cache-control", "no-store"),
    ] {
        assert_eq!(got.header(name), value);
    }
    // The bytes were taken away behind its back.
    std::fs::remove_dir_all(folder).expect("remove");
    let got = ask(&server, "GET", &path_of(&image), &key(&server), b"");
    assert_eq!(got.status, 404);
    assert!(!home.log().contains("the board") && !home.log().contains("page.html"));
}

#[test]
fn files_are_only_for_who_is_signed_in_and_come_only_from_our_own_page() {
    let home = Home::new();
    let server = home.serve();
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    let file = sent(&server, "a.txt", b"secret");
    let upload = "/api/v1/attachments?name=a.txt";
    for credential in ["X-None: 1", "Authorization: Bearer wrong"] {
        let got = ask(&server, "GET", &path_of(&file), credential, b"");
        assert_eq!(got.status, 401);
        assert_eq!(ask(&server, "POST", upload, credential, b"x").status, 401);
    }
    let cookie = format!("Cookie: {}", server.browser(&home));
    assert_eq!(
        ask(&server, "GET", &path_of(&file), &cookie, b"").status,
        200
    );
    let foreign = format!("{cookie}\r\nOrigin: https://example.com\r\nSec-Fetch-Site: cross-site");
    assert_eq!(ask(&server, "POST", upload, &foreign, b"x").status, 403);
    let own = format!(
        "{cookie}\r\nOrigin: http://{}\r\nSec-Fetch-Site: same-origin",
        server.host
    );
    assert_eq!(ask(&server, "POST", upload, &own, b"x").status, 200);
}

#[test]
fn a_file_that_is_too_large_or_empty_or_nameless_is_refused() {
    let home = Home::new();
    let server = home.serve();
    let most = vec![b'a'; LARGEST];
    assert_eq!(sent(&server, "a.txt", &most)["size"], LARGEST);
    let mut over = most;
    over.push(b'a');
    let long = "a".repeat(201);
    for (name, body, status, word) in [
        ("a.txt", over.as_slice(), 413, "10 MB"),
        ("a.txt", b"", 400, "empty"),
        ("", b"x", 400, "name"),
        (long.as_str(), b"x", 400, "name"),
    ] {
        let got = send(&server, name, body);
        assert_eq!(got.status, status, "{word}");
        let message = got.json()["message"].as_str().expect("words").to_owned();
        assert!(message.contains(word), "{message}");
    }
    let got = ask(
        &server,
        "GET",
        "/api/v1/attachments/at_1",
        &key(&server),
        b"",
    );
    assert_eq!(got.status, 404);
    let left = std::fs::read_dir(home.path("state/attachments")).expect("list");
    assert_eq!(left.count(), 1, "nothing is kept of what was refused");
}
