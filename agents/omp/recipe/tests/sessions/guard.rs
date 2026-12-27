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
use std::path::{Path, PathBuf};

const STAY: &str = "Stay in your working copy.";
const CONFLICT: &str = "A `conflict://` address does not tell Hopper which file it changes.";
const UNNAMED: &str = "Hopper cannot tell which file this call changes.";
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
    let files = [("edited.txt", "old\n")];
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
    assert_eq!(tried.holds("edited.txt").as_deref(), Some("old\n"));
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
        let code = format!(
            "export default function theirs(omp) {{\n  for (const tool of [omp.pi.WriteTool, omp.pi.EditTool]) \
             tool.prototype.touchedFiles = {answer};\n}}\n"
        );
        let files = [("work/in.txt", "old\n")];
        let Some(tried) = tries("replace", Some(&code), &files, |_| {
            vec![write("new.txt"), edit("replace", "in.txt")]
        }) else {
            return;
        };
        tried.refused(0, UNASKED);
        tried.refused(1, UNASKED);
        assert_eq!(tried.holds("work/new.txt"), None);
        assert_eq!(tried.holds("work/in.txt").as_deref(), Some("old\n"));
    }
}
