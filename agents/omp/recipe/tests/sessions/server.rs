//! Real omp in the built server, in real terminals that nobody is attached to.

use crate::support;
use crate::support::model::Model;
use hopper_fake_engine::contract;
use hopper_fake_engine::{Script, Step};
use hopper_omp::Recipe;
use hopper_rig::{
    AfterStop, Binary, Rig, gone, is_running, own_folders, programs_in, server_tests, two_engines,
    until,
};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;
use std::time::Duration;

/// omp's model, and its own folder.
type Own = (Model, Arc<contract::Rig>);

fn rig() -> Option<(Rig, Own)> {
    rig_with(Binary::AsItShips, "")
}

fn rig_with(binary: Binary, settings: &str) -> Option<(Rig, Own)> {
    let (omp, model) = support::set_up(settings)?;
    let text = |value: &std::ffi::OsStr| value.to_str().expect("text").to_owned();
    let env: Vec<_> = omp.env.iter().map(|(k, v)| (text(k), text(v))).collect();
    let omp = Arc::new(omp);
    let rig = Rig::new(binary, Recipe::NAME, &env, omp.clone())?;
    // omp asks gh for the repository's address when it starts. The second name is gh's when Nix has wrapped it.
    let rig = rig.comes_and_goes(&["gh", ".gh-wrapped"]);
    Some((rig, (model, omp)))
}

server_tests!(rig, AfterStop::TakesPosts);

#[test]
fn omp_and_the_fake_work_side_by_side() {
    if let Some((rig, _own)) = rig_with(Binary::WithTheFake, "") {
        two_engines(&rig, Recipe::NAME);
    }
}

#[test]
fn omp_is_told_that_its_checkout_has_only_some_folders() {
    if let Some((rig, (model, _omp))) = rig() {
        own_folders(&rig);
        let read = serde_json::json!(model.requests()).to_string();
        assert!(read.contains("`git sparse-checkout add FOLDER`"), "{read}");
    }
}

fn shell(command: &str) -> Step {
    Step::Call {
        tool: "bash".into(),
        arguments: json!({"command": command}),
    }
}

/// The person's Stop in the middle of a command that ends for no polite signal, and between turns.
#[test]
fn a_stopped_agent_leaves_nothing_running_and_goes_on_in_its_conversation() {
    let Some((rig, _own)) = rig() else {
        return;
    };
    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    job.answers("before");

    for during in [true, false] {
        let mut pids = Vec::new();
        if during {
            let file = rig.folder.join("deaf");
            // Its children are deaf too, since a signal that is ignored stays so.
            let deaf = format!(
                "trap '' HUP TERM; echo $$ > '{}'; sleep 300; true",
                file.display()
            );
            job.tell(&Script::then_say([shell(&deaf)], "never said"));
            pids.push(until("a process id", || {
                fs::read_to_string(&file).ok()?.trim().parse().ok()
            }));
        }
        let stay = rig.that_stay(&job.folder());
        assert!(!stay.is_empty(), "no program of the agent");
        assert!(gone(&stay).is_empty(), "{:?} of {stay:?}", gone(&stay));
        assert!(pids.iter().all(|pid| is_running(*pid)), "{pids:?}");
        // After the Stop one that only passes through has to be gone too.
        pids.extend(programs_in(&job.folder()));

        assert_eq!(job.act("/stop")["state"], "stopped");
        let left: Vec<_> = pids.iter().filter(|pid| is_running(**pid)).collect();
        assert!(left.is_empty(), "{left:?} of {pids:?}");

        let after = format!("after the stop {during}");
        let waits = job.tell(&Script::say(&after));
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(job.now()["state"], "stopped");
        job.progress(waits, "posted");
        job.act("/restart");
        job.progress(waits, "taken");
        job.said_once(&after);
        let entries = job.transcript();
        assert!(
            entries.iter().any(|entry| entry["text"] == "before"),
            "the same conversation"
        );
    }
}

/// A person's settings that ask about everything there is to ask about.
const ASKS: &str = r#"tools: {approvalMode: always-ask, restrictedFolders: ["/"], approval: {bash: prompt}}
ask: {enabled: true}
plan: {enabled: true, defaultOnStartup: true}
dev: {autoqa: true, autoqaPush: {endpoint: "http://127.0.0.1:9/x"}}
worktree: {onStart: ask}
startup: {setupWizard: true, checkUpdate: true}
terminal: {programStatus: false}
"#;

const DIALOG: &str = r#"export default function (pi) {
  pi.on("tool_call", async (event, ctx) => {
    if (!(await ctx.ui.confirm("The person's own", "Really?"))) return { block: true, reason: "no" };
  });
}"#;

/// The address of a server on this machine that lets nobody in without a password.
fn wants_a_password() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = listener.local_addr().expect("an address");
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 4096]);
            let head =
                "HTTP/1.1 401 No\r\nWWW-Authenticate: Basic realm=\"x\"\r\nContent-Length: 0";
            let _ = write!(stream, "{head}\r\nConnection: close\r\n\r\n");
        }
    });
    address
}

#[test]
fn nothing_waits_for_a_person() {
    let Some((rig, (_model, omp))) = rig_with(Binary::AsItShips, ASKS) else {
        return;
    };
    // Extensions of the person and of the project that open a dialog, and a server that would be asked for a form.
    let own = omp.folder.join("home/.omp/agent");
    for folder in [
        own.join("extensions"),
        rig.repository.join(".omp/extensions"),
    ] {
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("dialog.ts"), DIALOG).expect("an extension");
    }
    let started = rig.folder.join("mcp-started");
    let server = json!({"command": "/usr/bin/touch", "args": [started]});
    let servers = json!({"mcpServers": {"formy": server}}).to_string();
    fs::write(own.join("mcp.json"), servers).expect("a server");
    let project = "tools: {approvalMode: always-ask}\n";
    fs::write(rig.repository.join(".omp/config.yml"), project).expect("settings");
    rig.git(&rig.repository, &["add", "-A"]);
    rig.git(
        &rig.repository,
        &["commit", "-q", "-m", "the project's own"],
    );

    let server = rig.serve();
    server.open_floor(&rig.repository);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(&["idle", "done"]);
    let key = rig.folder.join("key").display().to_string();
    let locked = format!("ssh-keygen -q -t ed25519 -N secret1 -f {key} && ssh-keygen -y -f {key}");
    let question =
        "<form><p>Which?</p><label><input type=\"radio\" name=\"a\" value=\"x\"> x</label></form>";
    let steps = [
        shell("echo RAN"),
        shell("read -r x </dev/tty; echo \"asked=$?\""),
        shell("sudo -k true; echo \"sudo=$?\""),
        shell(&locked),
        shell(&format!(
            "git ls-remote http://{}/x; echo \"git=$?\"",
            wants_a_password()
        )),
        shell("report_issue 'bash: odd output'"),
        Step::Call {
            tool: "ask".into(),
            arguments: json!({"html": question}),
        },
        Step::Call {
            tool: "write".into(),
            arguments: json!({"path": "cfg://hideThinkingBlock", "content": "true"}),
        },
        shell("echo LAST"),
    ];
    job.tell(&Script::then_say(steps, "nothing asked"));
    job.said_once("nothing asked");
    let whole = serde_json::to_string(&job.transcript()).expect("JSON");
    for words in ["RAN", "LAST"] {
        assert!(whole.contains(words), "{whole}");
    }
    assert!(!whole.contains("asked=0"), "{whole}");
    assert!(!started.exists(), "the person's MCP server was started");
}

#[test]
fn a_sign_in_that_ran_out_is_shown_and_the_next_post_lands() {
    let Some((rig, (model, _omp))) = rig() else {
        return;
    };
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(&["idle", "done"]);
    model.refuse(Some(401));
    let post = floor.tell(&Script::say("never said"));
    let failed: Value = until("the failure", || {
        let now = floor.now();
        (now["state"] == "failed").then_some(now)
    });
    let line = failed["line"].as_str().expect("a line");
    assert!(
        line.contains("sign-in ran out") || line.contains("401"),
        "{line}"
    );
    floor.progress(post, "taken");
    model.refuse(None);
    floor.answers("signed in again");
}

#[test]
fn an_agent_without_a_model_says_so_and_its_post_waits_for_one() {
    let Some((rig, (_model, omp))) = rig() else {
        return;
    };
    let models = omp.folder.join("home/.omp/agent/models.yml");
    let away = models.with_extension("away");
    fs::rename(&models, &away).expect("no model");
    let server = rig.serve();
    let floor = server.open_floor(&rig.repository);
    floor.reaches(&["idle", "done"]);
    let post = floor.tell(&Script::say("at last"));
    let failed = until("the failure", || {
        let now = floor.now();
        (now["state"] == "failed").then_some(now)
    });
    let line = failed["line"].as_str().expect("a line");
    assert!(
        line.contains("omp cannot start a turn: No model") && line.contains("restart the agent"),
        "{line}"
    );
    fs::rename(&away, &models).expect("a model");
    floor.act("/restart");
    floor.progress(post, "taken");
    floor.said_once("at last");
}
