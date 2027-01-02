//! Finds what to compare for a change that somebody names by its commits.

use super::trees::{PLAIN, git_ok};
use super::{GitError, TREE_TIMEOUT, git_exec};
use crate::run::{CommandOutput, CommandRunner};
use hopper_domain::walkthroughs::CommitId;
use hopper_domain::{Refusal, printable_line};
use std::path::Path;

/// The two ends of a change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ends {
    /// What the last one is compared with: a commit, or git's empty tree when the change begins with the first commit.
    pub base: String,
    /// The same, when it is a commit.
    pub from: Option<String>,
    pub to: String,
    /// How many commits lie between, the last one with them.
    pub commits: u32,
    /// The newest of them, each with its id and its title.
    pub newest: Vec<(String, String)>,
}

/// How many are listed.
const LISTED: usize = 10;
/// The longest title of one, in characters.
const MAX_TITLE: usize = 100;

struct Repo<'a> {
    dir: &'a Path,
    runner: &'a dyn CommandRunner,
}

/// Finds the ends of a change from the ids that somebody gave. With `from`, that is where the two parted, so what came
/// after on the side of `from` stays out. Without it, it is the first parent of `to`, which for a merge is the branch
/// that was merged into.
///
/// What is refused is what they wrote. That git itself failed is the inner error.
pub fn ends(
    dir: &Path,
    from: Option<&CommitId>,
    to: &CommitId,
    runner: &dyn CommandRunner,
) -> Result<Result<Ends, Refusal>, GitError> {
    let repo = Repo { dir, runner };
    let to = match repo.commit(to, "to")? {
        Ok(to) => to,
        Err(refusal) => return Ok(Err(refusal)),
    };
    let from = match from {
        None => repo.first_parent(&to)?,
        Some(from) => {
            let from = match repo.commit(from, "from")? {
                Ok(from) => from,
                Err(refusal) => return Ok(Err(refusal)),
            };
            let parted = repo.git(&["merge-base", &from, &to]);
            match parted.code {
                0 => Some(parted.stdout.trim().to_owned()),
                1 => {
                    return Ok(Err(Refusal::invalid(
                        "the commits in `change` have no history in common: name as `from` the commit that the change \
                         was made on",
                    )));
                }
                _ => return Err(failed(&parted)),
            }
        }
    };
    let (base, range) = match &from {
        Some(from) => (from.clone(), format!("{from}..{to}")),
        None => (repo.empty_tree()?, to.clone()),
    };
    let commits = repo.say(&["rev-list", "--count", &range, "--"])?;
    Ok(Ok(Ends {
        base,
        from,
        to,
        commits: commits.parse().unwrap_or(u32::MAX),
        newest: repo.newest(&range)?,
    }))
}

fn failed(out: &CommandOutput) -> GitError {
    GitError::new(super::first_line(&out.stderr))
}

impl Repo<'_> {
    fn git(&self, args: &[&str]) -> CommandOutput {
        let args = [PLAIN, args].concat();
        git_exec(self.runner, self.dir, &args, Some(TREE_TIMEOUT), &[])
    }

    fn say(&self, args: &[&str]) -> Result<String, GitError> {
        let args = [PLAIN, args].concat();
        let said = git_ok(self.runner, self.dir, &args, Some(TREE_TIMEOUT), &[])?;
        Ok(said.trim().to_owned())
    }

    /// The full id of a commit. `which` is the field that it was written in.
    fn commit(&self, id: &CommitId, which: &str) -> Result<Result<String, Refusal>, GitError> {
        let wanted = format!("{}^{{commit}}", id.as_str());
        let out = self.git(&["rev-parse", "--verify", "--quiet", &wanted]);
        let found = out.stdout.trim();
        // A branch may be called like an id, and git then takes the branch.
        if out.code == 0 && found.starts_with(id.as_str()) {
            return Ok(Ok(found.to_owned()));
        }
        // Outside a repository this fails, and that is nothing that they wrote.
        let alike = self.say(&["rev-parse", &format!("--disambiguate={}", id.as_str())])?;
        let why = if alike.lines().count() > 1 {
            "fits more than one thing here: give more of its digits"
        } else {
            "names no commit of this repository: look it up with `git rev-parse`, and fetch it first if it is not \
             here yet"
        };
        Ok(Err(Refusal::invalid(format!(
            "`{which}` in `change` {why}"
        ))))
    }

    /// `None` for a commit that has none.
    fn first_parent(&self, commit: &str) -> Result<Option<String>, GitError> {
        let said = self.say(&["rev-list", "--parents", "--max-count=1", commit, "--"])?;
        Ok(said.split(' ').nth(1).map(str::to_owned))
    }

    fn newest(&self, range: &str) -> Result<Vec<(String, String)>, GitError> {
        let most = format!("--max-count={LISTED}");
        let said = self.say(&[
            "log",
            "--no-color",
            "--no-show-signature",
            "--format=%H %s",
            &most,
            range,
            "--",
        ])?;
        let one = |line: &str| {
            let (id, title) = line.split_once(' ').unwrap_or((line, ""));
            let title = printable_line(title).chars().take(MAX_TITLE).collect();
            (id.to_owned(), title)
        };
        Ok(said.lines().map(one).collect())
    }

    fn empty_tree(&self) -> Result<String, GitError> {
        self.say(&["hash-object", "-t", "tree", "/dev/null"])
    }
}

#[cfg(test)]
#[path = "compare_tests.rs"]
mod tests;
