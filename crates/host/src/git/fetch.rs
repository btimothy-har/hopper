use super::branches::ask;
use super::copy::BRANCH_PREFIX;
use super::locks::{LastFetch, with_fetch_lock};
use super::{ANSWERS_WITHIN, Context, Git, GitError, NETWORK_TIMEOUT, Repository, first_line};
use crate::run::CommandOutput;
use hopper_domain::fleet::{
    Finding, Known, OtherDefault, Unreached, ask_again_after, may_ask_again,
};
use hopper_domain::printable_line;
use std::time::Duration;

type Env<'a> = [(&'a str, String)];

/// The remote that work is pushed to.
#[derive(Debug, Clone)]
pub(super) struct Remote(String);

impl Remote {
    /// The full ref under which git keeps what it knows of a branch there.
    pub(super) fn tracked(&self, branch: &str) -> String {
        format!("refs/remotes/{}/{branch}", self.0)
    }
}

/// Whether the repository has a remote that work is pushed to.
pub fn has_remote(ctx: &Context<'_>, repository: &Repository) -> Result<bool, GitError> {
    remote_of(ctx, repository).map(|remote| remote.is_some())
}

/// That remote is `origin`, or else the only one there is, whatever its name. Of several without an `origin` nobody can
/// say which it is, so they count as none.
pub(super) fn remote_of(
    ctx: &Context<'_>,
    repository: &Repository,
) -> Result<Option<Remote>, GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let origin = git.run(&["remote", "get-url", "origin"]);
    match origin.code {
        0 => return Ok(Some(Remote("origin".to_owned()))),
        // git's own code for "no such remote". Any other failure is a real one.
        2 => {}
        _ => return Err(failed("git remote get-url origin", &origin)),
    }
    let mut all = remotes(&git)?;
    let only = all.pop().filter(|_| all.is_empty());
    Ok(only.map(Remote))
}

/// The names of the remotes that have an address. git lists one that the person only has settings for as well.
fn remotes(git: &Git<'_>) -> Result<Vec<String>, GitError> {
    let args = [
        "config",
        "--name-only",
        "--get-regexp",
        r"^remote\..+\.url$",
    ];
    let found = git.run(&args);
    // git's own code for "there is none".
    if found.code > 1 {
        return Err(failed("git config --get-regexp", &found));
    }
    let name = |key: &str| {
        let name = key.strip_prefix("remote.")?.strip_suffix(".url")?;
        Some(name.to_owned())
    };
    let mut names: Vec<String> = found.stdout.lines().filter_map(name).collect();
    names.sort_unstable();
    names.dedup();
    Ok(names)
}

/// Why the remote's default branch was not fetched.
enum Unfetched {
    /// The remote gave no answer, and git said why. It may give one a moment later.
    NoAnswer { remote: Remote, why: String },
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
            Self::NoAnswer { remote, why } => not_fetched(repository, &remote, &why),
            Self::Empty(error) | Self::Refused(error) => error,
        }
    }
}

/// Where new work starts.
pub(super) struct Start {
    /// The full ref.
    pub base: String,
    /// What there is to say of the remote.
    pub found: Option<Finding>,
}

/// Where a job starts. A remote that gives no answer is asked again for a few seconds, and then the job starts from what
/// is known here. One that answers and has no default branch refuses the job: the first branch pushed to an empty
/// remote may become its default, and that would be the job's own.
pub(super) fn start_of_job(ctx: &Context<'_>, repository: &Repository) -> Result<Start, GitError> {
    patient_start(ctx, repository).map_err(|error| error.into_error(repository))
}

/// Where a foreman starts: as a job does, and with an empty remote from what is known here too, since it can help the
/// person to push. Whatever else keeps git from fetching leaves it what was fetched last, or refuses it. `None` before
/// the first commit, when there is nothing to check out, unless the remote answered and has something.
pub(super) fn start_of_floor(
    ctx: &Context<'_>,
    repository: &Repository,
) -> Result<Option<Start>, GitError> {
    let error = match patient_start(ctx, repository) {
        Ok(start) => return Ok(Some(start)),
        Err(error) => error,
    };
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let remote = remote_of(ctx, repository)?;
    let is_empty = matches!(error, Unfetched::Empty(_));
    let base = remote.as_ref().and_then(|remote| match is_empty {
        true => known_here(&git, remote).map(|(base, _)| base),
        false => fetched_last(&git, remote),
    });
    if let Some(base) = base {
        let found = None;
        return Ok(Some(Start { base, found }));
    }
    let has_something = remote.is_some() && matches!(error, Unfetched::Refused(_));
    if !has_something && has_no_commit(&git)? {
        return Ok(None);
    }
    Err(error.into_error(repository))
}

fn patient_start(ctx: &Context<'_>, repository: &Repository) -> Result<Start, Unfetched> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let mut first = None;
    let mut tries = 0;
    let mut said = None;
    // Whether the remote answered when all tries were over, so that one more is worth it.
    let mut is_back = false;
    let said = loop {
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
            Some(Ok(base)) => {
                let found = other_default(ctx, repository, &base).map(Finding::OtherDefault);
                return Ok(Start { base, found });
            }
            Some(Err(Unfetched::NoAnswer { remote, why })) => said = Some((remote, why)),
            Some(Err(refused)) => return Err(refused),
            None => break said,
        }
        let is_there = || {
            said.as_ref()
                .is_some_and(|(remote, _)| answers(&git, remote))
        };
        if is_back {
            // It answers and cannot be fetched from: something here is wrong, and will be tomorrow too.
            if let Some((remote, why)) = said.as_ref().filter(|_| is_there()) {
                return Err(not_fetched(repository, remote, why).into());
            }
            break said;
        }
        tries += 1;
        let since_first = first.map_or(Duration::ZERO, |first| (ctx.clock)() - first);
        match ask_again_after(tries, since_first) {
            Some(pause) => (ctx.pause)(pause),
            None => {
                is_back = may_ask_again(since_first) && is_there();
                if !is_back {
                    break said;
                }
            }
        }
    };
    let (remote, why) = said.expect("the first try had its answer");
    let Some((base, from)) = known_here(&git, &remote) else {
        return Err(Unfetched::NoAnswer { remote, why });
    };
    let found = Some(Finding::Unreached(Unreached {
        remote: remote.0,
        why,
        from,
    }));
    Ok(Start { base, found })
}

/// Whether the remote names another default branch than `base`, which was just fetched. A remote that does not say so
/// soon is let be, since the start has all it needs. Not for whoever holds the fetch lock: others would wait for it.
fn other_default(ctx: &Context<'_>, repository: &Repository, base: &str) -> Option<OtherDefault> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let remote = remote_of(ctx, repository).ok()??;
    let from = base.strip_prefix(&remote.tracked(""))?.to_owned();
    let to = ask_default_branch(&git, &remote, &quiet(&git), ANSWERS_WITHIN).ok()??;
    (to != from).then_some(OtherDefault {
        remote: remote.0,
        from,
        to,
    })
}

/// The newest default branch: the remote's, fetched now, or the local one when the repository has no remote. The remote
/// is asked once.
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
    let Some(remote) = remote_of(ctx, repository)? else {
        let mut local = usual_branch(&git);
        // Of several remotes none counts, but one of them may well have the default branch.
        if local.is_none() && remotes(&git)?.is_empty() {
            local = checked_out_branch(&git);
        }
        return Ok(local.map_or_else(|| Err(nothing_local(&git, repository)), Ok)?);
    };
    let branch = fetched_default_branch(&git, &remote, repository)?;
    *last = Some(LastFetch {
        at: (ctx.clock)(),
        branch: branch.clone(),
    });
    Ok(branch)
}

/// The same, but from what was fetched last when the remote cannot be asked now. Nothing is guessed, since whoever asks
/// may delete a branch that is not the default one: the branch that is checked out does not count here.
pub(super) fn known_start_point(
    ctx: &Context<'_>,
    repository: &Repository,
) -> Result<String, GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    match remote_of(ctx, repository)? {
        Some(remote) => {
            start_point(ctx, repository).or_else(|error| fetched_last(&git, &remote).ok_or(error))
        }
        None => usual_branch(&git).ok_or_else(|| nothing_local(&git, repository)),
    }
}

/// What work can start from without the remote: the default branch as it was fetched last, only where this repository has
/// a record of which one that is, or the local default branch, only where it has no ref of the remote at all.
fn known_here(git: &Git<'_>, remote: &Remote) -> Option<(String, Known)> {
    if let Some(name) = fetched_last(git, remote) {
        return Some((name, Known::Fetched));
    }
    let all = remote.tracked("");
    if !ask(git, &["for-each-ref", "--format=%(refname)", &all])
        .ok()?
        .is_empty()
    {
        return None;
    }
    let local = usual_branch(git)?;
    let name = local.trim_start_matches("refs/heads/").to_owned();
    Some((local, Known::Local(name)))
}

fn fetched_last(git: &Git<'_>, remote: &Remote) -> Option<String> {
    let name = remote.tracked(&recorded_default_branch(git, remote)?);
    exists(git, &name).then_some(name)
}

fn exists(git: &Git<'_>, name: &str) -> bool {
    git.run(&["show-ref", "--verify", "--quiet", name]).code == 0
}

/// The local branch that is the default one by its name.
fn usual_branch(git: &Git<'_>) -> Option<String> {
    let usual = ["refs/heads/main", "refs/heads/master"];
    let found = usual.into_iter().find(|name| exists(git, name));
    found.map(str::to_owned)
}

/// The branch that the person has checked out. Whoever looks at a job's work does not make it what the next one starts
/// from.
fn checked_out_branch(git: &Git<'_>) -> Option<String> {
    let head = git.run(&["symbolic-ref", "--quiet", "HEAD"]);
    let name = head.stdout.trim();
    (head.code == 0 && is_theirs(name) && exists(git, name)).then(|| name.to_owned())
}

/// Whether a local branch, by its full ref, is none that Hopper made.
fn is_theirs(name: &str) -> bool {
    let branch = name.strip_prefix("refs/heads/");
    branch.is_some_and(|branch| !branch.starts_with(BRANCH_PREFIX))
}

/// Why a repository without a remote has nothing to start from, and what helps.
fn nothing_local(git: &Git<'_>, repository: &Repository) -> GitError {
    let shown = shown(repository);
    let why = || {
        Ok(if has_no_commit(git)? {
            format!(
                "{shown} has no commit yet, and work starts from one. Commit the files that are there, or make an \
                 empty commit with `git commit --allow-empty -m \"First commit\"`, then try again"
            )
        } else if remotes(git)?.len() > 1 {
            format!(
                "{shown} has several remotes, but none called origin, and no main or master branch of its own. Rename \
                 the remote that work is pushed to with `git remote rename REMOTE origin`, then try again"
            )
        } else if has_no_branch(git)? {
            format!(
                "{shown} has commits but no branch of yours, and without a remote work starts from one. Make one from \
                 the commit that is checked out with `git branch main`, then try again"
            )
        } else {
            format!(
                "{shown} has no main or master branch, and no other branch of yours is checked out. Check out the one \
                 that work is to start from with `git switch BRANCH`, then try again"
            )
        })
    };
    why().map_or_else(|error| error, GitError::new)
}

/// Why nothing can start from a remote that answered and named no default branch, and what helps.
fn nothing_at_remote(
    git: &Git<'_>,
    remote: &Remote,
    repository: &Repository,
    quiet: &Env<'_>,
) -> Result<Unfetched, Unfetched> {
    let (shown, name) = (shown(repository), &remote.0);
    let heads = ["ls-remote", "--heads", name];
    let heads = git.exec(&heads, Some(NETWORK_TIMEOUT), quiet);
    if heads.code != 0 {
        return Err(no_answer(remote, &heads));
    }
    if !heads.stdout.trim().is_empty() {
        let why = format!(
            "the {name} of {shown} has branches but does not say which is its default. Choose the one that work \
             starts from with `git fetch {name} BRANCH:refs/remotes/{name}/BRANCH && git remote set-head {name} BRANCH`, \
             then try again"
        );
        return Ok(GitError::new(why).into());
    }
    Ok(Unfetched::Empty(GitError::new(if has_no_commit(git)? {
        format!(
            "{shown} has no commit yet, and nothing was pushed to its {name}. Commit the files that are there, or \
             make an empty commit with `git commit --allow-empty -m \"First commit\"`, push it with \
             `git push {name} HEAD`, then try again"
        )
    } else if has_no_branch(git)? {
        format!(
            "nothing was pushed to the {name} of {shown} yet, and work starts from its default branch. Push the \
             commit that is checked out with `git push {name} HEAD:refs/heads/main`, then try again"
        )
    } else {
        format!(
            "nothing was pushed to the {name} of {shown} yet, and work starts from its default branch. Push that \
             branch with `git push {name} BRANCH`, then try again"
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
    let all = ask(git, &["for-each-ref", "--format=%(refname)", "refs/heads"])?;
    Ok(!all.lines().any(is_theirs))
}

fn shown(repository: &Repository) -> String {
    printable_line(&repository.main.to_string_lossy())
}

fn fetched_default_branch(
    git: &Git<'_>,
    remote: &Remote,
    repository: &Repository,
) -> Result<String, Unfetched> {
    let quiet = quiet(git);
    let recorded = recorded_default_branch(git, remote);
    let mut branch = match &recorded {
        Some(branch) => branch.clone(),
        None => match ask_default_branch(git, remote, &quiet, NETWORK_TIMEOUT)? {
            Some(branch) => branch,
            None => return Err(nothing_at_remote(git, remote, repository, &quiet)?),
        },
    };
    let mut fetched = fetch(git, remote, &branch, &quiet);
    // The remote may have renamed or lost its default branch since this clone recorded it.
    if recorded.is_some() && lacks_branch(&fetched) {
        match ask_default_branch(git, remote, &quiet, NETWORK_TIMEOUT)? {
            Some(current) if current != branch => {
                branch = current;
                fetched = fetch(git, remote, &branch, &quiet);
            }
            Some(_) => {}
            None => return Err(nothing_at_remote(git, remote, repository, &quiet)?),
        }
    }
    if lacks_branch(&fetched) {
        return Err(not_fetched(repository, remote, &first_line(&fetched.stderr)).into());
    }
    if fetched.code != 0 {
        return Err(no_answer(remote, &fetched));
    }
    if recorded.is_none() {
        record_default_branch(git, remote, &branch);
    }
    Ok(remote.tracked(&branch))
}

/// Keeps which branch is the remote's default where git has no record of it, so that a start without the remote knows it.
/// git does so itself when it clones, and since 2.48 at a plain fetch. Without the record that start is refused, so
/// nothing is said of a failure.
fn record_default_branch(git: &Git<'_>, remote: &Remote, branch: &str) {
    let record = &remote.tracked("HEAD");
    let is_there = git.run(&["symbolic-ref", "--quiet", record]).code == 0 || exists(git, record);
    if !is_there {
        git.run(&["remote", "set-head", &remote.0, branch]);
    }
}

/// Nobody is there to answer a prompt, so ssh must fail instead of asking.
fn quiet(git: &Git<'_>) -> [(&'static str, String); 1] {
    let ssh = format!("{} -o BatchMode=yes", ssh_command(git));
    [("GIT_SSH_COMMAND", ssh)]
}

/// Whether the remote is there, although it could not be fetched from.
fn answers(git: &Git<'_>, remote: &Remote) -> bool {
    let asked = ["ls-remote", "--symref", &remote.0, "HEAD"];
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

fn recorded_default_branch(git: &Git<'_>, remote: &Remote) -> Option<String> {
    let recorded = git.run(&["symbolic-ref", &remote.tracked("HEAD")]);
    let branch = recorded.stdout.trim().strip_prefix(&remote.tracked(""))?;
    (recorded.code == 0 && !branch.is_empty()).then(|| branch.to_owned())
}

fn ask_default_branch(
    git: &Git<'_>,
    remote: &Remote,
    quiet: &Env<'_>,
    limit: Duration,
) -> Result<Option<String>, Unfetched> {
    let asked = git.exec(
        &["ls-remote", "--symref", &remote.0, "HEAD"],
        Some(limit),
        quiet,
    );
    if asked.code != 0 {
        return Err(no_answer(remote, &asked));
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

fn fetch(git: &Git<'_>, remote: &Remote, branch: &str, quiet: &Env<'_>) -> CommandOutput {
    git.exec(
        &[
            "-c",
            "gc.auto=0",
            "fetch",
            "--no-write-fetch-head",
            "--no-tags",
            "--no-recurse-submodules",
            &remote.0,
            &format!("+refs/heads/{branch}:{}", remote.tracked(branch)),
        ],
        Some(NETWORK_TIMEOUT),
        quiet,
    )
}

/// git's own first line says why, and all that it says may be long, so the person is told how to see it.
fn not_fetched(repository: &Repository, Remote(name): &Remote, why: &str) -> GitError {
    GitError::new(format!(
        "git could not fetch from {name}: {why}. Run `git fetch {name}` in {} to see all that git says. If {name} \
         cannot be reached, look at its address, your connection and your sign-in there. Then try again",
        shown(repository)
    ))
}

fn no_answer(remote: &Remote, output: &CommandOutput) -> Unfetched {
    Unfetched::NoAnswer {
        remote: remote.clone(),
        why: first_line(&output.stderr),
    }
}

fn failed(command: &str, output: &CommandOutput) -> GitError {
    GitError::new(format!("{command} failed: {}", first_line(&output.stderr)))
}
