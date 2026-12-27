//! A program that is to end with the server answers like any other when it ends first.

use hopper_host::run::{CommandRunner, RunOptions, SystemRunner};
use std::time::{Duration, Instant};

#[test]
fn a_program_that_ends_by_itself_answers_as_always() {
    let options = RunOptions {
        ends_with_us: true,
        ..Default::default()
    };
    let started = Instant::now();
    let out = SystemRunner.run("/bin/sh", &["-c", "echo said; exit 3"], options);
    assert_eq!((out.code, out.stdout.as_str()), (3, "said\n"));
    assert!(started.elapsed() < Duration::from_secs(1), "nobody waits");
}
