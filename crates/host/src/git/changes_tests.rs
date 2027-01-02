use super::*;
use crate::git::test_support::{SandboxRunner, run_git as git};
use crate::git::{base_commit, capture_tree};
use crate::run::{CommandOutput, RunOptions};
use hopper_domain::walkthroughs::fit;
use std::path::PathBuf;

struct Work {
    _root: TempDir,
    dir: PathBuf,
}

const TEN: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n";

impl Work {
    fn new(files: &[(&str, &[u8])]) -> Self {
        let root = TempDir::new().unwrap();
        let dir = root.0.join("repo");
        fs::create_dir(&dir).unwrap();
        git(&dir, &["init", "-q", "-b", "main"]);
        let work = Self { _root: root, dir };
        for (path, content) in files {
            work.write(path, content);
        }
        work.commit();
        git(&work.dir, &["switch", "-q", "-c", "work"]);
        work
    }

    fn write(&self, path: &str, content: &[u8]) {
        let path = self.dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn commit(&self) {
        git(&self.dir, &["add", "-A"]);
        git(&self.dir, &["commit", "-q", "-m", "x"]);
    }

    fn diff(&self, shown: &[&str]) -> Vec<FileChange> {
        self.diff_by(&SandboxRunner, shown)
    }

    fn diff_by(&self, runner: &dyn CommandRunner, shown: &[&str]) -> Vec<FileChange> {
        let from = base_commit(&self.dir, "refs/heads/main", runner).unwrap();
        let to = capture_tree(&self.dir, runner).unwrap();
        let shown = shown.iter().map(|path| (*path).to_owned()).collect();
        let found = changes(&self.dir, (&from, &to), &shown, runner).unwrap();
        for file in &found {
            assert!(file.is_sound(), "{file:?}");
        }
        found
    }
}

/// A file in short: its kind, its counts, and each part with its numbers and lines.
fn short(file: &FileChange) -> String {
    let was = file.was.as_ref().map(|was| format!(" from {was}"));
    let cut = file.cut.map(|cut| format!(" ({})", cut.as_str()));
    let parts = file.parts.iter().map(|part| {
        let lines = part.lines.join("|");
        format!(" {},{}:{lines}", part.before, part.now)
    });
    format!(
        "{} {}{} +{} -{}{}{}",
        file.kind.as_str(),
        file.path,
        was.unwrap_or_default(),
        file.added,
        file.removed,
        cut.unwrap_or_default(),
        parts.collect::<String>()
    )
}

/// The person's own settings and environment, as they may be.
struct Hostile;
impl CommandRunner for Hostile {
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        let mut env = vec![("GIT_DIFF_OPTS", "-U1".to_owned())];
        env.extend_from_slice(options.env);
        let env = &env;
        SandboxRunner.run(program, args, RunOptions { env, ..options })
    }
}

#[test]
fn every_kind_of_change_is_read_whatever_the_settings() {
    let long = "a\nb\nc\nd\ne\nf\ng\nh\n";
    let work = Work::new(&[
        ("changed.txt", TEN.as_bytes()),
        ("gone.txt", b"bye\nnow\n"),
        ("old name.txt", long.as_bytes()),
        ("only moved.txt", b"one\ntwo\nthree\n"),
        ("same.txt", b"s\n\nt"),
        ("picture.bin", b"\0\x01"),
        ("kind.txt", b"text\n"),
        ("run.sh", b"go\n"),
        ("blank.txt", b"x\n\ny\n"),
    ]);
    work.write("changed.txt", TEN.replace("1\n2\n", "1\ntwo\n").as_bytes());
    work.write("sub/committed \"new\".txt", b"n\n");
    work.commit();

    // None of this is committed.
    work.write("blank.txt", b"x\n\n-- y\n");
    work.write("ends.txt", b"no line break");
    work.write("empty.txt", b"");
    work.write("caf\u{e9}.txt", b"caf\xe9\n");
    work.write("picture.bin", b"\0\x02\x03");
    fs::remove_file(work.dir.join("gone.txt")).unwrap();
    fs::remove_file(work.dir.join("old name.txt")).unwrap();
    work.write("new name.txt", long.replace("h\n", "H\n").as_bytes());
    fs::rename(work.dir.join("only moved.txt"), work.dir.join("moved.txt")).unwrap();
    fs::remove_file(work.dir.join("kind.txt")).unwrap();
    std::os::unix::fs::symlink("run.sh", work.dir.join("kind.txt")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(work.dir.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();

    let wanted = [
        "changed blank.txt +1 -1 1,1: x| |-y|+-- y",
        "new caf\u{e9}.txt +1 -0 1,1:+caf\u{fffd}",
        "changed changed.txt +1 -1 1,1: 1|-2|+two| 3| 4| 5| 6| 7| 8| 9| 10| 11| 12",
        "new empty.txt +0 -0",
        "new ends.txt +1 -0 1,1:+no line break",
        "removed gone.txt +0 -2 1,1:-bye|-now",
        "changed kind.txt +1 -1 1,1:-text|+run.sh",
        "changed moved.txt from only moved.txt +0 -0 1,1: one| two| three",
        "changed new name.txt from old name.txt +1 -1 1,1: a| b| c| d| e| f| g|-h|+H",
        "changed picture.bin +0 -0 (binary)",
        "changed run.sh +0 -0 1,1: go",
        "new sub/committed \"new\".txt +1 -0 1,1:+n",
        "unchanged same.txt +0 -0 1,1: s| | t",
    ];
    let shown = ["same.txt", "changed.txt", "sub", "not there.txt"];
    let read = |files: Vec<FileChange>| files.iter().map(short).collect::<Vec<_>>();
    assert_eq!(read(work.diff(&shown)), wanted);

    for (name, value) in [
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.context", "1"),
        ("diff.interHunkContext", "5"),
        ("diff.suppressBlankEmpty", "true"),
        ("diff.renames", "false"),
        ("diff.external", "false"),
        ("diff.submodule", "log"),
        ("diff.wordRegex", "."),
        ("color.ui", "always"),
        ("core.quotePath", "true"),
    ] {
        git(&work.dir, &["config", name, value]);
    }
    assert_eq!(read(work.diff_by(&Hostile, &shown)), wanted);
}

#[test]
fn a_repository_inside_is_shown_by_its_commits() {
    let work = Work::new(&[("a.txt", b"a\n")]);
    let inside = work.dir.join("inside");
    fs::create_dir(&inside).unwrap();
    git(&inside, &["init", "-q", "-b", "main"]);
    fs::write(inside.join("b.txt"), "b\n").unwrap();
    git(&inside, &["add", "-A"]);
    git(&inside, &["commit", "-q", "-m", "x"]);
    let commit = git(&inside, &["rev-parse", "HEAD"]);
    let found: Vec<String> = work.diff(&[]).iter().map(short).collect();
    let line = format!("new inside +1 -0 1,1:+Subproject commit {commit}");
    assert_eq!(found, [line]);
}

#[test]
fn what_is_too_large_is_listed_and_says_so() {
    let line = "x".repeat(99) + "\n";
    let large = line.repeat(6_000);
    let work = Work::new(&[
        ("large.txt", large.as_bytes()),
        ("huge.txt", line.repeat(90_000).as_bytes()),
        ("still.txt", large.as_bytes()),
    ]);
    work.write("large.txt", large.replacen('x', "y", 1).as_bytes());
    work.write("huge.txt", (line.repeat(90_000) + "end\n").as_bytes());
    let new = "n".repeat(99) + "\n";
    work.write("new.txt", new.repeat(7_000).as_bytes());
    work.write("small.txt", b"s\n");

    let found = work.diff(&["still.txt"]);
    let found = fit(found, |path| path == "still.txt");
    let told: Vec<_> = found
        .iter()
        .map(|file| (file.path.as_str(), file.cut, file.added, file.parts.len()))
        .collect();
    let (parts, too_large) = (Some(Cut::Parts), Some(Cut::TooLarge));
    let wanted = [
        ("huge.txt", too_large, 1, 0),
        ("large.txt", parts, 1, 1),
        ("new.txt", too_large, 7_000, 0),
        ("small.txt", None, 1, 1),
        ("still.txt", parts, 0, 0),
    ];
    assert_eq!(told, wanted);
    assert_eq!(found[1].parts[0].lines.len(), 5);
    assert!(found.iter().all(FileChange::is_sound));
}

#[test]
fn many_files_leave_room_for_those_that_a_stop_shows() {
    let line = "x".repeat(99) + "\n";
    let text = line.repeat(4_000);
    let names: Vec<String> = (0..30).map(|n| format!("{n:02}.txt")).collect();
    let files: Vec<(&str, &[u8])> = names
        .iter()
        .map(|name| (name.as_str(), text.as_bytes()))
        .collect();
    let work = Work::new(&files);
    for name in &names {
        work.write(name, (text.clone() + "end\n").as_bytes());
    }
    let found = fit(work.diff(&["29.txt"]), |path| path == "29.txt");
    let whole = |file: &&FileChange| file.cut.is_none();
    assert!(found[29].cut.is_none());
    assert!(found.iter().filter(whole).count() < 12);
    // No one of them goes without its change.
    assert!(
        found
            .iter()
            .all(|file| file.added == 1 && !file.parts.is_empty())
    );
}

#[test]
fn a_tree_without_changes_has_only_what_is_shown() {
    let work = Work::new(&[("a.txt", b"a\n"), ("b.txt", b"b\n")]);
    assert!(work.diff(&[]).is_empty());
    let found: Vec<String> = work.diff(&["b.txt"]).iter().map(short).collect();
    assert_eq!(found, ["unchanged b.txt +0 -0 1,1: b"]);
}
