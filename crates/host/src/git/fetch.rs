use super::branches::ask;
use super::locks::{LastFetch, with_fetch_lock};
use super::{ANSWERS_WITHIN, Context, Git, GitError, NETWORK_TIMEOUT, Repository, first_line};
use crate::run::CommandOutput;
use hopper_domain::fleet::{Known, Unreached, ask_again_after, may_ask_again};
use hopper_domain::printable_line;
use std::time::Duration;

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

/// Why the remote's default branch was not fetched.
enum Unfetched {
    /// The remote gave no answer, and git said this. It may give one a moment later.
    NoAnswer(String),
    /// It answered, and nothing was ever pushed to it. The words say what helps.
    Empty(GitError),
    /// Asking again would not help. The words say what does.
    Refused(GitError),
}

impl From<GitError> for Unfetched {
    fn from(error: GitError) -> Self {
        Self::Refused(error)
    }
}

impl Unfetched {
    fn into_error(self, repository: &Repository) -> GitError {
        match self {
            Self::NoAnswer(why) => not_fetched(repository, &why),
            Self::Empty(error) | Self::Refused(error) => error,
        }
    }
}

/// Where new work starts.
pub(super) struct Start {
    /// The full ref.
    pub base: String,
    /// Set when the remote gave no answer, so that this may be behind it.
    pub unreached: Option<Unreached>,
}

/// Where a job starts. A remote that gives no answer is asked again for a few seconds, and then the job starts from what
/// is known here. One that answers and has no default branch refuses the job: the first branch pushed to an empty
/// remote may become its default, and that would be the job's own.
pub(super) fn start_of_job(ctx: &Context<'_>, repository: &Repository) -> Result<Start, GitError> {
    patient_start(ctx, repository).map_err(|error| error.into_error(repository))
}

/// Where a foreman starts: as a job does, and with an empty remote from what is known here too, since it can help the
/// person to push. Whatever else keeps git from fetching leaves it what was fetched last, or refuses it.
pub(super) fn start_of_floor(
    ctx: &Context<'_>,
    repository: &Repository,
) -> Result<Start, GitError> {
    patient_start(ctx, repository).or_else(|error| {
        let git = Git {
            ctx,
            dir: &repository.main,
        };
        let base = match &error {
            Unfetched::Empty(_) => known_here(&git).map(|(base, _)| base),
            Unfetched::NoAnswer(_) | Unfetched::Refused(_) => fetched_last(&git),
        };
        let base = base.ok_or_else(|| error.into_error(repository))?;
        let unreached = None;
        Ok(Start { base, unreached })
    })
}

fn patient_start(ctx: &Context<'_>, repository: &Repository) -> Result<Start, Unfetched> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let is_known = |base| Start {
        base,
        unreached: None,
    };
    let mut first = None;
    let mut tries = 0;
    let mut said = String::new();
    // Whether the remote answered when all tries were over, so that one more is worth it.
    let mut is_back = false;
    loop {
        // The time counts from when it is this one's turn, and is looked at again then: a fetch before it may hang.
        let turn = with_fetch_lock(&repository.main, |last| {
            let first = *first.get_or_insert_with(ctx.clock);
            // Somebody else reached the remote meanwhile, which is as good.
            if let Some(last) = last.as_ref().filter(|last| last.at > first) {
                return Some(Ok(last.branch.clone()));
            }
            let is_in_time = may_ask_again((ctx.clock)() - first);
            is_in_time.then(|| newest(ctx, repository, last))
        });
        match turn {
            Some(Ok(base)) => return Ok(is_known(base)),
            Some(Err(Unfetched::NoAnswer(why))) => said = why,
            Some(Err(refused)) => return Err(refused),
            None => break,
        }
        if is_back {
            // It answers and cannot be fetched from: something here is wrong, and will be tomorrow too.
            if answers(&git) {
                return Err(not_fetched(repository, &said).into());
            }
            break;
        }
        tries += 1;
        let since_first = first.map_or(Duration::ZERO, |first| (ctx.clock)() - first);
        match ask_again_after(tries, since_first) {
            Some(pause) => (ctx.pause)(pause),
            None => {
                is_back = may_ask_again(since_first) && answers(&git);
                if !is_back {
                    break;
                }
            }
        }
    }
    let Some((base, from)) = known_here(&git) else {
        return Err(Unfetched::NoAnswer(said));
    };
    let unreached = Some(Unreached {
        remote: "origin".to_owned(),
        why: said,
        from,
    });
    Ok(Start { base, unreached })
}

/// The newest default branch: the remote's, fetched now, or local `main` or `master` when the repository has no remote
/// called `origin`. The remote is asked once.
pub(super) fn start_point(ctx: &Context<'_>, repository: &Repository) -> Result<String, GitError> {
    with_fetch_lock(&repository.main, |last| newest(ctx, repository, last))
        .map_err(|error| error.into_error(repository))
}

/// Only for whoever holds the fetch lock.
fn newest(
    ctx: &Context<'_>,
    repository: &Repository,
    last: &mut Option<LastFetch>,
) -> Result<String, Unfetched> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    if !has_remote(ctx, repository)? {
        return Ok(local_default_branch(&git, repository)?);
    }
    let branch = fetched_default_branch(&git, repository)?;
    *last = Some(LastFetch {
        at: (ctx.clock)(),
        branch: branch.clone(),
    });
    Ok(branch)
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
        // No guess here: whoever asks may delete a branch that is not the default one.
        fetched_last(&git).ok_or(error)
    })
}

/// What work can start from without the remote: the default branch as it was fetched last, only where this repository has
/// a record of which one that is, or the local default branch, only where it has no ref of the remote at all.
fn known_here(git: &Git<'_>) -> Option<(String, Known)> {
    if let Some(name) = fetched_last(git) {
        return Some((name, Known::Fetched));
    }
    let all = ["for-each-ref", "--format=%(refname)", "refs/remotes/origin"];
    if !ask(git, &all).ok()?.is_empty() {
        return None;
    }
    let local = local_branch(git)?;
    let name = local.trim_start_matches("refs/heads/").to_owned();
    Some((local, Known::Local(name)))
}

fn fetched_last(git: &Git<'_>) -> Option<String> {
    let name = fetched(&recorded_default_branch(git)?);
    exists(git, &name).then_some(name)
}

fn fetched(branch: &str) -> String {
    format!("refs/remotes/origin/{branch}")
}

fn exists(git: &Git<'_>, name: &str) -> bool {
    git.run(&["show-ref", "--verify", "--quiet", name]).code == 0
}

fn local_default_branch(git: &Git<'_>, repository: &Repository) -> Result<String, GitError> {
    local_branch(git).ok_or_else(|| nothing_local(git, repository).unwrap_or_else(|error| error))
}

fn local_branch(git: &Git<'_>) -> Option<String> {
    let usual = ["refs/heads/main", "refs/heads/master"];
    let found = usual.into_iter().find(|name| exists(git, name));
    found.map(str::to_owned)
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
) -> Result<Unfetched, Unfetched> {
    let shown = shown(repository);
    let heads = ["ls-remote", "--heads", "origin"];
    let heads = git.exec(&heads, Some(NETWORK_TIMEOUT), quiet);
    if heads.code != 0 {
        return Err(no_answer(&heads));
    }
    if !heads.stdout.trim().is_empty() {
        let why = format!(
            "the origin of {shown} has branches but does not say which is its default. Choose the one that work \
             starts from with `git fetch origin BRANCH:refs/remotes/origin/BRANCH && git remote set-head origin BRANCH`, \
             then try again"
        );
        return Ok(GitError::new(why).into());
    }
    Ok(Unfetched::Empty(GitError::new(if has_no_commit(git)? {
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
    })))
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

fn fetched_default_branch(git: &Git<'_>, repository: &Repository) -> Result<String, Unfetched> {
    let quiet = quiet(git);
    let recorded = recorded_default_branch(git);
    let mut branch = match &recorded {
        Some(branch) => branch.clone(),
        None => match ask_default_branch(git, &quiet)? {
            Some(branch) => branch,
            None => return Err(nothing_at_origin(git, repository, &quiet)?),
        },
    };
    let mut fetched = fetch(git, &branch, &quiet);
    // The remote may have renamed or lost its default branch since this clone recorded it.
    if recorded.is_some() && lacks_branch(&fetched) {
        match ask_default_branch(git, &quiet)? {
            Some(current) if current != branch => {
                branch = current;
                fetched = fetch(git, &branch, &quiet);
            }
            Some(_) => {}
            None => return Err(nothing_at_origin(git, repository, &quiet)?),
        }
    }
    if lacks_branch(&fetched) {
        return Err(not_fetched(repository, &first_line(&fetched.stderr)).into());
    }
    if fetched.code != 0 {
        return Err(no_answer(&fetched));
    }
    if recorded.is_none() {
        record_default_branch(git, &branch);
    }
    Ok(format!("refs/remotes/origin/{branch}"))
}

/// Keeps which branch is the remote's default where git has no record of it, so that a start without the remote knows it.
/// git does so itself when it clones, and since 2.48 at a plain fetch. Without the record that start is refused, so
/// nothing is said of a failure.
fn record_default_branch(git: &Git<'_>, branch: &str) {
    let record = "refs/remotes/origin/HEAD";
    let is_there = git.run(&["symbolic-ref", "--quiet", record]).code == 0 || exists(git, record);
    if !is_there {
        git.run(&["remote", "set-head", "origin", branch]);
    }
}

/// Nobody is there to answer a prompt, so ssh must fail instead of asking.
fn quiet(git: &Git<'_>) -> [(&'static str, String); 1] {
    let ssh = format!("{} -o BatchMode=yes", ssh_command(git));
    [("GIT_SSH_COMMAND", ssh)]
}

/// Whether the remote is there, although it could not be fetched from.
fn answers(git: &Git<'_>) -> bool {
    let asked = ["ls-remote", "--symref", "origin", "HEAD"];
    git.exec(&asked, Some(ANSWERS_WITHIN), &quiet(git)).code == 0
}

/// Whether the remote answered that it has no such branch.
fn lacks_branch(fetched: &CommandOutput) -> bool {
    fetched.code != 0 && fetched.stderr.contains("couldn't find remote ref")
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

fn ask_default_branch(git: &Git<'_>, quiet: &Env<'_>) -> Result<Option<String>, Unfetched> {
    let asked = git.exec(
        &["ls-remote", "--symref", "origin", "HEAD"],
        Some(NETWORK_TIMEOUT),
        quiet,
    );
    if asked.code != 0 {
        return Err(no_answer(&asked));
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
fn not_fetched(repository: &Repository, why: &str) -> GitError {
    GitError::new(format!(
        "git could not fetch from origin: {why}. Run `git fetch origin` in {} to see all that git says. If origin \
         cannot be reached, look at its address, your connection and your sign-in there. Then try again",
        shown(repository)
    ))
}

fn no_answer(output: &CommandOutput) -> Unfetched {
    Unfetched::NoAnswer(first_line(&output.stderr))
}

fn failed(command: &str, output: &CommandOutput) -> GitError {
    GitError::new(format!("{command} failed: {}", first_line(&output.stderr)))
}
