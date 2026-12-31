//! A Hopper that cannot be installed, in the way that `HOPPER_BROKEN` says. For the tests of an upgrade.

use hopper_omp::Recipe;
use hopper_server::Engines;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

/// With `store`, fails after it has already damaged the store.
fn upgrade_store(path: &Path) -> Result<(), String> {
    // As a version that is older than the store does, which leaves it alone.
    if std::env::var("HOPPER_BROKEN").is_ok_and(|how| how == "refuse") {
        return Err("the store is from a newer version".to_owned());
    }
    if std::env::var("HOPPER_BROKEN").is_ok_and(|how| how == "store") {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open");
        file.write_all(b"this is no store").expect("write");
        return Err("the store could not be brought up to date".to_owned());
    }
    hopper::upgrade_store(path)
}

fn main() -> ExitCode {
    if std::env::args()
        .nth(1)
        .is_some_and(|first| first == "serve")
    {
        // As a refusal of the real server reads, unless it is to end without a word. The service passes on few variables,
        // so a file says which.
        let home = std::env::var_os("HOPPER_HOME").unwrap_or_default();
        if !Path::new(&home).join("mute").exists() {
            eprintln!("hopper: this one never serves");
        }
        return ExitCode::FAILURE;
    }
    hopper::run_with(
        Engines::new(
            Recipe::NAME,
            Box::new(|env| Arc::new(Recipe::from_env(env))),
        ),
        upgrade_store,
    )
}
