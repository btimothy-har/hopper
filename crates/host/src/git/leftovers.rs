//! Clears away branches and worktrees that nobody touched for a while. The caller decides which of them were made by
//! Hopper or its agents. What git and the files say decides whether they are really unused.

use super::branches::{ask, delete_branch, tip_of};
use super::copy::BRANCH_PREFIX;
use super::fetch::{known_start_point, remote_of};
use super::locks::with_worktree_lock;
use super::{
    Context, Git, GitError, Repository, TREE_TIMEOUT, WorkingCopy, first_line, real, remove_copy,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A worktree's own `.git` file is written when the worktree is made, moments before that is recorded.
const SLACK: Duration = Duration::from_secs(60);

/// The local branches and linked worktrees of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Present {
    branches: BTreeSet<String>,
    worktrees: Vec<Tree>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Tree {
    path: PathBuf,
    is_locked: bool,
}

impl Present {
    pub fn has_branch(&self, name: &str) -> bool {
        self.branches.contains(name)
    }

    /// Whether the worktree that was made there at that time is still there. Another in its place, or one that was
    /// moved, belongs to whoever did that.
    pub fn has_worktree(&self, path: &Path, made: SystemTime) -> bool {
        if !self.worktrees.iter().any(|tree| tree.path == path) {
            return false;
        }
        match fs::metadata(path.join(".git")).and_then(|meta| meta.modified()) {
            Ok(written) => written <= made + SLACK,
            // Its folder is gone, and git does not know that yet.
            Err(_) => true,
        }
    }

    /// Whether git has a worktree at this real path.
    pub(super) fn has_path(&self, path: &Path) -> bool {
        self.worktrees.iter().any(|tree| tree.path == path)
    }

    /// The worktree whose folder has this name.
    pub(super) fn named(&self, name: &str) -> Option<PathBuf> {
        let mut paths = self.worktrees.iter().map(|tree| &tree.path);
        paths
            .find(|path| path.ends_with(name) && path.is_dir())
            .cloned()
    }

    fn inside(&self, path: &Path) -> Option<&Path> {
        self.all_inside(path).next()
    }

    pub(super) fn all_inside(&self, path: &Path) -> impl Iterator<Item = &Path> {
        let others = self.worktrees.iter().map(|tree| tree.path.as_path());
        others.filter(move |other| *other != path && other.starts_with(path) && other.exists())
    }
}

/// Another worktree in this one's folder, which would be lost with it. git says nothing about that when it is ignored.
pub(super) fn worktree_inside(
    ctx: &Context<'_>,
    repository: &Repository,
    path: &Path,
) -> Result<Option<PathBuf>, GitError> {
    let present = present(ctx, repository)?;
    Ok(present.inside(&real(path)).map(Path::to_owned))
}

pub fn present(ctx: &Context<'_>, repository: &Repository) -> Result<Present, GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let branches = ask(&git, &["for-each-ref", "--format=%(refname)", "refs/heads"])?;
    let short = |name: &str| name.strip_prefix("refs/heads/").map(str::to_owned);
    let listed = ask(&git, &["worktree", "list", "--porcelain", "-z"])?;
    let mut worktrees: Vec<Tree> = Vec::new();
    for line in listed.split('\0') {
        if let Some(path) = line.strip_prefix("worktree ") {
            worktrees.push(Tree {
                path: real(Path::new(path)),
                is_locked: false,
            });
        } else if (line == "locked" || line.starts_with("locked "))
            && let Some(tree) = worktrees.last_mut()
        {
            tree.is_locked = true;
        }
    }
    // git lists the main checkout first.
    worktrees.drain(..worktrees.len().min(1));
    Ok(Present {
        branches: branches.lines().filter_map(short).collect(),
        worktrees,
    })
}

/// What became of something that nobody seemed to need any more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cleared {
    /// Somebody uses it in a way that no hook tells of, and did so last at this time.
    Used(SystemTime),
    /// It is checked out, locked or the default branch, or it holds another worktree.
    InUse,
    /// The branch is gone, and this ref keeps its last commit.
    Branch { kept: String },
    /// The worktree is gone. Commits that it had on no branch have this one now.
    Worktree { branch: Option<String> },
}

/// Deletes a branch, unless somebody committed to it or moved it after `since`.
pub fn clear_branch(
    ctx: &Context<'_>,
    repository: &Repository,
    branch: &str,
    since: SystemTime,
) -> Result<Cleared, GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let Some(tip) = tip_of(&git, branch)? else {
        return Err(GitError::new(format!("there is no branch {branch}")));
    };
    let name = format!("refs/heads/{branch}");
    let checked_out = ask(&git, &["for-each-ref", "--format=%(worktreepath)", &name])?;
    let default = known_start_point(ctx, repository)?;
    let remote = remote_of(ctx, repository)?;
    let is_default =
        default == name || remote.is_some_and(|remote| default == remote.tracked(branch));
    if is_default || !checked_out.is_empty() {
        return Ok(Cleared::InUse);
    }
    let committed = ask(&git, &["log", "-1", "--format=%ct", &tip])?;
    // The person's own commits and resets are in here too. A branch may have no such log.
    let moved = git.run(&["log", "-g", "-1", "--date=unix", "--format=%gd", &name]);
    let moved = moved.stdout.trim().rsplit_once("@{").map(|(_, at)| at);
    let last = [
        Some(committed.as_str()),
        moved.and_then(|at| at.strip_suffix('}')),
    ]
    .into_iter()
    .flatten()
    .filter_map(|at| at.parse().ok())
    .max()
    .map(|at| UNIX_EPOCH + Duration::from_secs(at));
    if let Some(last) = last.filter(|last| *last > since) {
        return Ok(Cleared::Used(last));
    }
    delete_branch(ctx, repository, branch, &tip).map(|kept| Cleared::Branch { kept })
}

/// Removes a worktree and saves what was not committed, as [`remove_copy`] does, unless a file in it changed after
/// `since`.
pub fn clear_worktree(
    ctx: &Context<'_>,
    repository: &Repository,
    path: &Path,
    since: SystemTime,
) -> Result<Cleared, GitError> {
    let present = present(ctx, repository)?;
    let Some(tree) = present.worktrees.iter().find(|tree| tree.path == path) else {
        return Err(GitError::new(format!(
            "there is no worktree {}",
            path.display()
        )));
    };
    if tree.is_locked {
        return Ok(Cleared::InUse);
    }
    if !path.exists() {
        return forget(ctx, repository, path);
    }
    if let Some(last) = changed_after(path, since) {
        return Ok(Cleared::Used(last));
    }
    if present.inside(path).is_some() {
        return Ok(Cleared::InUse);
    }
    let copy = WorkingCopy {
        path: path.to_owned(),
        // Commits that nothing else holds get a branch whose name starts with this.
        branch: format!("{BRANCH_PREFIX}worktree"),
        base: String::new(),
        subfolder: None,
    };
    let removed = remove_copy(ctx, repository, &copy);
    if removed.kept {
        return Err(GitError::new(removed.line));
    }
    Ok(Cleared::Worktree {
        branch: removed.new_branch,
    })
}

/// Somebody deleted the folder, so only git's own notes on it are left, and they keep its branch in use. A folder on a
/// disk that is not there now looks the same, but for the folder around it.
fn forget(ctx: &Context<'_>, repository: &Repository, path: &Path) -> Result<Cleared, GitError> {
    if !path.parent().is_some_and(Path::is_dir) {
        return Ok(Cleared::InUse);
    }
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let path = path.to_string_lossy();
    let removed = with_worktree_lock(&repository.main, || {
        git.timed(&["worktree", "remove", "--force", &path], TREE_TIMEOUT)
    });
    if removed.code == 0 {
        return Ok(Cleared::Worktree { branch: None });
    }
    Err(GitError::new(first_line(&removed.stderr)))
}

/// When something in a folder was changed after `since`, as soon as one such change is found.
fn changed_after(folder: &Path, since: SystemTime) -> Option<SystemTime> {
    let changed = |path: &Path| {
        let meta = fs::symlink_metadata(path).ok()?;
        let at = meta.modified().ok()?;
        Some((meta.is_dir(), at))
    };
    let mut open = vec![folder.to_owned()];
    while let Some(path) = open.pop() {
        let Some((is_folder, at)) = changed(&path) else {
            continue;
        };
        if at > since {
            return Some(at);
        }
        if is_folder {
            let inside = fs::read_dir(&path).into_iter().flatten().flatten();
            open.extend(inside.map(|entry| entry.path()));
        }
    }
    None
}

/// The new name of a branch that was renamed, if git still knows.
pub fn renamed(ctx: &Context<'_>, repository: &Repository, branch: &str) -> Option<String> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let said = format!("Branch: renamed refs/heads/{branch} to refs/heads/");
    let grep = format!("--grep-reflog={said}");
    let args = ["log", "-g", "-1", "-F", &grep, "--format=%gs", "--branches"];
    let out = git.timed(&args, TREE_TIMEOUT);
    let new = out.stdout.trim().strip_prefix(&said)?;
    tip_of(&git, new).ok()?.map(|_| new.to_owned())
}

/// Lets go of the last commit of a deleted branch.
pub fn forget_kept(ctx: &Context<'_>, repository: &Repository, kept: &str) -> Result<(), GitError> {
    if !kept.starts_with(super::branches::KEPT) {
        return Err(GitError::new("that is no ref of Hopper's"));
    }
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    ask(&git, &["update-ref", "-d", kept]).map(|_| ())
}

#[cfg(test)]
#[path = "leftovers_tests.rs"]
mod tests;
