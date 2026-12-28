//! Hopper behind a real nginx as it comes, told only which server to forward to.
//!
//! Skipped where nginx is not installed. `HOPPER_REQUIRE_NGINX=1` makes that a failure instead.

use crate::machine::{Answer, Feed, Home, Server, on_the_path, send, until};
use hopper_rig::Port;
use serde_json::{Value, json};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Stdio};

/// Where it is, or `None` on a machine without it. Debian has it where only root's `PATH` looks.
fn program() -> Option<PathBuf> {
    let system = PathBuf::from("/usr/sbin/nginx");
    let found = on_the_path("nginx").or_else(|| system.is_file().then_some(system));
    assert!(
        found.is_some() || std::env::var_os("HOPPER_REQUIRE_NGINX").is_none(),
        "HOPPER_REQUIRE_NGINX is set and there is no nginx"
    );
    if found.is_none() {
        eprintln!("skipped: nginx is not installed");
    }
    found
}

struct Nginx {
    script: Child,
    host: String,
    /// Held for as long as nginx may listen there.
    _port: Port,
}

impl Nginx {
    /// In front of `server`, with its files in the folder of `home`.
    fn start(program: PathBuf, home: &Home, server: &Server) -> Self {
        let port = Port::claim();
        let host = format!("127.0.0.1:{}", port.number());
        let folder = home.path("nginx");
        std::fs::create_dir(&folder).expect("a folder");
        let at = |name: &str| folder.join(name).display().to_string();
        // Where it keeps its files and what it listens on, so that it touches nothing of the machine's. What it does
        // with a request is `proxy_pass` and otherwise as it comes.
        let temporary: String = ["client_body", "proxy", "fastcgi", "uwsgi", "scgi"]
            .iter()
            .map(|what| format!("{what}_temp_path \"{}\"; ", at(what)))
            .collect();
        let settings = format!(
            "daemon off; master_process off; pid \"{}\"; error_log \"{}\"; events {{}}
            http {{
                access_log \"{}\"; {temporary}
                server {{ listen {host}; location / {{ proxy_pass http://{}; }} }}
            }}",
            at("pid"),
            at("error.log"),
            at("access.log"),
            server.host,
        );
        std::fs::write(folder.join("nginx.conf"), settings).expect("write its settings");
        let nginx = home.command_of(
            &program,
            &[
                "-e",
                &at("error.log"),
                "-c",
                &at("nginx.conf"),
                "-p",
                &at(""),
            ],
        );
        // One process, which ends when this pipe does: also when the test is killed.
        let mut script = nginx.behind("\"$0\" \"$@\" & read -r _; kill -KILL $!; wait");
        let script = script.stdin(Stdio::piped()).spawn().expect("start nginx");
        let nginx = Self {
            script,
            host,
            _port: port,
        };
        until("nginx", || TcpStream::connect(&nginx.host).ok());
        nginx
    }

    /// A write from Hopper's own page, as a browser on this machine sends it.
    fn write(&self, path: &str, headers: &[&str], body: &Value) -> Answer {
        let own = format!("Origin: http://{}", self.host);
        let own = [own.as_str(), "Sec-Fetch-Site: same-origin"];
        let headers = [&own, headers].concat();
        send(&self.host, "POST", path, &headers, Some(body)).expect("an answer")
    }
}

impl Drop for Nginx {
    fn drop(&mut self) {
        drop(self.script.stdin.take());
        let _ = self.script.wait();
    }
}

#[test]
fn signs_in_posts_and_hears_of_it_at_once_behind_nginx_as_it_comes() {
    let Some(program) = program() else { return };
    let home = Home::new();
    let server = home.serve();
    let nginx = Nginx::start(program, &home, &server);

    let code = home.say(&["code"]);
    let used = nginx.write("/api/v1/sign-in", &[], &json!({"code": code.trim_end()}));
    assert_eq!(used.status, 204, "{}", used.body);
    let cookie = used.header("set-cookie").expect("a cookie");
    let cookie = format!("Cookie: {}", cookie.split(';').next().expect("a pair"));
    let write = |path: &str, body: Value| {
        let answer = nginx.write(path, &[&cookie], &body);
        assert_eq!(answer.status, 200, "{path}: {}", answer.body);
        answer.json()
    };
    write("/api/v1/worksites", json!({"key": "/work/repo"}));
    let plans = json!({"worksite": "/work/repo", "name": "plans"});
    let channel = write("/api/v1/channels", plans)["id"].clone();

    // Each read of the feed gives up after ten seconds, and a proxy that holds it back never fills its buffer by then.
    let mut feed = Feed::at(&nginx.host, "/api/v1/changes", &[&cookie]);
    feed.expect("ready");
    let posts = format!("/api/v1/conversations/{channel}/posts");
    let post = write(&posts, json!({"text": "hello"}));
    let told = feed.expect("change").data;
    assert_eq!(told["type"], "posted", "{told}");
    assert_eq!(told["post_id"], post["id"]);
    let read = send(&nginx.host, "GET", &posts, &[&cookie], None).expect("an answer");
    assert_eq!(read.json()["posts"][0]["id"], post["id"]);
}
