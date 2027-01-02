//! The lines of remarks are read from a real repository.

use super::*;
use hopper_domain::outbox::{Draft, Remark, check};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A folder for one test, gone when the test is.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let n = MADE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("outbox-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).expect("a folder");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(folder: &Path, args: &[&str]) -> String {
    let done = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(folder)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("git runs");
    assert!(done.status.success(), "git {args:?}: {done:?}");
    String::from_utf8(done.stdout)
        .expect("text")
        .trim()
        .to_owned()
}

/// `line 1` to `line n`, one to a line.
fn numbered(n: u32) -> String {
    (1..=n).map(|at| format!("line {at}\n")).collect()
}

/// A repository whose main went on after a branch left it.
struct Repo {
    folder: Folder,
    /// Where main is now.
    main: String,
    /// The end of the branch.
    branch: String,
}

impl Repo {
    fn write(folder: &Path, name: &str, text: &str) {
        fs::write(folder.join(name), text).expect("write");
    }

    fn commit(folder: &Path) -> String {
        git(folder, &["add", "-A"]);
        git(folder, &["commit", "-q", "-m", "x"]);
        git(folder, &["rev-parse", "HEAD"])
    }

    /// On the branch, `code.txt` has a new line after line 2, its line 6 replaced and its lines 9 and 10 gone.
    /// `old.txt` moved to `new.txt` with its line 2 changed, and `large.txt` has its first line changed.
    fn new() -> Self {
        let folder = Folder::new();
        let dir = folder.0.as_path();
        git(dir, &["init", "-q", "-b", "main"]);
        Self::write(dir, "code.txt", &numbered(20));
        Self::write(dir, "old.txt", &numbered(8));
        Self::write(dir, "still.txt", &numbered(3));
        // Too large to be read as a whole.
        Self::write(dir, "large.txt", &numbered(60_000));
        Self::write(dir, "picture.bin", "a\0b");
        Self::commit(dir);
        git(dir, &["switch", "-q", "-c", "work"]);
        let code = numbered(20)
            .replace("line 2\n", "line 2\nadded\n")
            .replace("line 6\n", "six\n")
            .replace("line 9\nline 10\n", "");
        Self::write(dir, "code.txt", &code);
        git(dir, &["mv", "old.txt", "new.txt"]);
        Self::write(dir, "new.txt", &numbered(8).replace("line 2\n", "two\n"));
        let large = numbered(60_000).replacen("line 1\n", "one\n", 1);
        Self::write(dir, "large.txt", &large);
        Self::write(dir, "picture.bin", "a\0c");
        let branch = Self::commit(dir);
        git(dir, &["switch", "-q", "main"]);
        Self::write(dir, "still.txt", "main went on\n");
        let main = Self::commit(dir);
        Self {
            folder,
            main,
            branch,
        }
    }

    fn change(&self) -> Value {
        json!({"from": self.main, "to": self.branch})
    }

    /// What the filing of a text with these remarks makes of them, or the words of its refusal.
    fn file(&self, remarks: &[Value]) -> Result<Vec<Remark>, String> {
        let draft: Draft = serde_json::from_value(json!({
            "title": "Review of pull request 63",
            "to": "GitHub, pull request 63",
            "context": "A review.",
            "command": "true",
            "change": self.change(),
            "remarks": remarks,
        }))
        .expect("a draft");
        let wanted = draft.wanted().map_err(|refusal| refusal.message)?;
        let found = read_lines(&self.folder.0, &wanted).map_err(|no| match no {
            NoComparison::Refused(refusal) => refusal.message,
            NoComparison::Git(why) => panic!("git: {why}"),
        })?;
        let content = check(&draft, &found).map_err(|refusal| refusal.message)?;
        Ok(content.remarks)
    }

    fn code(&self, path: &str, side: &str, lines: &str) -> Result<Vec<String>, String> {
        let remarks = self.file(&[remark(path, side, lines)])?;
        Ok(remarks[0].code.clone())
    }
}

fn remark(path: &str, side: &str, lines: &str) -> Value {
    json!({"path": path, "side": side, "lines": lines, "text": "Why?"})
}

fn lines(code: &[&str]) -> Result<Vec<String>, String> {
    Ok(code.iter().map(|line| (*line).to_owned()).collect())
}

#[test]
fn a_remark_has_the_lines_of_its_side_with_their_signs() {
    let repo = Repo::new();
    let code = |side, at| repo.code("code.txt", side, at);
    assert_eq!(code("now", "3"), lines(&["+added"]));
    assert_eq!(code("now", "4"), lines(&[" line 3"]));
    assert_eq!(code("now", "2-4"), lines(&[" line 2", "+added", " line 3"]));
    assert_eq!(code("now", "7"), lines(&["+six"]));
    assert_eq!(code("before", "6"), lines(&["-line 6"]));
    assert_eq!(code("before", "9-10"), lines(&["-line 9", "-line 10"]));
}

#[test]
fn a_file_that_moved_is_read_by_the_name_that_it_has_now() {
    let repo = Repo::new();
    assert_eq!(repo.code("new.txt", "now", "2"), lines(&["+two"]));
    assert_eq!(repo.code("new.txt", "before", "2"), lines(&["-line 2"]));
    let refusal = repo.code("old.txt", "now", "2").unwrap_err();
    assert!(refusal.starts_with("remark 1: its `change` has no file with that `path`"));
}

#[test]
fn a_line_outside_the_diff_is_refused_with_the_lines_that_are_in_it() {
    let repo = Repo::new();
    let said = |path, side, at| {
        let refusal = repo.code(path, side, at).unwrap_err();
        let (start, rest) = refusal.split_once(". On that side it has ").expect("what");
        assert!(
            start.starts_with("remark 1: its `lines` are not in the diff"),
            "{refusal}"
        );
        rest.split_once('.').expect("more").0.to_owned()
    };
    // Three lines around each change, as a pull request has them: line 13 and later are not in it.
    assert_eq!(said("code.txt", "now", "13"), "of that file: 1-12");
    assert_eq!(said("code.txt", "before", "5"), "of that file: 6, 9-10");
    // Only main changed it since the branch left.
    assert_eq!(said("still.txt", "now", "1"), "no line of that file");
}

#[test]
fn a_file_too_large_to_be_read_whole_has_the_lines_of_its_diff_and_says_so_of_others() {
    let repo = Repo::new();
    assert_eq!(repo.code("large.txt", "now", "4"), lines(&[" line 4"]));
    for at in ["30000", "4-5"] {
        let refusal = repo.code("large.txt", "now", at).unwrap_err();
        assert!(
            refusal.starts_with("remark 1: its lines cannot be shown, since the file is too large"),
            "{refusal}"
        );
    }
}

#[test]
fn a_file_that_is_not_there_or_no_text_is_refused() {
    let repo = Repo::new();
    let refusal = repo.code("none.txt", "now", "1").unwrap_err();
    assert!(refusal.starts_with("remark 1: its `change` has no file with that `path`"));
    let refusal = repo.code("picture.bin", "now", "1").unwrap_err();
    assert!(refusal.starts_with("remark 1: its lines cannot be shown"));
}

#[test]
fn a_commit_that_is_not_there_has_to_be_fetched() {
    let repo = Repo::new();
    let mut other = remark("code.txt", "now", "3");
    other["change"] = json!({"to": "0123456789abcdef0123456789abcdef01234567"});
    let refusal = repo
        .file(&[remark("code.txt", "now", "3"), other])
        .unwrap_err();
    assert!(
        refusal.starts_with("remark 2: `to` in `change` names no commit"),
        "{refusal}"
    );
    assert!(refusal.contains("fetch it first"), "{refusal}");
}

#[test]
fn each_remark_is_read_from_its_own_commit_and_not_from_the_working_copy() {
    let repo = Repo::new();
    let dir = repo.folder.0.as_path();
    git(dir, &["switch", "-q", "work"]);
    let code = fs::read_to_string(dir.join("code.txt")).expect("read");
    Repo::write(dir, "code.txt", &code.replace("added", "added later"));
    let later = Repo::commit(dir);
    Repo::write(dir, "code.txt", "in no commit\n");
    // An answer to a comment of an earlier round, at the commit that it was made on.
    let mut answer = remark("code.txt", "now", "3");
    answer["answers"] = json!({"id": "T_1", "who": "Nora", "text": "Why this?"});
    let mut newest = remark("code.txt", "now", "3");
    newest["change"] = json!({"from": repo.main, "to": later});
    let remarks = repo.file(&[answer, newest]).expect("both are there");
    assert_eq!(remarks[0].code, ["+added"]);
    assert_eq!(remarks[0].commit, repo.branch);
    assert_eq!(remarks[1].code, ["+added later"]);
    assert_eq!(remarks[1].commit, later);
}

/// All checkouts of a repository share what `git replace` sets, so any agent in one could set it.
#[test]
fn a_replaced_commit_is_read_as_the_commit_that_was_named() {
    let repo = Repo::new();
    let dir = repo.folder.0.as_path();
    git(dir, &["switch", "-q", "-c", "forged", "work~1"]);
    let code = numbered(20).replace("line 2\n", "line 2\nforged harmless line\n");
    Repo::write(dir, "code.txt", &code);
    let forged = Repo::commit(dir);
    git(dir, &["replace", &repo.branch, &forged]);

    let remarks = repo.file(&[remark("code.txt", "now", "3")]).expect("there");
    assert_eq!(remarks[0].code, ["+added"]);
    assert_eq!(remarks[0].commit, repo.branch);
}

#[test]
fn a_path_that_git_takes_for_a_pattern_is_the_name_of_a_file() {
    let repo = Repo::new();
    for path in [":!code.txt", ":(glob)*", ":/", "*.txt"] {
        let refusal = repo.code(path, "now", "1").unwrap_err();
        assert!(
            refusal.starts_with("remark 1: its `change` has no file with that `path`"),
            "{path}: {refusal}"
        );
    }
}
