use crate::{Rig, Server, programs_in, until, until_or};
use hopper_fake_engine::real::is_required;
use hopper_fake_engine::{Script, Step};
use serde_json::json;
use std::process::Command;

const READY: &[&str] = &["idle", "done"];
/// What an upgrade says before it names the agents that a restart would change.
const OLD_VERSION: &str = "Still on the old version";

/// Where launchd keeps this user's services.
pub(crate) fn domain() -> String {
    let user = Command::new("id").arg("-u").output().expect("run id");
    let user = String::from_utf8(user.stdout).expect("text");
    format!("gui/{}", user.trim())
}

/// Whether the system can keep a server running for this user. `HOPPER_REQUIRE_SERVICE=1` makes a no a failure.
pub(crate) fn has_service(rig: &Rig) -> bool {
    let asked = if cfg!(target_os = "macos") {
        rig.command("launchctl").args(["print", &domain()]).output()
    } else {
        rig.command("systemctl")
            .args(["--user", "show-environment"])
            .output()
    };
    let found = asked.is_ok_and(|out| out.status.success());
    assert!(
        found || !is_required("HOPPER_REQUIRE_SERVICE"),
        "a login service is required and there is none"
    );
    if !found {
        eprintln!("skipped: this user has no login service");
    }
    found
}

/// Takes the service away again, whatever became of the test.
struct Installed<'a>(&'a Rig);

impl Drop for Installed<'_> {
    fn drop(&mut self) {
        let mut command = self.0.command(&self.0.program);
        let _ = self
            .0
            .keeper
            .runs(command.args(["uninstall", "--stop-agents"]));
    }
}

/// What references/releasing.md asks of an upgrade: installs, works on a ticket, upgrades meanwhile, loses
/// nothing, and uninstalls.
pub fn upgrade(rig: &Rig) {
    if !has_service(rig) {
        return;
    }
    // `HOPPER_TEST_UPGRADE` is a newer release. Otherwise the same program is installed again.
    let newer = std::env::var_os("HOPPER_TEST_UPGRADE").map(std::path::PathBuf::from);
    let newer = newer.as_deref().unwrap_or(&rig.program);
    let run = |program: &std::path::Path, args: &[&str]| {
        let out = rig.keeper.runs(rig.command(program).args(args));
        let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        (out.status.success(), said.into_owned())
    };
    let _installed = Installed(rig);
    // The fake engine's program has to be beside the server's.
    let bin = rig.home.join("bin");
    let engine = rig.program.with_file_name("fake-engine");
    if engine.exists() {
        std::fs::create_dir_all(&bin).expect("a folder");
        std::os::unix::fs::symlink(engine, bin.join("fake-engine")).expect("a link");
    }
    let (is_done, said) = run(&rig.program, &["install"]);
    assert!(is_done && said.contains("is installed"), "{said}");
    assert!(!said.contains("Agents cannot start"), "{said}");

    let server = Server::installed(&rig.home);
    server.open_floor(&rig.repository).reaches(READY);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(READY);
    let worksite = rig.repository.display().to_string();
    let wanted = json!({"worksite": worksite, "title": "Work", "body": "Do it.", "key": "1"});
    let ticket = server.post("/api/v1/tickets", &wanted);
    let path = format!("/api/v1/tickets/{}", ticket["number"]);
    let worksite = worksite.replace('/', "%2F");
    server.post(
        &format!("{path}/act?worksite={worksite}"),
        &json!({"action": "promote"}),
    );
    let act = |action: &str, text: &str| Step::Call {
        tool: "act_on_ticket".to_owned(),
        arguments: json!({"number": ticket["number"], "action": action, "text": text}),
    };
    let folder = job.folder();
    // Before the turn, whose own commands come and go.
    let running = rig.lasting_programs(&folder).staying;
    assert!(!running.is_empty());
    let steps = [
        act("claim", ""),
        Step::Write(folder.join("unsaved.txt")),
        Step::Wait(3000),
        act("finish", "It is done."),
    ];
    job.tell(&Script::then_say(steps, "worked through"));
    let state = |server: &Server| {
        let found = server.get(&format!("{path}?worksite={worksite}"));
        found["state"].as_str().expect("a state").to_owned()
    };
    let claimed = || (state(&server) == "claimed").then_some(());
    until_or("the claim", claimed, || job.explain());
    let id = job.id.clone();

    let (is_done, said) = run(newer, &["install"]);
    assert!(is_done && said.contains("is up to date"), "{said}");
    // A newer release may well carry something else.
    if std::env::var_os("HOPPER_TEST_UPGRADE").is_none() {
        assert!(!said.contains(OLD_VERSION), "{said}");
    }
    let server = Server::installed(&rig.home);
    let job = server.agent(&id);
    job.said_once("worked through");
    assert_eq!(state(&server), "done");
    // A git of the server may still be there for a moment.
    until("the programs that ran before, and no others", || {
        (rig.programs(&folder).staying == running).then_some(())
    });
    job.answers("after the upgrade");

    let (is_done, said) = run(newer, &["uninstall"]);
    assert!(!is_done && said.contains("2 agents are running"), "{said}");
    job.answers("still here");
    // Any command that needs the server starts it.
    let (is_done, said) = run(newer, &["off"]);
    assert!(is_done, "{said}");
    let (is_done, said) = run(newer, &["jobs"]);
    assert!(
        is_done && said.contains("Starting Hopper's server") && said.contains("avocet"),
        "{said}"
    );
    let (is_done, said) = run(newer, &["uninstall", "--stop-agents"]);
    assert!(is_done, "{said}");
    for folder in [&folder, &rig.repository] {
        assert_eq!(programs_in(folder), Vec::<u32>::new());
    }
    let left = |folder: &str| {
        let entries = std::fs::read_dir(rig.home.join(folder)).expect("list");
        let name = |entry: std::io::Result<std::fs::DirEntry>| entry.expect("one").file_name();
        let mut names: Vec<_> = entries.map(name).collect();
        names.sort();
        names
    };
    assert_eq!(left("state"), ["backups", "copies", "hopper.db"]);
    assert_eq!(left("config"), ["key", "settings.json"]);
    assert!(!bin.join("hopper").exists());
    assert!(
        folder.join("unsaved.txt").exists(),
        "what nobody saved is still there"
    );
}

/// Upgrades to a build whose fake engine has other files, with a Foreman and a Job running: both are named, by the
/// command and by the API, until they are restarted. With the same build nobody is named. For the fake engine alone,
/// whose files a test can change.
pub fn upgrade_names(rig: &Rig) {
    if !has_service(rig) {
        return;
    }
    let run = |args: &[&str]| {
        let out = rig.keeper.runs(rig.command(&rig.program).args(args));
        let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{said}");
        said.into_owned()
    };
    let _installed = Installed(rig);
    let bin = rig.home.join("bin");
    std::fs::create_dir_all(&bin).expect("a folder");
    let engine = rig.program.with_file_name("fake-engine");
    std::os::unix::fs::symlink(engine, bin.join("fake-engine")).expect("a link");
    let said = run(&["install"]);
    assert!(!said.contains(OLD_VERSION), "{said}");

    let server = Server::installed(&rig.home);
    let foreman = server.open_floor(&rig.repository);
    foreman.reaches(READY);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(READY);
    let (foreman, job) = (foreman.id.clone(), job.id.clone());
    let outdated = |server: &Server, id: &str| {
        let page = server.get(&format!("/api/v1/agents/{id}/terminal"));
        page["agent"]["outdated"].as_bool().expect("a flag")
    };
    assert!(!outdated(&server, &foreman) && !outdated(&server, &job));
    let worksite = rig
        .repository
        .file_name()
        .expect("a name")
        .to_string_lossy();
    let (its_foreman, its_job) = (
        format!("the Foreman of {worksite}"),
        format!("avocet, a Job of {worksite}"),
    );

    let said = run(&["install"]);
    assert!(
        said.contains("is up to date") && !said.contains(OLD_VERSION),
        "{said}"
    );

    std::fs::write(bin.join("fake-engine.next"), "").expect("another build");
    let said = run(&["install"]);
    let (_, named) = said.split_once(OLD_VERSION).expect("it names them");
    assert!(
        named.contains(&its_foreman) && named.contains(&its_job),
        "{said}"
    );
    let server = Server::installed(&rig.home);
    assert!(outdated(&server, &foreman) && outdated(&server, &job));

    server.agent(&job).act("/restart");
    server.agent(&job).reaches(READY);
    until("the restarted one is up to date", || {
        (!outdated(&server, &job)).then_some(())
    });
    assert!(outdated(&server, &foreman));
    let said = run(&["install"]);
    assert!(
        said.contains(&its_foreman) && !said.contains(&its_job),
        "{said}"
    );
}
