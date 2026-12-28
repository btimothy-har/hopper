//! The whole binary with the fake engine in it, for tests that let the server start agents. An example never ships.
//!
//! It has one of the engines that Hopper ships too, each under its own name. The fake
//! does whatever the settings give to neither.

use hopper_fake_engine::Fake;
use hopper_omp::Recipe;
use hopper_server::{Engines, MakeEngine};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    let fake: MakeEngine = Box::new(|_| {
        // Cargo puts the examples side by side.
        let engine = std::env::current_exe().map(|own| own.with_file_name("fake-engine"));
        let home = std::env::var_os("HOPPER_HOME").unwrap_or_default();
        let talks = PathBuf::from(home).join("talks");
        Arc::new(Fake::new(engine.unwrap_or_default(), talks))
    });
    let real: MakeEngine = Box::new(|env| Arc::new(Recipe::from_env(env)));
    hopper::run(Engines::new("fake", fake).and(Recipe::NAME, real))
}
