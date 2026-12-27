use super::branches::ask;
use super::locks::with_fetch_lock;
use super::{Context, Git, GitError, NETWORK_TIMEOUT, Repository, first_line};
use crate::run::CommandOutput;
use hopper_domain::printable_line;

type Env<'a> = [(&'a str, String)];

/// Whether the repository has the remote that work is pushed to.
pub fn has_remote(ctx: &Context<'_>, repository: &Repository) -> Result<bool, GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let remote = git.run(&["remote", "get-url", "origin"]);
    match remote.code {
        0 => Ok(true),
        // git's own code for "no such remote". Any other failure is a real one.
        2 => Ok(false),
        _ => Err(failed("git remote get-url origin", &remote)),
    }
}

/// The ref that new work starts from: the remote's default branch, fetched now, or local `main` or `master` when the
/// repository has no remote called `origin`.
pub(super) fn start_point(ctx: &Context<'_>, repository: &Repository) -> Result<String, GitError> {
    with_fetch_lock(&repository.main, || {
        let git = Git {
            ctx,
            dir: &repository.main,
        };
        match has_remote(ctx, repository)? {
            true => fetched_default_branch(&git, repository),
            false => local_default_branch(&git, repository),
        }
    })
}

/// The same, but from what was fetched last when the remote cannot be asked now.
pub(super) fn known_start_point(
    ctx: &Context<'_>,
    repository: &Repository,
) -> Result<String, GitError> {
    start_point(ctx, repository).or_else(|error| {
        let git = Git {
            ctx,
            dir: &repository.main,
        };
        let known = recorded_default_branch(&git).map(|name| format!("refs/remotes/origin/{name}"));
        known
            .filter(|name| git.run(&["show-ref", "--verify", "--quiet", name]).code == 0)
            .ok_or(error)
    })
}

fn local_default_branch(git: &Git<'_>, repository: &Repository) -> Result<String, GitError> {
    ["refs/heads/main", "refs/heads/master"]
        .into_iter()
        .find(|name| git.run(&["show-ref", "--verify", "--quiet", name]).code == 0)
        .map(str::to_owned)
        .ok_or_else(|| nothing_local(git, repository).unwrap_or_else(|error| error))
}

/// Why a repository without an `origin` has nothing to start from, and what helps.
fn nothing_local(git: &Git<'_>, repository: &Repository) -> Result<GitError, GitError> {
    let shown = shown(repository);
    Ok(GitError::new(if has_no_commit(git)? {
        format!(
            "{shown} has no commit yet, and work starts from one. Commit the files that are there, or make an empty \
             commit with `git commit --allow-empty -m \"First commit\"`, then try again"
        )
    } else if ask(git, &["remote"])?.lines().any(|name| name != "origin") {
        format!(
            "{shown} has a remote, but none called origin, and no main or master branch of its own. Rename the \
             remote that work is pushed to with `git remote rename REMOTE origin`, then try again"
        )
    } else if has_no_branch(git)? {
        format!(
            "{shown} has commits but no branch, and without a remote work starts from main or master. Make one from \
             the commit that is checked out with `git branch main`, then try again"
        )
    } else {
        format!(
            "{shown} has no main or master branch, and without a remote work starts from one of these. Rename the \
             branch that it is to start from with `git branch -m BRANCH main`, then try again"
        )
    }))
}

/// Why nothing can start from an `origin` that answered and named no default branch, and what helps.
fn nothing_at_origin(
    git: &Git<'_>,
    repository: &Repository,
    quiet: &Env<'_>,
) -> Result<GitError, GitError> {
    let shown = shown(repository);
    let heads = ["ls-remote", "--heads", "origin"];
    let heads = git.exec(&heads, Some(NETWORK_TIMEOUT), quiet);
    if heads.code != 0 {
        return Err(not_fetched(repository, &heads));
    }
    Ok(GitError::new(if !heads.stdout.trim().is_empty() {
        format!(
            "the origin of {shown} has branches but does not say which is its default. Choose the one that work \
             starts from with `git fetch origin BRANCH:refs/remotes/origin/BRANCH && git remote set-head origin BRANCH`, \
             then try again"
        )
    } else if has_no_commit(git)? {
        format!(
            "{shown} has no commit yet, and nothing was pushed to its origin. Commit the files that are there, or \
             make an empty commit with `git commit --allow-empty -m \"First commit\"`, push it with \
             `git push origin HEAD`, then try again"
        )
    } else if has_no_branch(git)? {
        format!(
            "nothing was pushed to the origin of {shown} yet, and work starts from its default branch. Push the \
             commit that is checked out with `git push origin HEAD:refs/heads/main`, then try again"
        )
    } else {
        format!(
            "nothing was pushed to the origin of {shown} yet, and work starts from its default branch. Push that \
             branch with `git push origin BRANCH`, then try again"
        )
    }))
}

/// Whether nobody has committed anything yet, as after `git init`.
fn has_no_commit(git: &Git<'_>) -> Result<bool, GitError> {
    let head = git.run(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]);
    let branches = ["for-each-ref", "--count=1", "refs/heads", "refs/remotes"];
    Ok(head.code != 0 && ask(git, &branches)?.is_empty())
}

fn has_no_branch(git: &Git<'_>) -> Result<bool, GitError> {
    Ok(ask(git, &["for-each-ref", "--count=1", "refs/heads"])?.is_empty())
}

fn shown(repository: &Repository) -> String {
    printable_line(&repository.main.to_string_lossy())
}

fn fetched_default_branch(git: &Git<'_>, repository: &Repository) -> Result<String, GitError> {
    // Nobody is there to answer a prompt, so ssh must fail instead of asking.
    let quiet = [(
        "GIT_SSH_COMMAND",
        format!("{} -o BatchMode=yes", ssh_command(git)),
    )];

    let recorded = recorded_default_branch(git);
    let mut branch = match &recorded {
        Some(branch) => branch.clone(),
        None => match ask_default_branch(git, repository, &quiet)? {
            Some(branch) => branch,
            None => return Err(nothing_at_origin(git, repository, &quiet)?),
        },
    };
    let mut fetched = fetch(git, &branch, &quiet);
    // The remote may have renamed or lost its default branch since this clone recorded it.
    if fetched.code != 0
        && recorded.is_some()
        && fetched.stderr.contains("couldn't find remote ref")
    {
        match ask_default_branch(git, repository, &quiet)? {
            Some(current) if current != branch => {
                branch = current;
                fetched = fetch(git, &branch, &quiet);
            }
            Some(_) => {}
            None => return Err(nothing_at_origin(git, repository, &quiet)?),
        }
    }
    if fetched.code != 0 {
        return Err(not_fetched(repository, &fetched));
    }
    Ok(format!("refs/remotes/origin/{branch}"))
}

fn ssh_command(git: &Git<'_>) -> String {
    if let Some(command) = git.ctx.ssh_command.as_deref()
        && !command.trim().is_empty()
    {
        return command.to_owned();
    }
    let configured = git.run(&["config", "--get", "core.sshCommand"]);
    match configured.stdout.trim() {
        command if configured.code == 0 && !command.is_empty() => command.to_owned(),
        _ => "ssh".to_owned(),
    }
}

fn recorded_default_branch(git: &Git<'_>) -> Option<String> {
    let recorded = git.run(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]);
    let branch = recorded.stdout.trim().strip_prefix("origin/")?;
    (recorded.code == 0 && !branch.is_empty()).then(|| branch.to_owned())
}

fn ask_default_branch(
    git: &Git<'_>,
    repository: &Repository,
    quiet: &Env<'_>,
) -> Result<Option<String>, GitError> {
    let asked = git.exec(
        &["ls-remote", "--symref", "origin", "HEAD"],
        Some(NETWORK_TIMEOUT),
        quiet,
    );
    if asked.code != 0 {
        return Err(not_fetched(repository, &asked));
    }
    Ok(asked
        .stdout
        .lines()
        .find_map(|line| {
            line.strip_prefix("ref: refs/heads/")?
                .strip_suffix("\tHEAD")
        })
        .filter(|branch| !branch.is_empty())
        .map(str::to_owned))
}

fn refspec(branch: &str) -> String {
    format!("+refs/heads/{branch}:refs/remotes/origin/{branch}")
}

fn fetch(git: &Git<'_>, branch: &str, quiet: &Env<'_>) -> CommandOutput {
    git.exec(
        &[
            "-c",
            "gc.auto=0",
            "fetch",
            "--no-write-fetch-head",
            "--no-tags",
            "--no-recurse-submodules",
            "origin",
            &refspec(branch),
        ],
        Some(NETWORK_TIMEOUT),
        quiet,
    )
}

/// git's own first line says why, and all that it says may be long, so the person is told how to see it.
fn not_fetched(repository: &Repository, output: &CommandOutput) -> GitError {
    GitError::new(format!(
        "git could not fetch from origin: {}. Run `git fetch origin` in {} to see all that git says. If origin \
         cannot be reached, look at its address, your connection and your sign-in there. Then try again",
        first_line(&output.stderr),
        shown(repository)
    ))
}

fn failed(command: &str, output: &CommandOutput) -> GitError {
    GitError::new(format!("{command} failed: {}", first_line(&output.stderr)))
}
