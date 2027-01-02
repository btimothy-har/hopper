//! A working copy's files as a git tree: captured, compared and put back.

use super::{GitError, TREE_TIMEOUT, first_line, git_exec, io_error_code, private_dir};
use crate::run::{CommandOutput, CommandRunner, RunOptions};
use crate::{Random, SystemRandom};
use hopper_domain::printable_line;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(super) struct TempDir(pub(super) PathBuf);

impl TempDir {
    pub(super) fn new() -> Result<Self, GitError> {
        let name = format!(
            "hopper-tree-{}-{:016x}",
            std::process::id(),
            SystemRandom.bits()
        );
        let path = std::env::temp_dir().join(name);
        private_dir(&path)
            .map_err(|e| GitError::new(format!("create temp dir: {}", io_error_code(&e))))?;
        Ok(Self(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Settings of the person's own that would run a program or write a second index file.
pub(super) const PLAIN: &[&str] = &[
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.splitIndex=false",
    "-c",
    "core.fsmonitor=false",
];

/// What a read of commits gets besides [`PLAIN`], so that it gives what they hold, whatever is set in the repository.
/// All working copies of a repository share its settings, so any agent in one can change them.
const AS_COMMITTED: &[&str] = &[
    // `git replace` gives another object in the place of the one that is asked for.
    "--no-replace-objects",
    // A path is the name of a file, also one such as `:!x`.
    "--literal-pathspecs",
    // It says which tree and which parents a commit has, and git does not check that against the commit.
    "-c",
    "core.commitGraph=false",
    // It says where each object is, and git does not check that what is there is the one.
    "-c",
    "core.multiPackIndex=false",
    // [`read_exec`] names an empty grafts file, and git would remark on that each time.
    "-c",
    "advice.graftFileDeprecated=false",
];

/// Runs git for a read of commits. `input` is a file that it reads from.
pub(super) fn read_exec(
    runner: &dyn CommandRunner,
    dir: &Path,
    args: &[&str],
    input: Option<&Path>,
) -> CommandOutput {
    let dir = dir.to_string_lossy();
    let args = [&["-C", dir.as_ref()], AS_COMMITTED, PLAIN, args].concat();
    let env = [
        ("LC_ALL", "C".to_owned()),
        // A grafts file gives a commit other parents.
        ("GIT_GRAFT_FILE", "/dev/null".to_owned()),
        // It would change how many lines are around a change.
        ("GIT_DIFF_OPTS", String::new()),
    ];
    let options = RunOptions {
        env: &env,
        timeout: Some(TREE_TIMEOUT),
        stdin_file: input,
        ..Default::default()
    };
    runner.run("git", &args, options)
}

/// [`read_exec`], and what it printed.
pub(super) fn read_ok(
    runner: &dyn CommandRunner,
    dir: &Path,
    args: &[&str],
    input: Option<&Path>,
) -> Result<String, GitError> {
    said(read_exec(runner, dir, args, input), "git")
}

fn said(out: CommandOutput, what: &str) -> Result<String, GitError> {
    if out.code == 0 {
        return Ok(out.stdout);
    }
    let detail = first_line(&out.stderr);
    Err(GitError::new(if detail.is_empty() {
        format!("{what} failed (exit {})", out.code)
    } else {
        detail
    }))
}

/// Runs git in `dir` and gives what it printed.
pub(super) fn git_ok(
    runner: &dyn CommandRunner,
    dir: &Path,
    args: &[&str],
    timeout: Option<Duration>,
    env: &[(&str, String)],
) -> Result<String, GitError> {
    let out = git_exec(runner, dir, args, timeout, env);
    said(out, &format!("git {}", args[0]))
}

/// Runs git with an index of our own, which `idx_env` names.
fn with_index(
    runner: &dyn CommandRunner,
    dir: &Path,
    idx_env: &[(&str, String)],
    args: &[&str],
) -> Result<String, GitError> {
    let args = [PLAIN, args].concat();
    git_ok(runner, dir, &args, Some(TREE_TIMEOUT), idx_env)
}

/// A repository inside the worktree, such as a submodule, with files that are not committed. `idx_env` names an index
/// that has every file of the worktree.
fn edited_inside(
    worktree: &Path,
    idx_env: &[(&str, String)],
    runner: &dyn CommandRunner,
) -> Result<Option<String>, GitError> {
    let args = [
        // Writes nothing, neither here nor in the repositories inside.
        "--no-optional-locks",
        "status",
        "--porcelain=v2",
        "-z",
        "--no-renames",
        "--untracked-files=normal",
        "--ignore-submodules=none",
    ];
    let status = with_index(runner, worktree, idx_env, &args)?;
    // `1 XY sub mH mI mW hH hI path`, where `sub` is `S<c><m><u>` for a repository: another commit, changed files, new
    // files, with a dot for each that is not so.
    Ok(status.split('\0').find_map(|entry| {
        let mut fields = entry.strip_prefix("1 ")?.splitn(8, ' ');
        let sub = fields.nth(1)?;
        (sub.starts_with('S') && sub.contains(['M', 'U']))
            .then(|| fields.nth(5).unwrap_or_default().to_owned())
    }))
}

fn write_worktree_tree(
    worktree: &Path,
    tmp_dir: &Path,
    runner: &dyn CommandRunner,
) -> Result<String, GitError> {
    let idx_rel = git_ok(
        runner,
        worktree,
        &["rev-parse", "--git-path", "index"],
        None,
        &[],
    )?
    .trim()
    .to_string();
    let real_index = worktree.join(idx_rel);

    let tmp_index = tmp_dir.join("index");
    if real_index.is_file() {
        fs::copy(&real_index, &tmp_index)
            .map_err(|e| GitError::new(format!("copy index: {}", io_error_code(&e))))?;
        if let Ok(mtime) = fs::metadata(&real_index).and_then(|m| m.modified())
            && let Ok(f) = fs::File::options().write(true).open(&tmp_index)
        {
            let _ = f.set_modified(mtime);
        }
    }
    let idx_env = [("GIT_INDEX_FILE", tmp_index.to_string_lossy().into_owned())];
    with_index(runner, worktree, &idx_env, &["add", "--sparse", "-A"])?;
    if let Some(inside) = edited_inside(worktree, &idx_env, runner)? {
        return Err(GitError::new(format!(
            "the repository in {} inside it has changes that are not committed, which no check would see: commit them \
             there first",
            printable_line(&inside)
        )));
    }
    let tree = with_index(runner, worktree, &idx_env, &["write-tree"])?;
    Ok(tree.trim().to_string())
}

/// Captures `worktree`'s working files (tracked changes and untracked non-ignored files) as an
/// unreachable git tree OID without running `git diff` or modifying `HEAD`, the real index, or
/// working files. Compare two tree OIDs for an exact files-unchanged check.
///
/// `git gc` can prune the tree after its grace period.
///
/// A nested git repository or submodule counts as the commit it is at, so one with changes that are
/// not committed there is an error.
pub fn capture_tree(worktree: &Path, runner: &dyn CommandRunner) -> Result<String, GitError> {
    let tmp = TempDir::new()?;
    write_worktree_tree(worktree, &tmp.0, runner)
}

/// Makes `worktree`'s files what they were when [`capture_tree`] gave `tree`. Ignored files, `HEAD`
/// and the real index stay as they are.
pub fn put_back(worktree: &Path, tree: &str, runner: &dyn CommandRunner) -> Result<(), GitError> {
    let tmp = TempDir::new()?;
    let idx_env = [(
        "GIT_INDEX_FILE",
        tmp.0.join("index").to_string_lossy().into_owned(),
    )];
    // More than once, since files may come to light when the list of ignored ones is as it was.
    for _ in 0..3 {
        if write_worktree_tree(worktree, &tmp.0, runner)? == tree {
            return Ok(());
        }
        // In a checkout of only some folders, git would otherwise take away the files outside them that it puts back.
        // The index still says which files were never there.
        let args = ["read-tree", "--reset", "-u", "--no-sparse-checkout", tree];
        with_index(runner, worktree, &idx_env, &args)?;
    }
    Err(GitError::new(
        "the files could not be put back as they were",
    ))
}

/// The commit that a copy's work is measured from: the merge base of `HEAD` and `base_ref`.
pub fn base_commit(
    worktree: &Path,
    base_ref: &str,
    runner: &dyn CommandRunner,
) -> Result<String, GitError> {
    let args = ["merge-base", "HEAD", base_ref];
    Ok(read_ok(runner, worktree, &args, None)?.trim().to_string())
}

/// Names the files that differ between two trees; a renamed file is named by both its names.
pub fn changed_paths(
    worktree: &Path,
    from_tree: &str,
    to_tree: &str,
    runner: &dyn CommandRunner,
) -> Result<Vec<String>, GitError> {
    let out = git_ok(
        runner,
        worktree,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-relative",
            "--ignore-submodules=none",
            from_tree,
            to_tree,
        ],
        Some(TREE_TIMEOUT),
        &[],
    )?;
    Ok(out
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
#[path = "trees_tests.rs"]
mod tests;
