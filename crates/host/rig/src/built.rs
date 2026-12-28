//! The programs of the `hopper` crate that tests start. Cargo builds none of them for a test by itself, unless all of the
//! workspace's tests are asked for.
//!
//! Nothing else in a test runs cargo, which `make layout` checks: cargo puts a program there anew also when there is
//! nothing to build, and on macOS a test that starts it just then, also one of another process, finds none.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// Set to 1 by whoever has built everything before the first test. Then no test builds.
pub(crate) const ALL_BUILT: &str = "HOPPER_TEST_ALL_BUILT";

/// `target/debug` or `target/release`. How deep a test's own program lies below it differs between versions of cargo.
pub(crate) fn profile_folder() -> PathBuf {
    let own = std::env::current_exe().expect("this test's path");
    let name = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let mut above = own.ancestors();
    let found = above.find(|folder| folder.file_name().is_some_and(|its| its == name));
    found.expect("the profile's folder").to_owned()
}

/// Hopper as it ships.
pub(crate) fn hopper() -> PathBuf {
    built(&["--bin", "hopper"], "hopper")
}

/// One of the examples of the `hopper` crate, such as the engine that follows a script.
#[must_use]
pub fn example(name: &str) -> PathBuf {
    built(&["--examples"], &format!("examples/{name}"))
}

/// `what` is built once for all tests of a process, unless everything is there already.
fn built(what: &'static [&'static str], path: &str) -> PathBuf {
    static BUILT: Mutex<BTreeSet<&[&str]>> = Mutex::new(BTreeSet::new());
    let all_built = std::env::var_os(ALL_BUILT).is_some_and(|value| value == "1");
    let profile = profile_folder();
    program(&profile, path, all_built, || {
        let mut built = BUILT.lock().expect("no build failed");
        if !built.contains(what) {
            build(&profile, what);
            built.insert(what);
        }
    })
}

fn program(profile: &Path, path: &str, all_built: bool, build: impl FnOnce()) -> PathBuf {
    let program = profile.join(path);
    if all_built {
        assert!(
            program.is_file(),
            "{ALL_BUILT} is 1, and {path} is not built: run the tests with `make test`, or without {ALL_BUILT}"
        );
    } else {
        build();
    }
    program
}

fn build(profile: &Path, what: &[&str]) {
    let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into()));
    cargo
        .args(["build", "--quiet", "--locked", "-p", "hopper"])
        .args(what)
        .arg("--target-dir")
        .arg(profile.parent().expect("the target folder"));
    if !cfg!(debug_assertions) {
        cargo.arg("--release");
    }
    assert!(cargo.status().expect("run cargo").success());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_built_already_is_not_built_again() {
        let own = std::env::current_exe().expect("this test");
        let (folder, name) = (own.parent().unwrap(), own.file_name().unwrap());
        let found = program(folder, name.to_str().unwrap(), true, || panic!("built"));
        assert_eq!(found, own);
    }

    #[test]
    #[should_panic(expected = "no-such-program is not built: run the tests with `make test`")]
    fn a_program_that_should_be_there_and_is_not_is_said_and_not_built() {
        program(&profile_folder(), "no-such-program", true, || {});
    }
}
