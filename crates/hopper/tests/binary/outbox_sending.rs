//! Texts of the outbox on the built server. Their commands only write into the folder of the test.

use crate::machine::{Home, Server, until};
use hopper_domain::outbox::{Content, OutboxNumber, Stage, Unsure};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::{AgentId, Caller, FloorId, WorksiteKey};
use hopper_protocol::ActOnText;
use hopper_server::now;
use hopper_store::{NewText, Store};
use serde_json::json;
use std::process::Command;

/// The store beside the server, as nothing can be filed through it yet.
struct Outbox {
    home: Home,
    store: Store,
    worksite: WorksiteKey,
}

impl Outbox {
    /// With one text, which waits.
    fn new(text: &str, command: &str) -> (Self, Server) {
        let home = Home::new();
        let server = home.serve();
        let worksite = home.path("repo").display().to_string();
        server.post("/api/v1/worksites", &json!({"key": worksite}));
        let ticket = json!({"worksite": worksite, "title": "Work", "body": "Do it."});
        server.post("/api/v1/tickets", &ticket);
        let worksite = WorksiteKey::parse(&worksite).expect("a worksite");
        let store = Store::open(&home.path("state/hopper.db")).expect("open");
        let agent = AgentId::mint(1);
        let floor = store.record_floor(&FloorId::mint(1), &worksite, &agent, 1);
        floor.expect("a floor");
        let content = Content {
            title: "Answer".into(),
            to: "Tomas Reed".into(),
            context: "He asked.".into(),
            text: text.into(),
            remarks: vec![],
            evidence: None,
            command: command.into(),
            last_line: true,
        };
        let new = NewText {
            ticket: TicketNumber(1),
            content: &content,
            key: None,
        };
        let by = store.caller_for_agent(&agent).expect("a caller");
        store.file_text(&by, &new, 2).expect("filed");
        let outbox = Self {
            home,
            store,
            worksite,
        };
        (outbox, server)
    }

    /// The server hears of a change only when it is its own, so it is given one.
    fn approve(&self, server: &Server, approvals: u32) {
        let version = 1;
        let yes = ActOnText::Approve { version, approvals };
        let (who, number) = (&Caller::Human, OutboxNumber(1));
        let done = self
            .store
            .act_on_text(who, &self.worksite, number, &yes, now());
        done.expect("approved");
        let post = json!({"text": "Approved."});
        server.post("/api/v1/conversations/1/posts", &post);
    }

    /// Once it answers, it has taken up what the last one left.
    fn serves_again(&self) -> Server {
        let server = self.home.serve();
        server.get("/api/v1/worksites");
        server
    }

    fn stage(&self) -> Stage {
        let (who, number) = (&Caller::Human, OutboxNumber(1));
        let text = self.store.outbox_text(who, &self.worksite, number, now());
        text.expect("a text").text.standing.stage
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.home.path(name)).unwrap_or_default()
    }
}

#[test]
fn an_approved_text_arrives_as_it_was_approved_and_without_the_keys_of_an_agent() {
    // `HOME` is the folder of the test.
    let command = "set -eu\ncat > \"$HOME/got\"\nenv > \"$HOME/env\"\necho published";
    let text = "Two  spaces, \"$HOME\" and `id`.\n\n\té 🦆";
    let (outbox, server) = Outbox::new(text, command);
    let profile = outbox.read(".profile")
        + "export THEIRS=1 HOPPER_KEY=k HOPPER_SERVER=s HOPPER_SUBAGENT_MODEL=m\n";
    std::fs::write(outbox.home.path(".profile"), profile).expect("write");
    outbox.approve(&server, 0);
    let said = until("the end", || match outbox.stage() {
        Stage::Approved { .. } | Stage::Sending { .. } => None,
        other => Some(format!("{other:?}")),
    });
    assert!(
        said.starts_with("Sent") && said.contains("\"published\""),
        "{said}"
    );
    assert_eq!(
        outbox.read("got"),
        format!("{text}\n\n[posted by an AI agent, after human review]")
    );
    let env = outbox.read("env");
    assert!(env.lines().any(|line| line == "THEIRS=1"), "{env}");
    // The server itself has `HOPPER_HOME`.
    let added = ["HOPPER_", "GIT_CONFIG_", "HC_"];
    let is_added = |line: &&str| added.iter().any(|name| line.starts_with(name));
    assert_eq!(env.lines().filter(is_added).collect::<Vec<_>>(), [""; 0]);
}

fn runs(pid: &str) -> bool {
    let out = Command::new("ps").args(["-o", "stat=", "-p", pid]).output();
    let out = String::from_utf8(out.expect("run ps").stdout).expect("text");
    !out.trim().is_empty() && !out.trim().starts_with('Z')
}

#[test]
fn a_killed_server_sends_nothing_twice_and_leaves_no_command() {
    // It ends by itself after a while, so that a failure here leaves nothing behind.
    let command = "echo $$ >> \"$HOME/runs\"\nsleep 40";
    let (outbox, server) = Outbox::new("Thank you.", command);
    outbox.approve(&server, 0);
    server.kill();
    let server = outbox.serves_again();
    assert_eq!(outbox.stage(), Stage::Waiting);
    assert_eq!(outbox.read("runs"), "");

    outbox.approve(&server, 1);
    let pid = until("the command", || {
        outbox.read("runs").strip_suffix('\n').map(str::to_owned)
    });
    assert!(runs(&pid));
    assert!(matches!(outbox.stage(), Stage::Sending { .. }));
    server.kill();
    let server = outbox.serves_again();
    let because = Unsure::CutOff;
    let stage = outbox.stage();
    assert!(
        matches!(&stage, Stage::Unknown { because: why, .. } if *why == because),
        "{stage:?}"
    );
    until("the end of the command", || (!runs(&pid)).then_some(()));
    // Whatever changes, it is not started again.
    server.post(
        "/api/v1/conversations/1/posts",
        &json!({"text": "On we go."}),
    );
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(outbox.read("runs"), format!("{pid}\n"));
}
