//! Starting on what an older version left. `older/store-0.1.0.db` is an empty store as the migrations of 0.1.0 make it.

use crate::machine::Home;

pub const OLD: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/binary/older/store-0.1.0.db"
);

/// The names of what is beside the store.
fn beside_the_store(home: &Home) -> Vec<std::ffi::OsString> {
    let entries = std::fs::read_dir(home.path("state")).expect("list");
    let mut names: Vec<_> = entries
        .map(|entry| entry.expect("one").file_name())
        .collect();
    names.sort();
    names
}

#[test]
fn a_start_on_what_0_1_0_left_changes_no_settings_and_adds_no_file() {
    // Only the default level is set, which the other levels of a Job take by themselves.
    let settings = r#"{"port": 0,  "models": {"one": {"job_default": {"model": "m"}}}}"#;
    let old = Home::with(settings);
    std::fs::create_dir_all(old.path("state")).expect("a folder");
    std::fs::copy(OLD, old.path("state/hopper.db")).expect("a store");
    let new = Home::with(settings);
    for home in [&old, &new] {
        assert!(home.serve().stop());
    }
    let now = std::fs::read_to_string(old.path("config/settings.json")).expect("the settings");
    assert_eq!(now, settings);
    assert_eq!(beside_the_store(&old), beside_the_store(&new));
}
