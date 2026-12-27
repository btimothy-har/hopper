use crate::search::files_with;
use crate::server::Agent;
use crate::{Rig, programs_in, until, until_or};
use std::path::{Path, PathBuf};
use std::process::Command;

const READY: &[&str] = &["idle", "done"];
const FIRST: &str = "made-up-value-1f0a";
const SECOND: &str = "made-up-value-2e9b";

/// What the login shell exports and the session's own key reach the engine, and no file of the core. An agent that is
/// started again has what the shell says by then.
pub fn off_the_disk(rig: &Rig) {
    // The server starts the core itself, as on a person's machine: with the environment of the login shell.
    rig.core("stop");
    shell_says(rig, &format!("export MADE_UP={FIRST}"));
    let server = rig.serve();
    server.open_floor(&rig.repository).reaches(READY);
    let job = server.open_job(&rig.repository, "avocet");
    job.reaches(READY);
    let [value, first_key] = engine_has(&job, ["MADE_UP", "HOPPER_KEY"]);
    assert!(value == FIRST && first_key.len() == 64);
    let state = Path::new(&rig.env.vars()["XDG_STATE_HOME"]);
    // The search looks where the core writes such things.
    assert!(!files_with(state, &["HOPPER_ENV_FROM"]).is_empty());
    let stays_out = |when: &str, key: &str| {
        let found = files_with(state, &[FIRST, SECOND, &first_key, key]);
        assert_eq!(found, Vec::<PathBuf>::new(), "{when}");
    };
    stays_out("while it runs", &first_key);

    // No start falls back to what the shell said before.
    shell_says(rig, "exit 4");
    job.act("/restart");
    let why = until_or(
        "a start that fails",
        || job.now()["why"].as_str().map(str::to_owned),
        || job.explain(),
    );
    assert!(why.contains("did not tell its environment"), "{why}");
    shell_says(rig, &format!("export MADE_UP={SECOND}"));
    job.act("/restart");
    job.reaches(READY);
    let [value, key] = engine_has(&job, ["MADE_UP", "HOPPER_KEY"]);
    assert!(value == SECOND && key != first_key);
    stays_out("after it was started again", &key);

    let id = job.id.clone();
    server.kill();
    stays_out("after the server was killed", &key);
    rig.core("stop");
    stays_out("after the core stopped", &key);
    let server = rig.serve();
    server.agent(&id).act("/close");
    stays_out("after it was closed", &key);
}

fn shell_says(rig: &Rig, line: &str) {
    let vars = rig.env.vars();
    let profile = format!("PATH='{}'\n{line}\n", vars["PATH"]);
    std::fs::write(Path::new(&vars["HOME"]).join(".profile"), profile).expect("a file");
}

/// What an agent's engine has in its environment under these names. One of the agent's programs has all of them.
fn engine_has<const N: usize>(agent: &Agent<'_>, names: [&str; N]) -> [String; N] {
    let folder = agent.folder();
    until("the engine's environment", || {
        programs_in(&folder).into_iter().find_map(|pid| {
            let env = environment_of(pid);
            let value = |name: &str| {
                let start = format!("{name}=");
                env.iter().find_map(|one| one.strip_prefix(&start))
            };
            let found: Option<Vec<String>> = names
                .iter()
                .map(|name| value(name).map(str::to_owned))
                .collect();
            found?.try_into().ok()
        })
    })
}

/// The words of a process's environment. On macOS its arguments are among them, and a value with a space is cut.
fn environment_of(pid: u32) -> Vec<String> {
    let (bytes, between) = if cfg!(target_os = "linux") {
        (
            std::fs::read(format!("/proc/{pid}/environ")).unwrap_or_default(),
            '\0',
        )
    } else {
        let pid = pid.to_string();
        let ps = Command::new("ps")
            .args(["-E", "-ww", "-o", "command=", "-p", &pid])
            .output();
        (ps.expect("run ps").stdout, ' ')
    };
    let text = String::from_utf8_lossy(&bytes);
    text.split(between)
        .map(|word| word.trim_end().to_owned())
        .collect()
}
