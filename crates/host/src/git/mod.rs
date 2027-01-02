//! git working copies: one per job and one per floor, cut from the freshly fetched default branch, and never removed
//! before what was not committed is saved.

mod branches;
mod changes;
mod compare;
mod copy;
mod fetch;
mod find;
mod floor;
mod leftovers;
mod locks;
mod moved;
mod record;
mod remove;
mod subagents;
#[cfg(test)]
mod test_support;
mod trees;

pub use branches::{Standing, delete_branch, standing};
pub use changes::changes;
pub use compare::{Ends, ends};
pub use copy::{Setup, WorkingCopy, make_copy, subfolder_of};
pub use fetch::has_remote;
pub use find::find_repository;
pub use floor::{
    FloorFolder, FloorSetup, floor_checkout, floor_folder, refresh_floor_folder,
    remove_floor_folder,
};
pub use leftovers::{
    Cleared, Present, clear_branch, clear_worktree, forget_kept, present, renamed,
};
pub use moved::{Found, recognise, reconnect};
pub(crate) use record::without_recording;
pub use record::{Recording, record, recording_env, take_records};
pub use remove::{PATCH_DAYS, Removed, close_copy, remove_copy};
pub use subagents::Subagents;
pub use trees::{base_commit, capture_tree, changed_paths, put_back};

use crate::Random;
use crate::run::{CommandOutput, CommandRunner, RunOptions};
use hopper_domain::printable_line;
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// For a git command that talks to the remote.
const NETWORK_TIMEOUT: Duration = Duration::from_secs(120);
/// For the question whether the remote is there at all, after it could not be fetched from.
const ANSWERS_WITHIN: Duration = Duration::from_secs(10);
/// For a git command that reads or writes a whole working tree.
const TREE_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitError {
    pub message: String,
}

impl GitError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl std::fmt::Display for GitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for GitError {}

/// A repository on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    /// Its main checkout, where the person works. Hopper never changes a file in it.
    pub main: PathBuf,
    /// The name its working copies are filed under.
    pub label: String,
}

/// Where new checkouts go and what is in them. Without either, they are beside the saved patches and have every file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checkout {
    pub folder: Option<PathBuf>,
    /// Folders of the repository, by their path in it. A checkout then has these, the folder that the work is in, and
    /// the files directly in each folder above them.
    pub only: Option<Vec<String>>,
}

/// What a git operation needs from around it. The caller reads the environment and the clock.
pub struct Context<'a> {
    pub runner: &'a dyn CommandRunner,
    pub random: &'a dyn Random,
    /// Waits before a remote that gave no answer is asked again.
    pub pause: &'a (dyn Fn(Duration) + Sync),
    /// Measures how long that has gone on.
    pub clock: &'a (dyn Fn() -> Instant + Sync),
    pub now: SystemTime,
    /// The folder that holds every working copy and saved patch, one folder per repository label.
    pub copies: PathBuf,
    /// What the person set about the checkouts that are made now.
    pub checkout: Checkout,
    /// The person's own `GIT_SSH_COMMAND`, if they set one.
    pub ssh_command: Option<String>,
}

impl Context<'_> {
    /// Where a repository's patches are, whatever is set.
    fn folder_for(&self, repository: &Repository) -> PathBuf {
        self.copies.join(folder_name(&repository.label))
    }

    fn checkouts_for(&self, repository: &Repository) -> PathBuf {
        let set = self.checkout.folder.clone();
        set.unwrap_or_else(|| self.folder_for(repository))
    }
}

const INDEX_WAIT: Duration = Duration::from_secs(10);
const INDEX_LOOK: Duration = Duration::from_millis(250);

struct Git<'a> {
    ctx: &'a Context<'a>,
    dir: &'a Path,
}

impl Git<'_> {
    fn run(&self, args: &[&str]) -> CommandOutput {
        self.exec(args, None, &[])
    }

    fn timed(&self, args: &[&str], timeout: Duration) -> CommandOutput {
        self.exec(args, Some(timeout), &[])
    }

    /// Waits for whoever writes the index, such as the git of a Hopper that was killed, which goes on without it. The
    /// lock of a git that was killed itself never goes, so this ends anyway, and then git says what is in the way.
    fn wait_for_index(&self) {
        let lock = self.run(&["rev-parse", "--git-path", "index.lock"]);
        if lock.code != 0 {
            return;
        }
        let lock = self.dir.join(lock.stdout.trim());
        for _ in 0..INDEX_WAIT.as_millis() / INDEX_LOOK.as_millis() {
            if !lock.exists() {
                return;
            }
            (self.ctx.pause)(INDEX_LOOK);
        }
    }

    fn exec(
        &self,
        args: &[&str],
        timeout: Option<Duration>,
        extra_env: &[(&str, String)],
    ) -> CommandOutput {
        git_exec(self.ctx.runner, self.dir, args, timeout, extra_env)
    }
}

fn git_exec(
    runner: &dyn CommandRunner,
    dir: &Path,
    args: &[&str],
    timeout: Option<Duration>,
    extra_env: &[(&str, String)],
) -> CommandOutput {
    let dir = dir.to_string_lossy();
    let mut full = vec!["-C", dir.as_ref()];
    full.extend_from_slice(args);
    // The code reads git's messages, so they must be in English.
    let mut env = vec![("LC_ALL", "C".to_owned())];
    env.extend_from_slice(extra_env);
    let options = RunOptions {
        env: &env,
        timeout,
        ..Default::default()
    };
    runner.run("git", &full, options)
}

/// The line of git's output that says what went wrong, short enough for a message.
fn first_line(text: &str) -> String {
    let lines: Vec<&str> = text.trim().lines().collect();
    let chosen = lines
        .iter()
        .find(|line| line.starts_with("fatal:") || line.starts_with("error:"))
        .or(lines.first())
        .copied()
        .unwrap_or_default();
    printable_line(chosen).chars().take(200).collect()
}

fn real(target: &Path) -> PathBuf {
    fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf())
}

/// A label as one safe folder name.
fn folder_name(label: &str) -> String {
    let mut name = String::with_capacity(label.len());
    for c in label.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            name.push(c);
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }
    match name.trim_start_matches(['.', '-']) {
        "" => "repository".to_owned(),
        trimmed => trimmed.to_owned(),
    }
}

/// Makes a folder that only this user can open, with its parents.
fn private_dir(dir: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

/// The error's own name. The system's full text varies between machines and can hold a path.
fn io_error_code(err: &io::Error) -> String {
    let Some(code) = err.raw_os_error() else {
        return format!("{:?}", err.kind());
    };
    let name = match code {
        libc::EACCES => "EACCES",
        libc::EEXIST => "EEXIST",
        libc::ELOOP => "ELOOP",
        libc::ENAMETOOLONG => "ENAMETOOLONG",
        libc::ENOENT => "ENOENT",
        libc::ENOSPC => "ENOSPC",
        libc::ENOTDIR => "ENOTDIR",
        libc::EPERM => "EPERM",
        libc::EROFS => "EROFS",
        other => return format!("errno {other}"),
    };
    name.to_owned()
}
