use super::*;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicU32, Ordering};

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("hopper-settings-{}-{n}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).expect("a folder");
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("settings.json")
    }

    fn write(&self, text: &str) {
        fs::write(self.file(), text).expect("a file");
    }

    fn holds(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.file()).expect("a file")).expect("JSON")
    }

    /// As a server that starts now has it.
    fn open(&self) -> SettingsFile {
        let settings = Settings::read(&self.file()).expect("settings");
        SettingsFile::new(self.file(), settings, vec!["one".to_owned()])
    }
}

fn edit(settings: &SettingsFile) -> EditSettings {
    EditSettings {
        version: settings.show().version,
        ..EditSettings::default()
    }
}

fn operator(name: &str) -> EngineChoice {
    EngineChoice {
        operator: Some(name.into()),
        ..EngineChoice::default()
    }
}

#[test]
fn a_folder_for_copies_is_named_in_full_and_the_ones_in_them_are_not() {
    let wrong = |folder: &str, only: &str| {
        let set = CopiesChoice {
            folder: Some(folder.to_owned()),
            only: Some(vec![only.to_owned()]),
        };
        wrong_copies(&set).is_some()
    };
    assert!(!wrong("/big/copies", "libs/shared") && !wrong("/big", "libs/"));
    assert!(wrong("copies", "libs") && wrong("~/copies", "libs"));
    for only in ["", "/libs", "../libs", "libs/../..", "--stdin", "a//b"] {
        assert!(wrong("/big", only), "{only}");
    }
    assert!(wrong_copies(&CopiesChoice::default()).is_none());
}

#[test]
fn a_model_is_one_word_that_no_program_reads_as_an_option() {
    for (word, fits) in [
        ("some/model-5:free", true),
        ("opus[1m]", true),
        ("", false),
        ("--yolo", false),
        ("two words", false),
        ("a\nb", false),
    ] {
        for field in ["model", "effort"] {
            let one = json!({"one": {"subagents": {field: word}}});
            for set in [
                json!({"models": one}),
                json!({"worksite_models": {"/work/a": one}}),
            ] {
                let folder = Folder::new();
                folder.write(&set.to_string());
                let read = Settings::read(&folder.file());
                assert_eq!(read.is_ok(), fits, "{word:?}: {read:?}");
            }
        }
    }
}

#[test]
fn a_change_counts_at_once_and_leaves_the_rest_of_the_file() {
    let folder = Folder::new();
    folder.write(
        r#"{"port": 7000, "backups": 7, "setup": {"/work/a": "make"},
            "worksite_engines": {"/work/a": {"checker": "one"}, "/work/b": {"operator": "one"}}}"#,
    );
    let settings = folder.open();
    let worksite = |raw: &str| WorksiteKey::parse(raw).expect("a worksite");
    let mut change = edit(&settings);
    change.engines = Some(operator("two"));
    change.check_minutes = Some(90);
    // What is said again is not written again, and one with nothing set goes.
    change.log_days = Some(7);
    change.worksite_engines = Some(BTreeMap::from([
        (worksite("/work/a"), operator("three")),
        (worksite("/work/b"), EngineChoice::default()),
    ]));
    let model = |name: &str| ModelChoice {
        model: Some(name.into()),
        effort: None,
    };
    let models = |job_high| ModelsChoice {
        job_high,
        ..ModelsChoice::default()
    };
    let all = [
        ("one", models(model("m"))),
        ("two", ModelsChoice::default()),
    ];
    let all = all.map(|(engine, set)| (engine.to_owned(), set));
    change.models = Some(BTreeMap::from(all));
    let here = BTreeMap::from([("one".to_owned(), models(model("n")))]);
    change.worksite_models = Some(BTreeMap::from([(worksite("/work/a"), here)]));
    let shown = settings.edit(change).expect("written");
    assert_eq!(shown, settings.show());
    assert_eq!(settings.now().check_minutes, 90);
    let wanted = json!({
        "port": 7000, "backups": 7, "setup": {"/work/a": "make"}, "check_minutes": 90,
        "engines": {"operator": "two"}, "worksite_engines": {"/work/a": {"operator": "three"}},
        "models": {"one": {"job_high": {"model": "m"}}},
        "worksite_models": {"/work/a": {"one": {"job_high": {"model": "n"}}}},
    });
    assert_eq!(folder.holds(), wanted);
}

#[test]
fn a_first_change_makes_the_file_for_its_owner_alone() {
    let folder = Folder::new();
    let settings = folder.open();
    let mut change = edit(&settings);
    change.backups = Some(0);
    settings.edit(change).expect("written");
    assert_eq!(folder.holds(), json!({"backups": 0}));
    let mode = |path: PathBuf| fs::metadata(path).expect("a file").permissions().mode() & 0o777;
    assert_eq!(mode(folder.file()), 0o600);
}

#[test]
fn a_link_to_the_file_and_its_permissions_stay() {
    let folder = Folder::new();
    let real = folder.0.join("dotfile.json");
    fs::write(&real, "{}").expect("a file");
    fs::set_permissions(&real, fs::Permissions::from_mode(0o644)).expect("a mode");
    symlink(&real, folder.file()).expect("a link");
    let settings = folder.open();
    let mut change = edit(&settings);
    change.leftover_days = Some(5);
    settings.edit(change).expect("written");
    assert!(folder.file().is_symlink());
    assert_eq!(folder.holds(), json!({"leftover_days": 5}));
    let mode = fs::metadata(&real).expect("a file").permissions().mode();
    assert_eq!(mode & 0o777, 0o644);
}

#[test]
fn a_change_from_an_older_look_is_refused_and_writes_nothing() {
    let folder = Folder::new();
    let settings = folder.open();
    let mut late = edit(&settings);
    late.backups = Some(1);
    folder.write(r#"{"backups": 3}"#);
    let refused = settings.edit(late).expect_err("somebody was faster");
    let words = refused.into_words().expect("words");
    assert!(words.contains("changed meanwhile"), "{words}");
    assert_eq!(folder.holds(), json!({"backups": 3}));
}

#[test]
fn what_the_server_would_not_start_with_is_not_written() {
    let folder = Folder::new();
    folder.write(r#"{"backups": 3}"#);
    let settings = folder.open();
    let worksite = WorksiteKey::parse("/work/a").expect("a worksite");
    let copies = CopiesChoice {
        folder: Some("copies".into()),
        only: None,
    };
    let mut wrong = edit(&settings);
    wrong.copies = Some(BTreeMap::from([(worksite, copies)]));
    let words = settings.edit(wrong).expect_err("no full path");
    let words = words.into_words().expect("words");
    assert!(words.contains("has to be a full path"), "{words}");
    let mut wrong = edit(&settings);
    wrong.check_minutes = Some(0);
    assert!(settings.edit(wrong).is_err());
    assert_eq!(folder.holds(), json!({"backups": 3}));
}

#[test]
fn a_set_up_command_is_set_changed_and_removed_and_stays_when_not_named() {
    let folder = Folder::new();
    folder.write(r#"{"port": 7000, "setup": {"/work/b": "make\nmake seed"}}"#);
    let settings = folder.open();
    let worksite = |raw: &str| WorksiteKey::parse(raw).expect("a worksite");
    let theirs = (worksite("/work/b"), "make\nmake seed".to_owned());
    let save = |setup| {
        let mut change = edit(&settings);
        change.setup = setup;
        settings.edit(change).expect("written")
    };
    for command in ["pnpm install", "pnpm install &&\n  pnpm build"] {
        let here = (worksite("/work/a"), command.to_owned());
        let shown = save(Some(BTreeMap::from([here, theirs.clone()])));
        assert_eq!(shown.setup[&worksite("/work/a")], command);
        let wanted = json!({"/work/a": command, "/work/b": "make\nmake seed"});
        assert_eq!(folder.holds(), json!({"port": 7000, "setup": wanted}));
    }
    let before = folder.holds();
    save(None);
    assert_eq!(folder.holds(), before);
    save(Some(BTreeMap::from([theirs])));
    let wanted = json!({"port": 7000, "setup": {"/work/b": "make\nmake seed"}});
    assert_eq!(folder.holds(), wanted);
}

#[test]
fn a_new_set_up_command_is_neither_blank_nor_holds_a_nul() {
    let folder = Folder::new();
    // What somebody wrote by hand is theirs, and does not stop a change of another one.
    let text = r#"{"setup": {"/work/b": " "}}"#;
    folder.write(text);
    let settings = folder.open();
    let worksite = |raw: &str| WorksiteKey::parse(raw).expect("a worksite");
    let with = |command: &str| {
        let mut change = edit(&settings);
        change.setup = Some(BTreeMap::from([
            (worksite("/work/a"), command.to_owned()),
            (worksite("/work/b"), " ".to_owned()),
        ]));
        settings.edit(change)
    };
    for (command, why) in [
        ("", "cannot be blank"),
        (" \n\t", "cannot be blank"),
        ("make\0", "NUL"),
    ] {
        let words = with(command).expect_err("refused");
        let words = words.into_words().expect("words");
        assert!(words.contains(why), "{command:?}: {words}");
        let held = fs::read_to_string(folder.file()).expect("a file");
        assert_eq!(held, text, "{command:?}");
    }
    with("make").expect("written");
    let wanted = json!({"setup": {"/work/a": "make", "/work/b": " "}});
    assert_eq!(folder.holds(), wanted);
}

#[test]
fn a_file_that_cannot_be_read_changes_nothing_and_is_not_written() {
    let folder = Folder::new();
    folder.write(r#"{"backups": 3}"#);
    let settings = folder.open();
    folder.write(r#"{"backups": 4"#);
    assert_eq!(settings.now().backups, 3);
    let shown = settings.show();
    assert!(shown.problem.is_some() && shown.backups == 3, "{shown:?}");
    let mut change = edit(&settings);
    change.backups = Some(5);
    let words = settings.edit(change).expect_err("it is broken");
    let words = words.into_words().expect("words");
    assert!(words.contains("in the file first"), "{words}");
    let text = fs::read_to_string(folder.file()).expect("a file");
    assert_eq!(text, r#"{"backups": 4"#);

    folder.write(r#"{"backups": 4}"#);
    assert_eq!((settings.now().backups, settings.show().problem), (4, None));
}

#[test]
fn what_waits_for_a_restart_is_named() {
    let folder = Folder::new();
    let settings = folder.open();
    assert!(settings.show().waits_for_restart.is_empty());
    folder.write(r#"{"port": 7000, "hosts": ["job.example.net"], "backups": 1}"#);
    assert_eq!(settings.show().waits_for_restart, ["port"]);
    // A name written by hand counts at once, so it waits for nothing.
    assert_eq!(settings.now().hosts, ["job.example.net"]);
}

#[test]
fn what_is_set_for_a_folder_goes_to_the_new_one_and_the_rest_stays() {
    let folder = Folder::new();
    let (shop, other) = (json!("make\n"), json!("make other"));
    let old = json!({
        "port": 7000,
        "backups": 7,
        "engines": {"checker": "one"},
        "setup": {"/work/shop": shop, "/work/shop/inside": other},
        "copies": {"/work/shop": {"folder": "/big", "only": ["libs"]}},
        "worksite_engines": {"/work/shop": {"operator": "one"}, "/work/b": {"foreman": "one"}},
        "worksite_models": {"/work/shop": {"one": {"checker": {"model": "m"}}}},
    });
    // As a person has written it, which stays for as long as nothing is changed.
    let text = old.to_string();
    folder.write(&text);
    let settings = folder.open();
    let key = |raw: &str| WorksiteKey::parse(raw).expect("a worksite");
    let (from, to) = (key("/work/shop"), key("/work/store"));

    let before = settings.take_over(&from, &to).expect("taken over");
    // For a moment both have it, so that no crash leaves a worksite without.
    for name in BY_WORKSITE {
        let set = &folder.holds()[name];
        assert_eq!(set["/work/store"], old[name]["/work/shop"], "{name}");
        assert_eq!(set["/work/shop"], old[name]["/work/shop"], "{name}");
    }
    settings.put_back(before).expect("put back");
    assert_eq!(fs::read_to_string(folder.file()).expect("a file"), text);

    settings.take_over(&from, &to).expect("taken over");
    settings.forget(&from).expect("forgotten");
    let mut expected = old.clone();
    for name in BY_WORKSITE {
        let set = expected[name].as_object_mut().expect("by worksite");
        let its = set.remove("/work/shop").expect("set");
        set.insert("/work/store".into(), its);
    }
    assert_eq!(folder.holds(), expected);
    assert_eq!(settings.now().setup[&to], "make\n");

    // Whoever has nothing set has no file written for it.
    fs::remove_file(folder.file()).expect("removed");
    settings.take_over(&from, &to).expect("nothing to do");
    settings.forget(&from).expect("nothing to do");
    assert!(!folder.file().exists());
}
