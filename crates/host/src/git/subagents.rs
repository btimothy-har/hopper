//! The working copies that an agent's subagents had inside its own, saved when that one is to go.

use super::branches::ask;
use super::leftovers::present;
use super::remove::try_remove;
use super::{Context, Git, Repository, TREE_TIMEOUT, WorkingCopy, real};
use hopper_domain::printable_line;
use std::path::{Path, PathBuf};

/// Answers for a worktree inside an agent's folder, by its path from there, with the branch that the engine made for it.
/// Nothing when it is not a subagent's.
pub type Subagents<'a> = &'a dyn Fn(&Path) -> Option<String>;

const LEFT: &str = "What a subagent left";
const NAME: &str = "user.name=Hopper";
const EMAIL: &str = "user.email=hopper@localhost";

/// What became of the copies inside a folder.
#[derive(Debug, Default)]
pub(super) struct PutAway {
    /// The branches with work that the folder's own commit does not have.
    pub unfinished: Vec<String>,
    /// The branches that were made with the copies, whether anything is on them or not.
    pub made: Vec<String>,
    /// The first copy that has to stay, and so the folder around it, with the reason.
    pub stays: Option<(PathBuf, String)>,
    /// How many files and folders that git ignores went with the copies.
    ignored: usize,
}

impl PutAway {
    pub fn ignored_words(&self) -> String {
        match self.ignored {
            0 => String::new(),
            n => format!(
                "; {n} ignored file(s) or folder(s) went with the working copies of its subagents"
            ),
        }
    }
}

/// Commits what is left in each subagent's copy on the branch that it is on, and removes the copy. Nothing may run in
/// them any more.
pub(super) fn put_away(
    ctx: &Context<'_>,
    repository: &Repository,
    folder: &Path,
    subagents: Subagents<'_>,
    patch_dir: &Path,
) -> PutAway {
    let mut done = PutAway::default();
    let folder = real(folder);
    let Ok(present) = present(ctx, repository) else {
        // Whoever removes the folder asks the same, and says so.
        return done;
    };
    let mut copies: Vec<(PathBuf, String)> = present
        .all_inside(&folder)
        .filter_map(|path| {
            let own = subagents(path.strip_prefix(&folder).ok()?)?;
            Some((path.to_owned(), own))
        })
        .collect();
    // A subagent's own subagent has its copy inside the other's.
    copies.sort_by_key(|(path, _)| std::cmp::Reverse(path.components().count()));
    for (path, own) in copies {
        let copy = WorkingCopy {
            path,
            branch: own.clone(),
            base: String::new(),
            subfolder: None,
        };
        let removed = commit_rest(ctx, &copy.path).and_then(|()| {
            let main = Git {
                ctx,
                dir: &repository.main,
            };
            // The engine may have locked it for the subagent, which is gone.
            main.run(&["worktree", "unlock", &copy.path.to_string_lossy()]);
            try_remove(ctx, repository, &copy, patch_dir).map_err(|kept| kept.why)
        });
        match removed {
            Ok(removed) => {
                let on = removed.branch.into_iter().chain([own.clone()]);
                for branch in on {
                    let is_known = done.unfinished.iter().any(|known| {
                        *known == branch || has(ctx, repository, &repository.main, known, &branch)
                    });
                    if !is_known && !has(ctx, repository, &folder, "HEAD", &branch) {
                        done.unfinished.push(branch);
                    }
                }
                done.made.push(own);
                done.ignored += removed.ignored;
            }
            Err(why) => {
                done.stays.get_or_insert((copy.path, why));
            }
        }
    }
    done
}

/// Whether a commit, by its name in `dir`, has all that a branch has. A branch that is not there has nothing.
fn has(ctx: &Context<'_>, repository: &Repository, dir: &Path, commit: &str, branch: &str) -> bool {
    let branch = format!("refs/heads/{branch}");
    let main = Git {
        ctx,
        dir: &repository.main,
    };
    let is_there = main.run(&["show-ref", "--verify", "--quiet", &branch]);
    if is_there.code == 1 {
        return true;
    }
    let args = ["merge-base", "--is-ancestor", &branch, commit];
    Git { ctx, dir }.run(&args).code == 0
}

/// The person's hooks and signing key are for what somebody commits on purpose. Either could refuse this, or wait for an
/// answer that nobody gives.
fn commit_rest(ctx: &Context<'_>, copy: &Path) -> Result<(), String> {
    let git = Git { ctx, dir: copy };
    let step = |args: &[&str]| ask(&git, args).map_err(|e| e.message);
    git.wait_for_index();
    step(&["add", "--sparse", "-A"])?;
    if step(&["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
        return Ok(());
    }
    // On a new machine nobody may have told git who commits, and then it refuses.
    let knows_who = git.run(&["var", "GIT_AUTHOR_IDENT"]).code == 0;
    let mut args = vec!["-c", "core.hooksPath=/dev/null"];
    if !knows_who {
        args.extend(["-c", NAME, "-c", EMAIL]);
    }
    args.extend(["commit", "-q", "--no-verify", "--no-gpg-sign", "-m", LEFT]);
    let out = git.timed(&args, TREE_TIMEOUT);
    if out.code == 0 {
        return Ok(());
    }
    Err(format!(
        "git commit failed: {}",
        super::first_line(&out.stderr)
    ))
}

/// For the end of the sentence that says what became of the folder.
pub(super) fn said(unfinished: &[String]) -> String {
    match unfinished {
        [] => String::new(),
        [one] => format!("; what a subagent had not finished is on the branch {one}"),
        [more @ .., last] => format!(
            "; what subagents had not finished is on the branches {} and {last}",
            more.join(", ")
        ),
    }
}

pub(super) fn why_it_stays(copy: &Path, why: &str) -> String {
    let copy = printable_line(&copy.to_string_lossy());
    format!("the working copy of a subagent is inside it, at {copy}, and could not be saved: {why}")
}

#[cfg(test)]
#[path = "subagents_tests.rs"]
mod tests;
