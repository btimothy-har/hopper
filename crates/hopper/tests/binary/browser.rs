//! Sign-in, and what keeps other sites and other people out.

use crate::machine::{Answer, Feed, Home, Server, send};
use hopper_domain::TokenId;
use hopper_domain::sign_in::SignInCode;
use hopper_store::{NewToken, Store};
use serde_json::json;

#[test]
fn a_link_signs_one_browser_in_once() {
    let home = Home::new();
    let server = home.serve();
    let link = home.say(&["link", "https://box.example.net/"]);
    let path = link.trim().strip_prefix("https://box.example.net");
    let path = path.expect("the address that was asked for");

    // A program that only looks does not use it up.
    server.plain("HEAD", path, &[]);
    let used = server.plain("GET", path, &["X-Forwarded-Proto: https"]);
    assert_eq!((used.status, used.header("location")), (303, Some("/")));
    let cookie = used.header("set-cookie").expect("a cookie").to_owned();
    for part in [
        "HttpOnly",
        "SameSite=Strict",
        "Path=/",
        "Secure",
        "Max-Age=7776000",
    ] {
        assert!(cookie.contains(part), "{cookie} has no {part}");
    }
    let again = server.plain("GET", path, &[]);
    assert_eq!(again.header("location"), Some("/?sign-in=failed"));
    assert_eq!(again.header("set-cookie"), None);
    for bad in ["/sign-in", "/sign-in?t=", "/sign-in?t=guess"] {
        let answer = server.plain("GET", bad, &[]);
        assert_eq!(answer.header("location"), Some("/?sign-in=failed"));
    }

    let pair = cookie.split(';').next().expect("a pair");
    let me = server.plain("GET", "/api/v1/me", &[&format!("Cookie: x=1; {pair}")]);
    assert_eq!(me.json(), json!({"person": {"kind": "human"}}));
}

/// Sends a code as the sign-in page does, with `headers` for where it comes from.
fn try_code(server: &Server, code: &str, headers: &[&str]) -> Answer {
    let body = json!({"code": code});
    send(
        &server.host,
        "POST",
        "/api/v1/sign-in",
        headers,
        Some(&body),
    )
    .expect("an answer")
}

/// Six digits that are not `code`.
fn other_than(code: &str) -> String {
    let last = if code.ends_with('0') { "1" } else { "0" };
    format!("{}{last}", &code[..5])
}

#[test]
fn a_code_signs_one_browser_in_once() {
    let home = Home::new();
    let server = home.serve();
    let own = format!("Origin: https://{}", server.host);
    let own = [own.as_str(), "X-Forwarded-Proto: https"];
    let said = home.say(&["code"]);
    let code = said.trim_end();
    assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()));

    let used = try_code(&server, &format!("{} {}", &code[..3], &code[3..]), &own);
    assert_eq!(used.status, 204, "{}", used.body);
    let cookie = used.header("set-cookie").expect("a cookie");
    let (pair, rest) = cookie.split_once("; ").expect("attributes");
    let link = home.say(&["link", "https://box.example.net"]);
    let path = link.trim().strip_prefix("https://box.example.net");
    let by_link = server.plain("GET", path.expect("a path"), &own);
    let by_link = by_link.header("set-cookie").expect("a cookie");
    assert_eq!(by_link.split_once("; ").expect("attributes").1, rest);
    let me = server.plain("GET", "/api/v1/me", &[&format!("Cookie: {pair}")]);
    assert_eq!(me.status, 200);

    let again = try_code(&server, code, &own);
    again.refused(403, "forbidden");
    assert_eq!(again.header("set-cookie"), None);
}

#[test]
fn every_code_that_does_not_work_gets_the_same_answer_and_a_link_still_works() {
    let home = Home::new();
    let server = home.serve();
    let own = format!("Origin: http://{}", server.host);
    let refusal = |code: &str| try_code(&server, code, &[&own]).refused(403, "forbidden");

    let never_made = refusal("012345");
    assert!(never_made.contains("`hopper code`"), "{never_made}");
    let code = home.say(&["code"]);
    let code = code.trim_end();
    let wrong = other_than(code);
    let link = home.say(&["link"]);
    for _ in 0..5 {
        assert_eq!(refusal(&wrong), never_made);
    }
    assert_eq!(refusal(code), never_made, "ended by the fifth wrong try");
    let used = home.say(&["code"]);
    assert_eq!(try_code(&server, &used, &[&own]).status, 204);
    assert_eq!(refusal(used.trim_end()), never_made, "used");
    let store = Store::open(&home.path("state/hopper.db")).expect("open");
    let link_row = NewToken {
        id: TokenId::mint(1),
        secret: "a-link-nobody-has",
    };
    let old = SignInCode::parse("012345").expect("six digits");
    store.add_code(&link_row, &old, 0).expect("made in 1970");
    assert_eq!(refusal("012345"), never_made, "expired");
    // A slip that cannot be a code is no try, and is not repeated.
    let slip = try_code(&server, "01234x", &[&own]).refused(400, "invalid");
    assert!(slip.contains("six digits") && !slip.contains("01234"));

    let path = link.trim().strip_prefix(&format!("http://{}", server.host));
    let by_link = server.plain("GET", path.expect("its own address"), &[]);
    assert_eq!(by_link.header("location"), Some("/"));
}

#[test]
fn a_page_from_elsewhere_can_neither_use_a_code_nor_end_it() {
    let home = Home::new();
    let server = home.serve();
    let code = home.say(&["code"]);
    let code = code.trim_end();
    let wrong = other_than(code);
    for from in [
        &[][..],
        &["Origin: https://evil.example"],
        &["Origin: null"],
        &["Origin: http://127.0.0.1:1"],
        &["Sec-Fetch-Site: cross-site"],
    ] {
        try_code(&server, &wrong, from).refused(403, "forbidden");
        try_code(&server, code, from).refused(403, "forbidden");
    }
    // Before the body is looked at: this is what a page can send without asking first.
    let form = ["Origin: https://evil.example", "Content-Type: text/plain"];
    server
        .plain("POST", "/api/v1/sign-in", &form)
        .refused(403, "forbidden");
    let own = format!("Origin: http://{}", server.host);
    assert_eq!(try_code(&server, code, &[&own]).status, 204);
}

#[test]
fn over_plain_http_the_cookie_still_works() {
    let home = Home::new();
    let server = home.serve();
    let link = home.say(&["link"]);
    let path = link.trim().strip_prefix(&format!("http://{}", server.host));
    let used = server.plain("GET", path.expect("its own address"), &[]);
    assert!(
        !used
            .header("set-cookie")
            .expect("a cookie")
            .contains("Secure")
    );
}

#[test]
fn nothing_is_told_without_a_credential() {
    let home = Home::new();
    let server = home.serve();
    let wrong = format!("Authorization: Bearer {}", "0".repeat(64));
    for path in [
        "me",
        "agents",
        "worksites",
        "tickets",
        "conversations",
        "changes",
    ] {
        let path = format!("/api/v1/{path}");
        for headers in [
            &[][..],
            &["Cookie: hopper_session=guess"],
            &[&wrong],
            &["Authorization: Basic x"],
        ] {
            server
                .plain("GET", &path, headers)
                .refused(401, "unauthorized");
        }
    }
    for path in ["/api/v1/sign-in-links", "/api/v1/sign-in-codes"] {
        server.plain("POST", path, &[]).refused(401, "unauthorized");
    }
    assert_eq!(server.plain("GET", "/api/v1/health", &[]).status, 204);
}

#[test]
fn signing_out_ends_one_browser_and_its_feeds() {
    let home = Home::new();
    let server = home.serve();
    let (one, two) = (server.browser(&home), server.browser(&home));
    let one = format!("Cookie: {one}");
    let two = format!("Cookie: {two}");
    let mut feed = Feed::open(&server, "/api/v1/changes", &[&one]);
    let mut other = Feed::open(&server, "/api/v1/changes", &[&two]);
    feed.expect("ready");
    other.expect("ready");

    let own = format!("Origin: http://{}", server.host);
    let out = server.plain("POST", "/api/v1/sign-out", &[&one, &own]);
    assert_eq!(out.status, 204);
    assert!(
        out.header("set-cookie")
            .expect("a cookie")
            .contains("Max-Age=0")
    );
    assert_eq!(feed.next(), None);
    server
        .plain("GET", "/api/v1/me", &[&one])
        .refused(401, "unauthorized");

    assert_eq!(server.plain("GET", "/api/v1/me", &[&two]).status, 200);
    server.post("/api/v1/worksites", &json!({"key": "/work/repo"}));
    other.expect("change");

    // The key belongs to the command line and is not a browser.
    server
        .ask("POST", "/api/v1/sign-out", None)
        .refused(403, "forbidden");
    // A browser cannot let another one in.
    for path in ["/api/v1/sign-in-links", "/api/v1/sign-in-codes"] {
        server
            .plain("POST", path, &[&two, &own])
            .refused(403, "forbidden");
    }
}

#[test]
fn a_browser_writes_only_from_our_own_page() {
    let home = Home::new();
    let server = home.serve();
    let cookie = format!("Cookie: {}", server.browser(&home));
    let add = |key: &str, headers: &[&str]| {
        let mut all = vec![cookie.as_str()];
        all.extend(headers);
        let body = json!({"key": key});
        send(&server.host, "POST", "/api/v1/worksites", &all, Some(&body)).expect("an answer")
    };
    let port = server.host.rsplit_once(':').expect("a port").1;
    let neighbour = format!(
        "Origin: http://127.0.0.1:{}",
        port.parse::<u16>().expect("a port") ^ 1
    );
    for bad in [
        &[][..],
        &["Origin: https://evil.example"],
        &["Origin: null"],
        &[&neighbour],
        &["Sec-Fetch-Site: cross-site"],
        &["Sec-Fetch-Site: same-site"],
    ] {
        add("/work/no", bad).refused(403, "forbidden");
    }
    let own = format!("Origin: http://{}", server.host);
    assert_eq!(add("/work/a", &[&own]).status, 200);
    assert_eq!(add("/work/b", &["Sec-Fetch-Site: same-origin"]).status, 200);
    let worksites = server.get("/api/v1/worksites");
    assert_eq!(worksites["worksites"].as_array().expect("a list").len(), 2);
}

#[test]
fn only_known_names_are_answered() {
    let home = Home::with(r#"{"port": 0, "hosts": ["box.example.net"]}"#);
    let server = home.serve();
    let status = |host: &str| {
        let host = format!("Host: {host}");
        server.plain("GET", "/api/v1/health", &[&host]).status
    };
    for good in [
        "localhost",
        "127.0.0.1:1",
        "[::1]:7430",
        "Box.Example.Net",
        "box.example.net:443",
    ] {
        assert_eq!(status(good), 204, "{good}");
    }
    for bad in [
        "evil.example",
        "box.example.net.evil.example",
        "example.net",
        "",
    ] {
        assert_eq!(status(bad), 403, "{bad}");
    }
    // The page itself too, not only the API.
    server
        .plain("GET", "/", &["Host: evil.example"])
        .refused(403, "forbidden");
    let twice = ["Host: localhost", "Host: evil.example"];
    assert_eq!(server.plain("GET", "/api/v1/health", &twice).status, 400);
}

/// The status that a request under `host` gets.
fn under(server: &Server, host: &str) -> u16 {
    let host = format!("Host: {host}");
    server.plain("GET", "/api/v1/health", &[&host]).status
}

#[test]
fn a_name_that_is_added_or_taken_away_counts_without_a_restart() {
    let home = Home::new();
    let server = home.serve();
    let path = "/api/v1/settings";
    let set = |hosts: &[&str]| {
        let version = server.get(path)["version"].clone();
        let change = json!({"version": version, "hosts": hosts});
        let now = server.good("PATCH", path, Some(&change));
        assert_eq!(now["hosts"], json!(hosts));
        assert_eq!(now["waits_for_restart"], json!([]));
    };
    let own = || {
        for host in ["localhost:1", "127.0.0.1", "[::1]:7430"] {
            assert_eq!(under(&server, host), 204, "{host}");
        }
    };
    assert_eq!(under(&server, "box.example.net"), 403);
    set(&["box.example.net"]);
    assert_eq!(under(&server, "box.example.net"), 204);
    own();
    set(&[]);
    assert_eq!(under(&server, "box.example.net"), 403);
    own();
}

#[test]
fn a_link_for_a_new_address_allows_its_name() {
    let home = Home::new();
    let server = home.serve();
    let file = home.path("config/settings.json");
    let read = || std::fs::read_to_string(&file).expect("the settings");
    assert_eq!(under(&server, "box.example.net"), 403);

    let link = home.say(&["link", "https://Box.Example.net:8443/"]);
    let path = link.trim().strip_prefix("https://Box.Example.net:8443");
    let path = path.expect("the address that was asked for");
    let used = server.plain("GET", path, &["Host: box.example.net:8443"]);
    assert_eq!((used.status, used.header("location")), (303, Some("/")));
    assert!(used.header("set-cookie").is_some());

    // What counts already leaves the file as it is.
    let written = read();
    for address in [
        "https://box.example.net",
        "http://localhost:5173",
        "http://[::1]:7430",
    ] {
        home.say(&["link", address]);
        assert_eq!(read(), written, "{address}");
    }
    let complaint = home.fail(&["link", "https://me@other.example"]);
    assert!(complaint.contains("host name"), "{complaint}");
    assert_eq!(read(), written);
}

#[test]
fn a_browser_is_told_what_to_do_under_a_name_that_is_not_allowed() {
    let home = Home::new();
    let server = home.serve();
    let browser = [
        "Host: evil.example",
        "Accept: text/html,application/xhtml+xml,*/*;q=0.8",
    ];
    for path in ["/", "/sign-in?t=guess"] {
        let page = server.plain("GET", path, &browser);
        assert_eq!(page.status, 403);
        assert_eq!(
            page.header("content-type"),
            Some("text/html; charset=utf-8")
        );
        for word in ["hopper link ADDRESS", "Settings", "Upkeep"] {
            assert!(page.body.contains(word), "{}", page.body);
        }
        assert!(!page.body.contains("evil"), "{}", page.body);
    }
    let said = server
        .plain("GET", "/", &["Host: evil.example", "Accept: */*"])
        .refused(403, "forbidden");
    assert!(said.contains("hopper link ADDRESS"), "{said}");
}

#[test]
fn a_setting_that_is_wrong_is_said_and_nothing_starts() {
    for (settings, word) in [
        (r#"{"port": 0, "prot": 1}"#, "prot"),
        (r#"{"port": 0, "hosts": ["https://box"]}"#, "https://box"),
        ("{", "settings.json"),
    ] {
        let complaint = Home::with(settings).fail(&["serve"]);
        assert!(complaint.contains(word), "{complaint}");
    }
}

#[test]
fn the_page_is_inside_the_binary() {
    let home = Home::new();
    let server = home.serve();
    let page = server.plain("GET", "/", &[]);
    assert_eq!(page.status, 200);
    assert_eq!(
        page.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(page.header("cache-control"), Some("no-cache"));
    assert!(page.body.contains("Hopper"));
    let policy = page.header("content-security-policy").expect("a policy");
    assert!(policy.contains("default-src 'self'") && policy.contains("frame-ancestors 'none'"));

    // The web app's own addresses are the same page. A file that is missing is not.
    assert_eq!(server.plain("GET", "/tickets/3", &[]).body, page.body);
    assert_eq!(server.plain("GET", "/assets/gone.js", &[]).status, 404);
    server
        .plain("GET", "/api/v1/nothing", &[])
        .refused(404, "not_found");
    server.plain("POST", "/", &[]).refused(405, "invalid");
}
