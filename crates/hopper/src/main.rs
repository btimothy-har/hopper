//! The one binary, with the engines that it ships.

use hopper_server::Engines;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    // What `new` takes is the default. It was another up to 0.5, and a
    // Hopper from then goes on with that one (decision 134).
    let engines = Engines::new(
        hopper_claude_code::Recipe::NAME,
        Box::new(|env| Arc::new(hopper_claude_code::Recipe::from_env(env))),
    )
    .and(
        hopper_omp::Recipe::NAME,
        Box::new(|env| Arc::new(hopper_omp::Recipe::from_env(env))),
    )
    .earlier_default(hopper_omp::Recipe::NAME);
    hopper::run(engines)
}
