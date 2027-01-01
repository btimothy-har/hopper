//! Starting on what an older version left. `older/store-0.1.0.db` is an empty store as the migrations of 0.1.0 make it.
//! `older/store-0.5.1.db` is one as 0.5.1 leaves it after it has served it: the key, and the worksite `/work/repo`.

use crate::machine::{Home, Server, empty_repository};
use serde_json::{Value, json};
use std::path::PathBuf;

pub const OLD: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/binary/older/store-0.1.0.db"
);

const SERVED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/binary/older/store-0.5.1.db"
);

/// The same with 29 more worksites, each `/home/someone/projects/example-service-NN`.
pub const SERVED_MANY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/binary/older/store-0.5.1-many.db"
);

/// The same with no worksite.
const UNUSED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/binary/older/store-0.5.1-unused.db"
);

/// The same as `hopper restore` of 0.5.1 leaves it, before any start: no key, and a change feed that was cut.
const RESTORED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/binary/older/store-0.5.1-restored.db"
);

const HERE: &str = "/work/repo";
const NOTHING_SET: &str = r#"{"port": 0}"#;
const SETTINGS: &str = "/api/v1/settings";

/// The names of what is beside the store.
fn beside_the_store(home: &Home) -> Vec<std::ffi::OsString> {
    let entries = std::fs::read_dir(home.path("state")).expect("list");
    let mut names: Vec<_> = entries
        .map(|entry| entry.expect("one").file_name())
        .collect();
    names.sort();
    names
}

fn settings_of(home: &Home) -> String {
    std::fs::read_to_string(home.path("config/settings.json")).expect("the settings")
}

fn said_in(home: &Home) -> Value {
    serde_json::from_str(&settings_of(home)).expect("JSON")
}

fn for_each_role(engine: &str) -> Value {
    json!({"foreman": engine, "operator": engine, "checker": engine})
}

/// The engine of a new Hopper, and the one that a Hopper had before. Asked of a server, since only the binary and the
/// engines themselves name one.
fn engines() -> [String; 2] {
    let home = Home::new();
    let server = home.serve();
    let known = server.get(SETTINGS)["known_engines"].take();
    serde_json::from_value(known).expect("two engines")
}

/// A home with these settings and what 0.5.1 left.
fn left_by_0_5_1(settings: &str) -> Home {
    let home = Home::with(settings);
    std::fs::create_dir_all(home.path("state")).expect("a folder");
    std::fs::copy(SERVED, home.path("state/hopper.db")).expect("a store");
    home
}

/// Makes the settings impossible to write: a folder stands where the new file would be put together.
pub fn cannot_write(home: &Home) -> PathBuf {
    let in_the_way = home.path("config/settings.part");
    std::fs::create_dir(&in_the_way).expect("a folder");
    in_the_way
}

fn add(server: &Server, worksite: &str) -> Value {
    server.post("/api/v1/worksites", &json!({"key": worksite}))
}

#[test]
fn a_start_on_what_0_1_0_left_adds_only_the_engines_to_the_settings_and_no_file() {
    // Only the default level is set, which the other levels of a Job take by themselves.
    let settings = r#"{"port": 0,  "models": {"one": {"job_default": {"model": "m"}}}}"#;
    let old = Home::with(settings);
    std::fs::create_dir_all(old.path("state")).expect("a folder");
    std::fs::copy(OLD, old.path("state/hopper.db")).expect("a store");
    let new = Home::with(settings);
    for home in [&old, &new] {
        assert!(home.serve().stop());
    }
    // 0.1.0 never served this store, so it is as a new one: all that a start adds is the engines for all.
    let mut now = said_in(&old);
    assert_eq!(now, said_in(&new));
    let engines = now.as_object_mut().expect("settings").remove("engines");
    assert!(engines.is_some());
    assert_eq!(now, serde_json::from_str::<Value>(settings).expect("JSON"));
    assert_eq!(beside_the_store(&old), beside_the_store(&new));
}

#[test]
fn an_upgraded_hopper_goes_on_with_what_it_ran_for_all_and_in_each_worksite() {
    let [_, before] = engines();
    let home = left_by_0_5_1(NOTHING_SET);
    let server = home.serve();
    let all = for_each_role(&before);
    assert_eq!(said_in(&home)["engines"], all);
    assert_eq!(said_in(&home)["worksite_engines"], json!({HERE: all}));
    assert_eq!(server.get(SETTINGS)["engines"], all);
    assert!(server.stop());

    // A second start has nothing to write.
    let written = settings_of(&home);
    assert!(home.serve().stop());
    assert_eq!(settings_of(&home), written);
}

#[test]
fn a_store_that_was_restored_and_upgraded_before_any_start_goes_on_with_what_it_ran() {
    let [_, before] = engines();
    let home = Home::with(NOTHING_SET);
    std::fs::create_dir_all(home.path("state")).expect("a folder");
    std::fs::copy(RESTORED, home.path("state/hopper.db")).expect("a store");
    assert!(home.serve().stop());
    assert_eq!(said_in(&home)["engines"], for_each_role(&before));
    assert_eq!(
        said_in(&home)["worksite_engines"][HERE],
        for_each_role(&before)
    );
}

#[test]
fn an_upgrade_leaves_what_was_chosen() {
    let [new, before] = engines();
    let all = json!({"foreman": new, "operator": before, "checker": new});
    let chosen =
        json!({"port": 0, "engines": all, "worksite_engines": {HERE: for_each_role(&new)}});
    let home = left_by_0_5_1(&chosen.to_string());
    assert!(home.serve().stop());
    assert_eq!(settings_of(&home), chosen.to_string());

    // One role for all and another in the worksite. The rest there is what ran: what is set for all, or the old one.
    let some = json!({"port": 0, "engines": {"operator": new}, "worksite_engines": {HERE: {"checker": new}}});
    let home = left_by_0_5_1(&some.to_string());
    assert!(home.serve().stop());
    let all = json!({"foreman": before, "operator": new, "checker": before});
    let here = json!({"foreman": before, "operator": new, "checker": new});
    assert_eq!(said_in(&home)["engines"], all);
    assert_eq!(said_in(&home)["worksite_engines"][HERE], here);
}

#[test]
fn a_new_hopper_is_given_the_new_engine_and_no_worksite_follows_a_later_change() {
    let [new, before] = engines();
    let home = Home::new();
    let server = home.serve();
    assert_eq!(said_in(&home)["engines"], for_each_role(&new));
    add(&server, "/work/one");

    let shown = server.get(SETTINGS);
    let change = json!({"version": shown["version"], "engines": for_each_role(&before)});
    server.good("PATCH", SETTINGS, Some(&change));
    add(&server, "/work/two");
    let here = &said_in(&home)["worksite_engines"];
    assert_eq!(here["/work/one"], for_each_role(&new));
    assert_eq!(here["/work/two"], for_each_role(&before));
}

#[test]
fn a_worksite_whose_folder_changed_takes_its_engines_along() {
    let [new, before] = engines();
    let home = Home::new();
    let old = empty_repository(&home);
    let server = home.serve();
    add(&server, &old);
    // Only the worksite has the new engine from here on.
    let shown = server.get(SETTINGS);
    let change = json!({"version": shown["version"], "engines": for_each_role(&before)});
    server.good("PATCH", SETTINGS, Some(&change));

    let moved = home.path("moved").display().to_string();
    std::fs::rename(&old, &moved).expect("renamed");
    let change = json!({"worksite": old, "folder": moved, "sure": true});
    server.post("/api/v1/worksites/folder", &change);
    let there = json!({&moved: for_each_role(&new)});
    assert_eq!(said_in(&home)["worksite_engines"], there);
    assert!(server.stop());

    // The next start has nothing to give it.
    let written = settings_of(&home);
    assert!(home.serve().stop());
    assert_eq!(settings_of(&home), written);
}

#[test]
fn a_hopper_that_was_installed_and_never_used_goes_on_with_what_it_had() {
    let [_, before] = engines();
    // Served once and no more, as an install leaves it: the key, and no worksite.
    let home = Home::new();
    std::fs::create_dir_all(home.path("state")).expect("a folder");
    std::fs::copy(UNUSED, home.path("state/hopper.db")).expect("a store");
    assert!(home.serve().stop());
    assert_eq!(said_in(&home)["engines"], for_each_role(&before));
}

#[test]
fn an_entry_taken_out_by_hand_is_read_as_what_is_set_for_all() {
    let home = Home::new();
    let server = home.serve();
    add(&server, HERE);
    assert!(server.stop());
    std::fs::write(home.path("config/settings.json"), NOTHING_SET).expect("settings");
    let server = home.serve();
    assert_eq!(server.get(SETTINGS)["problem"], Value::Null);
    // What is for all is saved again. A worksite that is there is not given one.
    assert_eq!(said_in(&home)["engines"]["foreman"], engines()[0]);
    assert_eq!(said_in(&home)["worksite_engines"], Value::Null);
}

#[test]
fn a_start_that_cannot_write_the_settings_says_what_to_add_and_leaves_that_to_the_next() {
    let [_, before] = engines();
    let home = left_by_0_5_1(NOTHING_SET);
    let in_the_way = cannot_write(&home);
    let said = home.fail(&["serve"]);
    let all = for_each_role(&before);
    for words in [
        "config/settings.json",
        &format!("\"engines\": {all}"),
        &format!("\"worksite_engines\": {}", json!({HERE: all})),
    ] {
        assert!(said.contains(words), "{said}");
    }
    assert_eq!(settings_of(&home), NOTHING_SET);

    std::fs::remove_dir(in_the_way).expect("remove");
    assert!(home.serve().stop());
    assert_eq!(said_in(&home)["engines"], all);
}

#[test]
fn a_file_that_cannot_be_written_starts_where_nothing_is_missing_and_takes_no_new_worksite() {
    let [new, _] = engines();
    let full = json!({"port": 0, "engines": for_each_role(&new)}).to_string();
    let home = Home::with(&full);
    cannot_write(&home);
    let server = home.serve();
    let refused = server.ask("POST", "/api/v1/worksites", Some(&json!({"key": HERE})));
    assert_ne!(refused.status, 200);
    let why = refused.json()["message"].to_string();
    assert!(why.contains("worksite_engines"), "{why}");
    assert_eq!(server.get("/api/v1/worksites")["worksites"], json!([]));
    assert_eq!(settings_of(&home), full);
}
