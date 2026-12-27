//! Starting on what an older version left. `older/store-0.1.0.db` is an empty store as the migrations of 0.1.0 make it.

use crate::machine::Home;
use serde_json::{Value, json};
use std::path::Path;

const OLD: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/binary/older/store-0.1.0.db"
);

/// A home with these settings, on which 0.1.0 ran.
pub fn from_0_1_0(settings: &Value) -> Home {
    on_0_1_0(Home::with(&settings.to_string()))
}

/// The same in a home that has its settings already.
pub fn on_0_1_0(home: Home) -> Home {
    std::fs::create_dir_all(home.path("state")).expect("a folder");
    std::fs::copy(OLD, home.path("state/hopper.db")).expect("a store");
    home
}

pub fn settings(home: &Home) -> Value {
    let raw = std::fs::read_to_string(home.path("config/settings.json")).expect("the settings");
    serde_json::from_str(&raw).expect("JSON")
}

pub fn write(home: &Home, settings: &Value) {
    std::fs::write(home.path("config/settings.json"), settings.to_string()).expect("write");
}

fn only_default() -> Value {
    json!({"port": 0, "setup": {"/work/a": "make"}, "models": {"one": {"job_default": {"model": "m"}}}})
}

#[test]
fn the_levels_of_a_job_are_filled_once_and_never_again() {
    let home = from_0_1_0(&only_default());
    assert!(home.serve().stop());
    let model = json!({"model": "m"});
    let mut filled = only_default();
    filled["models"]["one"] = json!({"job_high": model, "job_default": model, "job_low": model});
    assert_eq!(settings(&home), filled);

    // Emptied on purpose, so it stays empty: at the next start, and also when an old store comes back.
    write(&home, &only_default());
    assert!(home.serve().stop());
    assert_eq!(settings(&home), only_default());
    assert!(Path::new(OLD).is_file());
    let store = home.path("state/hopper.db");
    let as_it_is = || {};
    let broken = || std::fs::write(&store, "no database").expect("write");
    let gone = || std::fs::remove_file(&store).expect("remove");
    for happens in [&as_it_is as &dyn Fn(), &broken, &gone] {
        happens();
        home.say(&["restore", OLD]);
        assert!(home.serve().stop());
        assert_eq!(settings(&home), only_default());
    }
}

#[test]
fn a_new_store_leaves_the_settings_alone() {
    let home = Home::with(&only_default().to_string());
    assert!(home.serve().stop());
    assert_eq!(settings(&home), only_default());
}

#[test]
fn a_file_that_cannot_be_written_stops_the_start_until_it_can() {
    let home = from_0_1_0(&only_default());
    // The new file is written here first.
    let staged = home.path("config/settings.part");
    std::fs::create_dir(&staged).expect("in the way");
    let why = home.fail(&["serve"]);
    assert!(why.contains("set them there yourself"), "{why}");
    assert_eq!(settings(&home), only_default());

    std::fs::remove_dir(&staged).expect("out of the way");
    assert!(home.serve().stop());
    assert_eq!(settings(&home)["models"]["one"]["job_low"]["model"], "m");
}

#[test]
fn a_file_that_needs_no_copy_does_not_have_to_be_writable() {
    let model = json!({"model": "m"});
    let every = json!({"job_high": model, "job_default": model, "job_low": model});
    for models in [every, json!({"foreman": model, "job_high": model})] {
        let as_it_was = json!({"port": 0, "models": {"one": models}});
        let home = from_0_1_0(&as_it_was);
        std::fs::create_dir(home.path("config/settings.part")).expect("in the way");
        assert!(home.serve().stop());
        assert_eq!(settings(&home), as_it_was);
    }
}

#[test]
fn settings_that_move_to_another_machine_with_a_backup_are_filled_there() {
    let home = Home::new();
    assert!(home.serve().stop());
    write(&home, &only_default());
    home.say(&["restore", OLD]);
    assert!(home.serve().stop());
    assert_eq!(settings(&home)["models"]["one"]["job_high"]["model"], "m");
}
