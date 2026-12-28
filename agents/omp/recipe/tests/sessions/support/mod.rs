//! Sets real omp up for one test: a home of its own, and a stand-in for its model.

pub mod model;

use hopper_fake_engine::contract::Rig;
use hopper_fake_engine::real;
use hopper_omp::Recipe;
use model::Model;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

/// Where omp is, or `None` on a machine without it. `HOPPER_REQUIRE_OMP=1` turns that into a failure.
pub fn program() -> Option<PathBuf> {
    real::program("omp", "HOPPER_REQUIRE_OMP")
}

pub fn omp(_test: &str) -> Option<Rig> {
    set_up("").map(|(rig, _)| rig)
}

/// `settings` are the person's own.
pub fn set_up(settings: &str) -> Option<(Rig, Model)> {
    set_up_changed(settings, None)
}

/// The same with an omp that this extension changes. Hopper loads none of the person's, so it comes with the program.
pub fn set_up_changed(settings: &str, extension: Option<&str>) -> Option<(Rig, Model)> {
    let mut program = program()?;
    let folder = real::folder("ho");
    if let Some(code) = extension {
        let (file, changed) = (folder.join("changes.ts"), folder.join("omp"));
        fs::write(&file, code).expect("an extension");
        let (its, file) = (program.display(), file.display());
        let script = format!("#!/bin/sh\nexec '{its}' --extension '{file}' \"$@\"\n");
        fs::write(&changed, script).expect("a program");
        fs::set_permissions(&changed, Permissions::from_mode(0o755)).expect("a program");
        program = changed;
    }
    fs::create_dir_all(folder.join("home/.omp/agent")).expect("a folder");
    let (model, port) = Model::start();
    let agent = folder.join("home/.omp/agent");
    // Anything is worth shortening, however short.
    let shortens = match settings.contains("compaction:") {
        true => "",
        false => "compaction: {keepRecentTokens: 1}",
    };
    let settings =
        format!("setupVersion: 9999\nmodelRoles: {{default: standin/m}}\n{shortens}\n{settings}");
    fs::write(agent.join("config.yml"), settings).expect("settings");
    let models = format!(
        "providers:\n  standin:\n    baseUrl: http://127.0.0.1:{port}/v1\n    api: openai-completions\n    \
         apiKey: none\n    models:\n      - {{id: m, name: m, contextWindow: 200000, maxTokens: 8000}}\n      \
         - {{id: \"deep:free\", name: deep, reasoning: true, contextWindow: 200000, maxTokens: 8000}}\n      \
         - {{id: small, name: small, reasoning: true, contextWindow: 200000, maxTokens: 8000}}\n      \
         - {{id: flat, name: flat, reasoning: false, contextWindow: 200000, maxTokens: 8000}}\n      \
         - {{id: eyes, name: eyes, input: [text, image], contextWindow: 200000, maxTokens: 8000}}\n"
    );
    fs::write(agent.join("models.yml"), models).expect("a model");

    let home = |part: &str| folder.join(part).display().to_string();
    let mut env = real::env(&folder);
    env.extend([
        // The machine's own values would lead out of the test's home.
        ("XDG_CONFIG_HOME".to_owned(), home("home/.config")),
        ("XDG_DATA_HOME".to_owned(), home("home/.data")),
        ("XDG_STATE_HOME".to_owned(), home("home/.state")),
        ("XDG_CACHE_HOME".to_owned(), home("home/.cache")),
        (
            "PI_CODING_AGENT_DIR".to_owned(),
            agent.display().to_string(),
        ),
        // On a machine in Amazon's cloud, omp would take that machine's account for a model.
        ("AWS_EC2_METADATA_DISABLED".to_owned(), "true".to_owned()),
    ]);
    let engine = Recipe::new(program.display().to_string(), env.clone());
    Some((real::rig(engine, folder, env), model))
}
