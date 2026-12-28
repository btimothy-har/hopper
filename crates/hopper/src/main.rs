//! The one binary, with the engines that it ships.

use hopper_server::Engines;
use std::process::ExitCode;
use std::sync::Arc;

fn main() -> ExitCode {
    // What `new` takes is the default, for whatever nobody set. It stays the same one, since
    // sessions from before engines had names get its name (decision 74).
    let engines = Engines::new(
        hopper_omp::Recipe::NAME,
        Box::new(|env| Arc::new(hopper_omp::Recipe::from_env(env))),
    )
    .and(
        hopper_claude_code::Recipe::NAME,
        Box::new(|env| Arc::new(hopper_claude_code::Recipe::from_env(env))),
    );
    hopper::run(engines)
}
