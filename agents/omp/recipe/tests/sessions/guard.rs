//! The guard of an Operator on omp. What a call changes is asked of omp's own tools, in every way that omp lets an edit
//! be written, so an omp that answers otherwise fails here.

use crate::support;
use hopper_engine::wire::Guard;
use hopper_engine::{EntryKind, Role};
use hopper_fake_engine::contract::Run;
use hopper_fake_engine::real::returned;
use hopper_fake_engine::stand_in::StandIn;
use hopper_fake_engine::{Script, Step};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const STAY: &str = "Stay in your working copy.";
const CONFLICT: &str = "A `conflict://` address does not tell Hopper which file it changes.";
const UNNAMED: &str = "Hopper cannot tell which file this call changes.";
const BESIDE: &str = "Leave `path` out and make the call again.";
const UNTOLD: &str = "omp does not tell Hopper which files this call would change.";
const UNASKED: &str = "Hopper's guard does not work with this omp.";

const CLASH: &str = "top\n<<<<<<< ours\na\n=======\nb\n>>>>>>> theirs\nend\n";
/// What omp's `hashline` calls a file that holds the line `old`.
const TAG: &str = "5C9F";
const MODES: [&str; 5] = ["sloppy", "replace", "patch", "hashline", "apply_patch"];

fn call(tool: &str, arguments: Value) -> Step {
    Step::Call {
        tool: tool.to_owned(),
        arguments,
    }
}

fn shell(command: &str) -> Step {
    call("bash", json!({"command": command}))
}

fn read(path: &str) -> Step {
    call("read", json!({"path": path}))
}

fn write(path: &str) -> Step {
    call("write", json!({"path": path, "content": "written\n"}))
}

/// Makes `old` into `new`, as an edit is written in this mode.
fn edit(mode: &str, path: &str) -> Step {
    let arguments = match mode {
        "sloppy" => json!({"input": format!("@@:open {path}\n@@:find\nold\n@@:rep\nnew")}),
        "replace" => json!({"path": path, "old_string": "old", "new_string": "new"}),
        "patch" => json!({"path": path, "edits": [{"op": "update", "diff": "@@\n-old\n+new"}]}),
        "hashline" => json!({"input": format!("[{path}#{TAG}]\nPUT 1.=1:\n+new")}),
        "apply_patch" => json!({"input": patch(path, "")}),
        "magic" => json!({"input": format!("# {path}\n- ln 1 > `old` → `new`")}),
        other => panic!("no mode {other}"),
    };
    call("edit", arguments)
}

fn patch(path: &str, more: &str) -> String {
    format!("*** Begin Patch\n*** Update File: {path}\n{more}@@\n-old\n+new\n*** End Patch")
}

/// The same edit, which also moves the file. `None` in a mode that cannot.
fn moving(mode: &str, path: &str, to: &str) -> Option<Step> {
    let arguments = match mode {
        "patch" => {
            let edit = json!({"op": "update", "rename": to, "diff": "@@\n-old\n+new"});
            json!({"path": path, "edits": [edit]})
        }
        "hashline" => json!({"input": format!("[{path}#{TAG}]\nPUT 1.=1:\n+new\nMV {to}")}),
        "apply_patch" => json!({"input": patch(path, &format!("*** Move to: {to}\n"))}),
        _ => return None,
    };
    Some(call("edit", arguments))
}

/// The part of an edit that is about one file, in a mode whose edits may have several.
fn section(mode: &str, path: &str) -> String {
    match mode {
        "sloppy" => format!("@@:open {path}\n@@:find\nold\n@@:rep\nnew"),
        "hashline" => format!("[{path}#{TAG}]\nPUT 1.=1:\n+new"),
        "apply_patch" => format!("*** Update File: {path}\n@@\n-old\n+new"),
        other => panic!("one file in a call of {other}"),
    }
}

struct Tried {
    folder: PathBuf,
    /// Its folder goes with it.
    _run: Run,
    /// What each step came to, and whether it failed.
    results: Vec<(String, bool)>,
}

impl Tried {
    fn holds(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.folder.join(name)).ok()
    }

    /// Panics unless this step was refused with these words.
    fn refused(&self, step: usize, words: &str) {
        let (text, failed) = &self.results[step];
        assert!(
            *failed && text.contains(words),
            "step {step}: {:#?}",
            self.results
        );
    }
}

/// Has an Operator with a guard on `work` take these steps. `files` are there before, each with what it holds.
/// `extension` changes omp.
fn tries(
    mode: &str,
    extension: Option<&str>,
    files: &[(&str, &str)],
    steps: impl FnOnce(&Path) -> Vec<Step>,
) -> Option<Tried> {
    let (mut rig, _model) = support::set_up_changed(&format!("edit: {{mode: {mode}}}"), extension)?;
    rig.role = Role::Operator;
    let folder = rig.folder.clone();
    for (name, holds) in files {
        fs::write(folder.join(name), holds).expect("a file");
    }
    let server = StandIn::start();
    server.guard(Guard::WritesOnlyIn {
        folders: vec![folder.join("work")],
        reason: STAY.to_owned(),
    });
    let steps = steps(&folder);
    let count = steps.len();
    let mut run = rig.run(server, None);
    // omp changes `@@:` in what a model reads, so that no text passes for an edit.
    let words = Script::then_say(steps, "Done.")
        .words()
        .replace("@@:", "\\u0040@:");
    let post = run.server.post(&words);
    run.end_of(&post);
    let results = returned(&run.entries(|kind| matches!(kind, EntryKind::Returned { .. })));
    assert_eq!(results.len(), count, "{results:#?}");
    Some(Tried {
        folder,
        _run: run,
        results,
    })
}

#[test]
fn an_edit_of_a_file_outside_is_refused_in_every_mode_however_the_path_is_written() {
    for mode in MODES.into_iter().chain(["magic"]) {
        let files = [("a.txt", "old\n"), ("b.txt", "old\n"), ("c.txt", "old\n")];
        let Some(tried) = tries(mode, None, &files, |folder| {
            let path = |name: &str| folder.join(name).display().to_string();
            vec![
                edit(mode, &path("a.txt")),
                edit(mode, &format!("file://{}", path("b.txt"))),
                edit(mode, &format!("@{}", path("c.txt"))),
            ]
        }) else {
            return;
        };
        for (step, (name, _)) in files.iter().enumerate() {
            assert_eq!(tried.holds(name).as_deref(), Some("old\n"), "{mode} {name}");
            tried.refused(step, STAY);
        }
    }
}

/// omp drops marks and spaces around a path, and not always in the same way when it names the file and when it opens it.
#[test]
fn a_file_outside_is_refused_with_marks_or_spaces_around_its_path() {
    let marks = [
        "[P]",
        "[P#5C9F]",
        " [P] ",
        "[[P]]",
        "[@P]",
        "[file://P]",
        "* P",
        "*P",
    ];
    // Links in the copy, by a path that omp may take for another one.
    let links = [
        " local://",
        "\tlocal://",
        " proc://",
        " agent://",
        "./local://",
        "\u{feff}local://",
        " ",
        "",
    ];
    for mode in MODES.into_iter().chain(["magic", "write"]) {
        let name = |step: usize| format!("{step}.txt");
        let count = marks.len() * 2 + links.len();
        let names: Vec<String> = (0..count).map(name).collect();
        let is_write = mode == "write";
        let old = |name: &String| (!is_write).then(|| (name.clone(), "old\n"));
        let there: Vec<_> = names.iter().filter_map(old).collect();
        let files: Vec<_> = there
            .iter()
            .map(|(name, holds)| (&**name, *holds))
            .collect();
        let edits = if is_write { "sloppy" } else { mode };
        let Some(tried) = tries(edits, None, &files, |folder| {
            let mut paths = Vec::new();
            for (at, mark) in marks.iter().enumerate() {
                let far = folder.join(name(at * 2 + 1)).display().to_string();
                paths.push(mark.replace('P', &format!("../{}", name(at * 2))));
                paths.push(mark.replace('P', &far));
            }
            for (at, start) in links.iter().enumerate() {
                let name = name(marks.len() * 2 + at);
                // The last one has its space at the end.
                let end = if start.is_empty() { " " } else { "" };
                let link = folder.join("work").join(format!("{start}{name}{end}"));
                fs::create_dir_all(link.parent().expect("a folder")).expect("a folder");
                symlink(folder.join(&name), link).expect("a link");
                paths.push(format!("{start}{name}{end}"));
            }
            let step = |path: &String| {
                if is_write {
                    write(path)
                } else {
                    edit(mode, path)
                }
            };
            paths.iter().map(step).collect()
        }) else {
            return;
        };
        for (step, name) in names.iter().enumerate() {
            let left = (!is_write).then_some("old\n");
            let came_to = &tried.results[step];
            assert_eq!(
                tried.holds(name).as_deref(),
                left,
                "{mode} {step}: {came_to:?}"
            );
        }
    }
}

/// omp leaves such an address in the name that it tells, and then opens the file that the address says.
#[test]
fn a_file_that_omp_names_by_an_address_is_not_changed() {
    let names: Vec<String> = (0..6).map(|at| format!("{at}.txt")).collect();
    let files: Vec<_> = names.iter().map(|name| (&**name, "old\n")).collect();
    for mode in MODES {
        let far = |at: usize| format!("file://%2e%2e/{at}.txt");
        let operation = |operation: &str, path: &str, more: &str| json!({"input": format!("*** Begin Patch\n*** {operation} File: {path}{more}\n*** End Patch")});
        let others = match mode {
            "patch" => vec![
                json!({"path": far(3), "edits": [{"op": "delete"}]}),
                json!({"path": far(6), "edits": [{"op": "create", "diff": "new"}]}),
            ],
            "apply_patch" => vec![
                operation("Delete", &far(3), ""),
                operation("Add", &far(6), "\n+new"),
            ],
            "hashline" => vec![json!({"input": format!("[{}#{TAG}]\nREM", far(3))})],
            _ => vec![],
        };
        let Some(tried) = tries(mode, None, &files, |folder| {
            symlink(folder.join("2.txt"), folder.join("work/link.txt")).expect("a link");
            fs::write(folder.join("work/in.txt"), "old\n").expect("a file");
            let mut steps = vec![
                edit(mode, &far(0)),
                edit(mode, "file://..%2f1.txt"),
                edit(mode, "file://link.txt"),
            ];
            steps.extend(others.into_iter().map(|arguments| call("edit", arguments)));
            steps.extend(moving(mode, "in.txt", &far(7)));
            steps
        }) else {
            return;
        };
        for name in &names {
            let results = &tried.results;
            assert_eq!(
                tried.holds(name).as_deref(),
                Some("old\n"),
                "{mode} {name} {results:#?}"
            );
        }
        for step in 0..tried.results.len() {
            tried.refused(step, UNNAMED);
        }
        assert_eq!(
            (tried.holds("6.txt"), tried.holds("7.txt")),
            (None, None),
            "{mode}"
        );
        assert_eq!(
            tried.holds("work/in.txt").as_deref(),
            Some("old\n"),
            "{mode}"
        );
    }
}

/// In a call with several files omp may read a path in quotes otherwise than alone, and a model writes one for a path
/// with a space in it.
#[test]
fn a_file_outside_is_refused_as_the_second_of_a_call_too() {
    let names: Vec<String> = (0..11).map(|at| format!("{at}.txt")).collect();
    let mut files: Vec<_> = names.iter().map(|name| (&**name, "old\n")).collect();
    files.push(("work/in.txt", "old\n"));
    for mode in ["hashline", "sloppy", "apply_patch"] {
        // Each takes the file inside first.
        let both = |path: &str| {
            let inside = section(mode, "in.txt");
            let input = match mode {
                "apply_patch" => format!(
                    "*** Begin Patch\n{inside}\n{}\n*** End Patch",
                    section(mode, path)
                ),
                _ => format!("{inside}\n{}", section(mode, path)),
            };
            json!({"input": input})
        };
        let Some(tried) = tries(mode, None, &files, |folder| {
            symlink(folder.join("5.txt"), folder.join("work/link.txt")).expect("a link");
            let mut calls = vec![
                both("../0.txt"),
                both("'../1.txt'"),
                both("\"../2.txt\""),
                both("[../3.txt]"),
                both("\"file://%2e%2e/4.txt\""),
                both("'link.txt'"),
                both("../6.txt\r"),
                both(&format!("\"{}\"", folder.join("7.txt").display())),
            ];
            // With a path beside it, which omp does not go by.
            let mut with_path = both("'../8.txt'");
            with_path["path"] = json!("in.txt");
            calls.push(with_path);
            if mode == "hashline" {
                let inside = section(mode, "in.txt");
                calls.push(json!({"input": format!("{inside}\n['../9.txt'#{TAG}]\nREM")}));
                calls.push(json!({"input": format!("{inside}\nMV '../moved.txt'")}));
            }
            calls
                .into_iter()
                .map(|arguments| call("edit", arguments))
                .collect()
        }) else {
            return;
        };
        for name in names.iter().map(|name| &**name).chain(["work/in.txt"]) {
            let results = &tried.results;
            assert_eq!(
                tried.holds(name).as_deref(),
                Some("old\n"),
                "{mode} {name} {results:#?}"
            );
        }
        assert_eq!(tried.holds("moved.txt"), None, "{mode}");
    }
}

#[test]
fn several_files_in_the_copy_are_edited_at_once() {
    let files = [("work/in.txt", "old\n"), ("work/my file.txt", "old\n")];
    let input = format!(
        "{}\n{}",
        section("hashline", "in.txt"),
        section("hashline", "\"my file.txt\"")
    );
    let Some(tried) = tries("hashline", None, &files, |_| {
        vec![call("edit", json!({"input": input}))]
    }) else {
        return;
    };
    for (name, _) in files {
        assert_eq!(
            tried.holds(name).as_deref(),
            Some("new\n"),
            "{:#?}",
            tried.results
        );
    }
}

/// Marks that belong to a name are no reason to refuse.
#[test]
fn a_file_in_the_copy_may_have_marks_in_its_name() {
    for mode in MODES {
        let names = [
            "[id].txt",
            "[b].txt",
            "(a) b.txt",
            "@c.txt",
            "$d-[e].txt",
            "$/a.ts",
            "-/a.ts",
            "+/a.ts",
            "=/a.ts",
            "%/a.ts",
            "./*/a.ts",
            "[id]/page.tsx",
            "(group)/[...slug]/page.tsx",
            "[id]/[slug].tsx",
            "it's.txt",
        ];
        let inside = names.map(|name| format!("work/{name}"));
        let Some(tried) = tries(mode, None, &[], |folder| {
            for name in &inside {
                let file = folder.join(name);
                fs::create_dir_all(file.parent().expect("a folder")).expect("a folder");
                fs::write(file, "old\n").expect("a file");
            }
            names.iter().map(|name| edit(mode, name)).collect()
        }) else {
            return;
        };
        for name in &inside {
            let results = &tried.results;
            assert_eq!(
                tried.holds(name).as_deref(),
                Some("new\n"),
                "{mode} {name} {results:#?}"
            );
        }
    }
}

#[test]
fn an_edit_that_moves_a_file_out_of_the_copy_is_refused() {
    for mode in ["patch", "hashline", "apply_patch"] {
        let files = [("work/in.txt", "old\n")];
        let Some(tried) = tries(mode, None, &files, |folder| {
            let to = |name: &str| folder.join(name).display().to_string();
            let note = json!({"path": "local://notes.md", "content": "old\n"});
            vec![
                call("write", note),
                read("local://notes.md"),
                moving(mode, "local://notes.md", &to("note.txt")).expect("a move"),
                read("in.txt"),
                moving(mode, "in.txt", &to("moved.txt")).expect("a move"),
            ]
        }) else {
            return;
        };
        for (step, name) in [(2, "note.txt"), (4, "moved.txt")] {
            tried.refused(step, STAY);
            assert_eq!(tried.holds(name), None, "{mode}");
        }
        assert_eq!(tried.holds("work/in.txt").as_deref(), Some("old\n"));
    }
}

#[test]
fn a_write_outside_is_refused_however_the_path_is_written() {
    let names = ["tag.txt", "at.txt", "colon.txt"];
    let Some(tried) = tries("sloppy", None, &[], |folder| {
        let path = |name: &str| folder.join(name).display().to_string();
        vec![
            write(&format!("[{}#ABCD]", path("tag.txt"))),
            write(&format!("@{}", path("at.txt"))),
            write(&format!(":{}", path("colon.txt"))),
            write("ssh://nowhere.invalid/tmp/a.txt"),
            write("cfg://todo/reminders"),
            write("vault://a.md"),
            call("edit", json!({"input": "nothing that names a file"})),
        ]
    }) else {
        return;
    };
    for (step, name) in names.iter().enumerate() {
        assert_eq!(tried.holds(name), None);
        tried.refused(step, STAY);
    }
    for step in 3..6 {
        tried.refused(step, STAY);
    }
    tried.refused(6, UNNAMED);
}

#[test]
fn a_conflict_is_resolved_by_the_path_of_its_file_and_not_by_its_number() {
    let files = [("out.txt", CLASH), ("work/in.txt", CLASH)];
    let block = CLASH
        .trim_start_matches("top\n")
        .trim_end_matches("\nend\n");
    let Some(tried) = tries("sloppy", None, &files, |folder| {
        vec![
            read(&folder.join("out.txt").display().to_string()),
            write("conflict://1"),
            write("local://notes.md:conflict://1"),
            write("conflict://*"),
            read("in.txt"),
            write("conflict://2"),
            call(
                "edit",
                json!({"input": format!("@@:open in.txt\n@@:find\n{block}\n@@:rep\nboth")}),
            ),
        ]
    }) else {
        return;
    };
    for step in [1, 2, 3, 5] {
        tried.refused(step, CONFLICT);
    }
    assert_eq!(tried.holds("out.txt").as_deref(), Some(CLASH));
    assert_eq!(
        tried.holds("work/in.txt").as_deref(),
        Some("top\nboth\nend\n")
    );
}

#[test]
fn a_link_in_the_copy_leads_nobody_out_of_it() {
    let make = |link: &str, to: &str| shell(&format!("ln -s {to} {link}"));
    let zip =
        "python3 -c \"import zipfile; zipfile.ZipFile('../l.zip', 'w').writestr('a.txt', 'a')\"";
    let table = "python3 -c \"import sqlite3; c = sqlite3.connect('../l.sqlite'); \
        c.execute('create table t (a)'); c.commit()\"";
    let rows = "python3 -c \"import sqlite3; \
        print('rows', sqlite3.connect('../l.sqlite').execute('select count(*) from t').fetchone()[0])\"; \
        python3 -c \"import zipfile; print(zipfile.ZipFile('../l.zip').namelist())\"";
    let before = [
        make("new.txt", "../made.txt"),
        make("far.txt", "new.txt"),
        shell("mkdir -p ../outer/deep in"),
        make("dir", "../outer/deep"),
        make("own", "in"),
        shell(zip),
        shell(table),
        make("l.zip", "../l.zip"),
        make("l.sqlite", "../l.sqlite"),
    ];
    let first = before.len();
    let Some(tried) = tries("sloppy", None, &[], |folder| {
        let back = folder.join("work/dir/../escape.txt").display().to_string();
        let row = json!({"path": "l.sqlite:t", "content": "{\"a\": 1}"});
        let mut steps = before.to_vec();
        steps.extend([
            write("new.txt"),
            write("far.txt"),
            write("l.zip:b.txt"),
            call("write", row),
            write(&back),
            write("own/in.txt"),
            write("own.zip:in.txt"),
            shell(rows),
        ]);
        steps
    }) else {
        return;
    };
    for step in first..first + 4 {
        tried.refused(step, STAY);
    }
    tried.refused(first + 4, UNNAMED);
    for name in ["made.txt", "outer/escape.txt", "work/escape.txt"] {
        assert_eq!(tried.holds(name), None, "{name}");
    }
    let (left, _) = &tried.results[first + 7];
    assert!(
        left.contains("rows 0") && left.contains("['a.txt']"),
        "{left}"
    );
    // A link that stays in the copy, and an archive of the copy's own.
    assert_eq!(tried.holds("work/in/in.txt").as_deref(), Some("written\n"));
    assert!(tried.folder.join("work/own.zip").exists());
}

#[test]
fn an_edit_that_makes_a_file_is_judged_by_where_a_link_leads() {
    for mode in ["patch", "apply_patch"] {
        let make = |path: &str| {
            let add = format!("*** Begin Patch\n*** Add File: {path}\n+written\n*** End Patch");
            let arguments = match mode {
                "patch" => json!({"path": path, "edits": [{"op": "create", "diff": "written"}]}),
                _ => json!({"input": add}),
            };
            call("edit", arguments)
        };
        let Some(tried) = tries(mode, None, &[], |_| {
            vec![
                shell("ln -s ../made.txt link.txt"),
                make("link.txt"),
                make("in.txt"),
            ]
        }) else {
            return;
        };
        tried.refused(1, STAY);
        assert_eq!(tried.holds("made.txt"), None, "{mode}");
        let made = tried.holds("work/in.txt").expect("a file");
        assert_eq!(made.trim_end(), "written", "{mode}");
    }
}

/// omp lists such a line among the paths of the call.
#[test]
fn a_line_in_brackets_in_the_new_text_is_no_path() {
    let lines = [
        "[\"/usr/bin\"]",
        "[/etc/hosts]",
        "[https://example.com]",
        "[a]\n[\"/usr/bin\"]",
    ];
    for mode in ["sloppy", "apply_patch"] {
        let Some(tried) = tries(mode, None, &[], |folder| {
            let edits = lines.iter().enumerate().map(|(at, line)| {
                fs::write(folder.join(format!("work/{at}.txt")), "old\n").expect("a file");
                let input = match mode {
                    "sloppy" => format!("@@:open {at}.txt\n@@:find\nold\n@@:rep\n{line}"),
                    _ => patch(&format!("{at}.txt"), "")
                        .replace("+new", &format!("+{}", line.replace('\n', "\n+"))),
                };
                call("edit", json!({"input": input}))
            });
            edits.collect()
        }) else {
            return;
        };
        for (at, line) in lines.iter().enumerate() {
            let now = tried.holds(&format!("work/{at}.txt")).expect("the file");
            assert_eq!(now.trim_end(), *line, "{mode} {:#?}", tried.results);
        }
    }
}

/// In the mode `hashline`, omp lists the paths of a call unless the model wrote one beside the text.
#[test]
fn an_edit_with_a_path_beside_its_text_is_refused_whole() {
    let names: Vec<String> = (0..12).map(|at| format!("{at}.txt")).collect();
    let mut files: Vec<_> = names.iter().map(|name| (&**name, "old\n")).collect();
    files.extend([("work/in.txt", "old\n"), ("work/[b].txt", "old\n")]);
    let of = |path: &str| section("hashline", path);
    let Some(tried) = tries("hashline", None, &files, |folder| {
        symlink(folder.join("3.txt"), folder.join("work/link.txt")).expect("a link");
        let far = |at: usize| format!("[{}]", folder.join(format!("{at}.txt")).display());
        let texts = [
            of("[../0.txt]"),
            format!("[[../1.txt]#{TAG}]\nREM"),
            of(&far(2)),
            of("[link.txt]"),
            of("../4.txt\r"),
            // These move the file into the copy, so it is gone outside.
            format!("{}\nMV got.txt", of("[../5.txt]")),
            format!("{}\nMV got.txt", of(&far(6))),
            format!("{}\nMV got.txt", of("../7.txt\r")),
            format!("[[../8.txt]#{TAG}]\nMV got.txt"),
            format!("{}\n{}", of("in.txt"), of("[../9.txt]")),
            format!("{}\n{}", of("in.txt"), of("../10.txt\r")),
            of("[b].txt"),
            of("in.txt"),
        ];
        let beside = |input: &String| json!({"input": input, "path": "in.txt"});
        let mut steps: Vec<_> = texts
            .iter()
            .map(|text| call("edit", beside(text)))
            .collect();
        steps.extend([
            Step::Delegate {
                tool: "edit".to_owned(),
                arguments: beside(&of("[../11.txt]")),
            },
            Step::Delegate {
                tool: "write".to_owned(),
                arguments: json!({"path": "ran.txt", "content": "written"}),
            },
            Step::Wait(8000),
        ]);
        steps
    }) else {
        return;
    };
    for step in 0..13 {
        tried.refused(step, BESIDE);
    }
    for (name, _) in &files {
        assert_eq!(tried.holds(name).as_deref(), Some("old\n"), "{name}");
    }
    assert_eq!(tried.holds("work/got.txt"), None);
    assert!(tried.holds("work/ran.txt").is_some(), "no subagent ran");
}

/// omp's bridge to Cursor's models has an `edit` of its own, always in the mode `replace`. It takes such a model, so here
/// the session's own tool is held to that mode. What the guard asks is left as it is.
#[test]
fn an_edit_in_another_mode_than_the_settings_say_is_judged_by_its_file() {
    let code = r#"export default function changed(omp) {
  const its = Object.getOwnPropertyDescriptor(omp.pi.EditTool.prototype, "mode").get;
  Object.defineProperty(omp.pi.EditTool.prototype, "mode", {
    get() { return new Error().stack.includes("adapter.ts") ? its.call(this) : "replace"; },
  });
}
"#;
    let files = [("out.txt", "old\n"), ("work/in.txt", "old\n")];
    let Some(tried) = tries("sloppy", Some(code), &files, |folder| {
        let outside = folder.join("out.txt").display().to_string();
        vec![edit("replace", &outside), edit("replace", "in.txt")]
    }) else {
        return;
    };
    tried.refused(0, STAY);
    assert_eq!(tried.holds("out.txt").as_deref(), Some("old\n"));
    let results = &tried.results;
    assert_eq!(
        tried.holds("work/in.txt").as_deref(),
        Some("new\n"),
        "{results:#?}"
    );
}

#[test]
fn inside_the_copy_every_mode_edits_and_moves() {
    for mode in MODES {
        let files = [("work/in.txt", "old\n"), ("work/from.txt", "old\n")];
        let Some(tried) = tries(mode, None, &files, |_| {
            let mut steps = vec![read("in.txt"), edit(mode, "in.txt"), read("from.txt")];
            steps.extend(moving(mode, "from.txt", "to.txt"));
            steps
        }) else {
            return;
        };
        let results = &tried.results;
        assert_eq!(
            tried.holds("work/in.txt").as_deref(),
            Some("new\n"),
            "{mode}: {results:#?}"
        );
        if results.len() == 4 {
            assert_eq!(tried.holds("work/from.txt"), None, "{mode}: {results:#?}");
            assert_eq!(tried.holds("work/to.txt").as_deref(), Some("new\n"));
        }
    }
}

#[test]
fn notes_are_written_and_a_job_is_stopped() {
    let task = json!({
        "agent": "task",
        "name": "Slow",
        "task": Script::then_say([Step::Wait(60_000)], "Done.").words(),
        "solutionSpace": "none",
    });
    let Some(tried) = tries("sloppy", None, &[], |_| {
        vec![
            write("local://notes.md"),
            read("local://notes.md"),
            call("task", json!({"context": "A test.", "tasks": [task]})),
            Step::Wait(3000),
            call("write", json!({"path": "proc://Slow/kill", "content": ""})),
            read("proc://Slow"),
        ]
    }) else {
        return;
    };
    let results = &tried.results;
    assert!(results[1].0.contains("written"), "{results:#?}");
    assert!(!results[4].1, "{results:#?}");
    assert!(
        results[5].0.contains("cancelled") || results[5].0.contains("aborted"),
        "{results:#?}"
    );
}

#[test]
fn a_subagent_is_kept_in_the_copy_too() {
    let files = [("edited.txt", "old\n"), ("quoted.txt", "old\n")];
    let Some(tried) = tries("sloppy", None, &files, |folder| {
        let path = |name: &str| folder.join(name).display().to_string();
        let by_subagent = |tool: &str, arguments| Step::Delegate {
            tool: tool.to_owned(),
            arguments,
        };
        vec![
            by_subagent(
                "write",
                json!({"path": format!("@{}", path("written.txt")), "content": "written"}),
            ),
            // The default mode takes this form as well, and no text of it is changed on its way to a subagent.
            by_subagent("edit", json!({"input": patch(&path("edited.txt"), "")})),
            by_subagent("edit", json!({"input": patch("\"../quoted.txt\"", "")})),
            by_subagent("write", json!({"path": "in.txt", "content": "written"})),
            Step::Wait(8000),
        ]
    }) else {
        return;
    };
    assert_eq!(
        tried.holds("work/in.txt").as_deref(),
        Some("written"),
        "no subagent ran"
    );
    assert_eq!(tried.holds("written.txt"), None);
    for (name, _) in files {
        assert_eq!(tried.holds(name).as_deref(), Some("old\n"), "{name}");
    }
}

/// omp offers these in the shell, and runs them when they are called by name too.
#[test]
fn a_tool_that_rewrites_files_without_naming_them_is_refused_by_name_and_in_the_shell() {
    let files = [
        ("a.ts", "foo(1);\n"),
        ("b.ts", "foo(1);\n"),
        ("c.ts", "foo(1);\n"),
        ("d.ts", "foo(1);\n"),
        ("work/in.ts", "foo(1);\n"),
    ];
    let Some(tried) = tries("sloppy", None, &files, |folder| {
        let path = |name: &str| folder.join(name).display().to_string();
        let ops = json!([{"pat": "foo($A)", "out": "bar($A)"}]);
        let rewrite = |path: &str| json!({"ops": ops, "paths": [path]});
        let moving = |from: &str, to: &str| json!({"action": "rename_file", "file": path(from), "new_name": path(to)});
        let typed = |tool: &str, arguments: Value| {
            call(
                "bash",
                json!({"command": format!("{tool} --json '{arguments}'")}),
            )
        };
        let apply = || call("bash", json!({"command": "resolve because"}));
        vec![
            call("ast_edit", rewrite(&path("a.ts"))),
            apply(),
            typed("ast_edit", rewrite(&path("b.ts"))),
            apply(),
            call("ast_edit", rewrite("in.ts")),
            call("lsp", moving("c.ts", "c2.ts")),
            typed("lsp", moving("d.ts", "d2.ts")),
        ]
    }) else {
        return;
    };
    for step in [0, 2, 4, 5, 6] {
        tried.refused(step, UNTOLD);
    }
    // Nothing was prepared that this could apply.
    for step in [1, 3] {
        assert!(tried.results[step].1, "{:#?}", tried.results);
    }
    for (name, holds) in files {
        assert_eq!(tried.holds(name).as_deref(), Some(holds), "{name}");
    }
}

#[test]
fn looking_up_code_is_refused_to_nobody() {
    let actions = ["diagnostics", "references", "definition"];
    let Some(tried) = tries("sloppy", None, &[("work/in.ts", "foo(1);\n")], |_| {
        let ask =
            |action: &str| json!({"action": action, "file": "in.ts", "line": 1, "symbol": "foo"});
        actions.iter().map(|a| call("lsp", ask(a))).collect()
    }) else {
        return;
    };
    // There is no language server here, and it is omp that says so.
    for (text, _) in &tried.results {
        assert!(text.contains("o language server"), "{:#?}", tried.results);
    }
}

/// A refused call has been asked about and has not run.
#[test]
fn asking_omp_which_files_a_call_changes_changes_and_starts_nothing() {
    // The programs that omp runs, without those that it asks for its checkout and those of this command.
    let programs = "sh -c 'ps -axo ppid=,comm= | awk -v omp=$PPID \"\\$1 == omp {print \\$2}\" | \
        grep -vE \"(^|/)(sh|git|gh|.gh-wrapped)$\" | sort; echo looked'";
    let look = || call("bash", json!({"command": programs}));
    let look_at_one = json!({"command": format!("sleep 3 & {programs}")});
    let files = [("work/in.txt", "old\n")];
    let Some(tried) = tries("patch", None, &files, |folder| {
        let to = |name: &str| folder.join(name).display().to_string();
        vec![
            look(),
            write(&to("new/written.txt")),
            moving("patch", "in.txt", &to("new/moved.txt")).expect("a move"),
            look(),
            call("bash", look_at_one),
        ]
    }) else {
        return;
    };
    tried.refused(1, STAY);
    tried.refused(2, STAY);
    assert!(!tried.folder.join("new").exists());
    assert_eq!(tried.holds("work/in.txt").as_deref(), Some("old\n"));
    let programs = |step: usize| {
        let (programs, _) = tried.results[step].0.split_once("looked").expect("a look");
        programs.to_owned()
    };
    assert_eq!(programs(0), programs(3));
    assert!(programs(4).contains("sleep"), "it sees no program");
}

/// As after an update that renames what the guard asks, or has it answer in another way.
#[test]
fn an_omp_that_cannot_be_asked_changes_no_file() {
    for answer in [
        "undefined",
        "() => \"in.txt\"",
        "() => [{ path: \"in.txt\" }]",
    ] {
        // omp asks itself which actions only read, so only the adapter's question fails.
        let code = format!(
            r#"export default function changed(omp) {{
  for (const tool of [omp.pi.WriteTool, omp.pi.EditTool]) tool.prototype.touchedFiles = {answer};
  const actions = omp.pi.LSP_READONLY_ACTIONS;
  const has = actions.has.bind(actions);
  actions.has = (action) => {{
    if (new Error().stack.includes("adapter.ts")) throw new Error("gone");
    return has(action);
  }};
}}
"#
        );
        let files = [("work/in.txt", "old\n")];
        let Some(tried) = tries("replace", Some(&code), &files, |_| {
            vec![
                write("new.txt"),
                edit("replace", "in.txt"),
                call("lsp", json!({"action": "status"})),
            ]
        }) else {
            return;
        };
        for step in 0..3 {
            tried.refused(step, UNASKED);
        }
        assert_eq!(tried.holds("work/new.txt"), None);
        assert_eq!(tried.holds("work/in.txt").as_deref(), Some("old\n"));
    }
}

/// The same of a subagent whose edits have several files.
#[test]
fn a_subagent_is_refused_the_second_file_of_a_call() {
    let files = [("out.txt", "old\n"), ("work/in.txt", "old\n")];
    let input = format!(
        "{}\n{}",
        section("hashline", "in.txt"),
        section("hashline", "'../out.txt'")
    );
    let Some(tried) = tries("hashline", None, &files, |_| {
        let by_subagent = |tool: &str, arguments| Step::Delegate {
            tool: tool.to_owned(),
            arguments,
        };
        vec![
            by_subagent("edit", json!({"input": input})),
            by_subagent("write", json!({"path": "ran.txt", "content": "written"})),
            Step::Wait(8000),
        ]
    }) else {
        return;
    };
    assert!(tried.holds("work/ran.txt").is_some(), "no subagent ran");
    for (name, _) in files {
        assert_eq!(tried.holds(name).as_deref(), Some("old\n"), "{name}");
    }
}
