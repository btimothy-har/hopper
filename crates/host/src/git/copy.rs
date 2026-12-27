use super::fetch::start_of_job;
use super::locks::with_worktree_lock;
use super::{
    Context, Git, GitError, Repository, TREE_TIMEOUT, first_line, io_error_code, private_dir, real,
};
use crate::run::RunOptions;
use hopper_domain::fleet::Finding;
use hopper_domain::printable_line;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Branches that Hopper makes start with this, so that nobody mistakes one for the person's.
pub(super) const BRANCH_PREFIX: &str = "job/";

/// A job's own checkout of the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingCopy {
    pub path: PathBuf,
    pub branch: String,
    /// The full ref that the branch was cut from.
    pub base: String,
    /// The folder inside the copy that matches the floor's folder inside the repository.
    pub subfolder: Option<String>,
}

/// How long a set-up command may take.
pub(super) const SETUP_TIMEOUT: Duration = Duration::from_secs(600);

/// What the person wants run in every new copy of a repository and in every new checkout of a floor, such as installing
/// its packages.
///
/// `/bin/sh` runs it at the top of the copy. It finds `HOPPER_COPY` (the copy), `HOPPER_WORK_DIR` (the folder in it
/// that is worked in) and `HOPPER_MAIN` (the person's own checkout). In a job's copy `HOPPER_JOB` is the job's name and
/// `HOPPER_BRANCH` the branch that the job gets once this has succeeded. In a floor's checkout `HOPPER_FOREMAN` is `1`.
/// Whichever of the three does not apply is empty.
#[derive(Debug, Clone, Copy)]
pub struct Setup<'a> {
    pub command: &'a str,
    /// The environment of the person's login shell, or the command would miss the tools they have.
    pub env: &'a [(String, String)],
}

/// Who a set-up command runs for.
#[derive(Debug, Clone, Copy)]
pub(super) enum RunsFor<'a> {
    Job { name: &'a str, branch: &'a str },
    Foreman,
}

/// A set-up command that did not succeed.
pub(super) struct NotSetUp {
    pub error: GitError,
    /// Somebody stopped it from outside, as a server that stops does: it did not get to say how it went.
    pub stopped: bool,
}

/// How a command ends that was sent SIGHUP, SIGINT, SIGQUIT, SIGKILL or SIGTERM. One that ran past its limit does not
/// end so: it has a code of its own.
const STOPPED: [i32; 5] = [129, 130, 131, 137, 143];

/// Makes a working copy of `repository` for work in `folder`, which is the repository or a folder inside it.
///
/// It is cut from the default branch as the remote has it now, or from the local one when there is no
/// remote. Without an answer from the remote it is cut from what is known here. What there is to say of the remote comes
/// beside it. A copy that cannot be finished leaves no folder, no worktree and no branch behind.
pub fn make_copy(
    ctx: &Context<'_>,
    repository: &Repository,
    folder: &Path,
    setup: Option<(Setup<'_>, &str)>,
) -> Result<(WorkingCopy, Option<Finding>), GitError> {
    make_copy_within(ctx, repository, folder, setup, SETUP_TIMEOUT)
}

fn make_copy_within(
    ctx: &Context<'_>,
    repository: &Repository,
    folder: &Path,
    setup: Option<(Setup<'_>, &str)>,
    limit: Duration,
) -> Result<(WorkingCopy, Option<Finding>), GitError> {
    let start = start_of_job(ctx, repository)?;
    let root = ctx.checkouts_for(repository);
    private_dir(&root).map_err(|e| cannot_create(&root, &e))?;
    let (path, branch) = claim_folder(ctx, repository, &root)?;
    let inside = worksite_inside(ctx, folder);
    let added = add_worktree(ctx, repository, &path, &start.base, inside.as_deref());
    let finished = added.and_then(|()| {
        // A folder that exists only in the person's checkout is not in the copy.
        let copy = WorkingCopy {
            path: real(&path),
            branch,
            base: start.base,
            subfolder: inside.filter(|folder| path.join(folder).is_dir()),
        };
        if let Some((setup, name)) = setup {
            let branch = &copy.branch;
            let runs_for = RunsFor::Job { name, branch };
            let work_dir = work_dir(&copy.path, copy.subfolder.as_deref());
            let folders = (copy.path.as_path(), work_dir.as_path());
            let ran = set_up(ctx, repository, folders, runs_for, setup, limit);
            ran.map_err(|failed| failed.error)?;
        }
        start_branch(ctx, &copy)?;
        Ok((copy, start.found))
    });
    finished.map_err(|error| give_up(ctx, repository, &path, error))
}

/// Checks `base` out in `path`, for work in the folder `inside` it. On no branch yet: a branch outlives its copy, so it
/// comes last, when nothing can fail any more. The caller takes away what a failure leaves.
pub(super) fn add_worktree(
    ctx: &Context<'_>,
    repository: &Repository,
    path: &Path,
    base: &str,
    inside: Option<&str>,
) -> Result<(), GitError> {
    let step = |dir: &Path, args: &[&str]| {
        let out = Git { ctx, dir }.timed(args, TREE_TIMEOUT);
        if out.code == 0 {
            return Ok(());
        }
        let why = first_line(&out.stderr);
        let what = args[..2].join(" ");
        let path = path.display();
        Err(GitError::new(format!("git {what} {path} failed: {why}")))
    };
    let to = path.to_string_lossy();
    // By force, since git still knows a checkout whose folder somebody deleted.
    let mut add = vec!["worktree", "add", "--force", "--detach"];
    let Some(only) = &ctx.checkout.only else {
        add.extend([to.as_ref(), base]);
        return with_worktree_lock(&repository.main, || step(&repository.main, &add));
    };
    add.extend(["--no-checkout", to.as_ref(), base]);
    let mut set = vec!["sparse-checkout", "set", "--cone"];
    set.extend(inside.into_iter().chain(only.iter().map(String::as_str)));
    // git keeps the list with the worktree. To do so it sets `extensions.worktreeConfig` in the repository.
    with_worktree_lock(&repository.main, || {
        step(&repository.main, &add)?;
        step(path, &set)
    })?;
    step(path, &["checkout", "--quiet", "--detach", "HEAD"])
}

pub(super) fn work_dir(copy: &Path, subfolder: Option<&str>) -> PathBuf {
    match subfolder {
        Some(folder) => copy.join(folder),
        None => copy.to_owned(),
    }
}

/// Runs the command at the top of `copy`, for work in `work_dir`.
pub(super) fn set_up(
    ctx: &Context<'_>,
    repository: &Repository,
    (copy, work_dir): (&Path, &Path),
    runs_for: RunsFor<'_>,
    setup: Setup<'_>,
    limit: Duration,
) -> Result<(), NotSetUp> {
    let (job, branch, foreman) = match runs_for {
        RunsFor::Job { name, branch } => (name, branch, ""),
        RunsFor::Foreman => ("", "", "1"),
    };
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let theirs = setup.env.iter().map(|(k, v)| (k.as_str(), v.clone()));
    let env: Vec<(&str, String)> = theirs
        .chain([
            ("HOPPER_COPY", text(copy)),
            ("HOPPER_WORK_DIR", text(work_dir)),
            ("HOPPER_BRANCH", branch.to_owned()),
            ("HOPPER_MAIN", text(&repository.main)),
            ("HOPPER_JOB", job.to_owned()),
            ("HOPPER_FOREMAN", foreman.to_owned()),
        ])
        .collect();
    let options = RunOptions {
        cwd: Some(copy),
        env: &env,
        timeout: Some(limit),
        ends_with_us: true,
        ..Default::default()
    };
    let out = ctx.runner.run("/bin/sh", &["-c", setup.command], options);
    if out.code == 0 {
        return Ok(());
    }
    // Programs say last what went wrong, and some say it on the wrong channel.
    let said = [&out.stderr, &out.stdout]
        .into_iter()
        .find_map(|text| text.lines().rev().find(|line| !line.trim().is_empty()));
    let said: String = printable_line(said.unwrap_or("it said nothing"))
        .chars()
        .take(200)
        .collect();
    Err(NotSetUp {
        stopped: STOPPED.contains(&out.code),
        error: GitError::new(format!(
            "the repository's set-up command failed (exit {}): {said}",
            out.code
        )),
    })
}

/// Puts the copy on its new branch, where it is now. No hook runs, and a branch that exists is left alone.
fn start_branch(ctx: &Context<'_>, copy: &WorkingCopy) -> Result<(), GitError> {
    let git = Git {
        ctx,
        dir: &copy.path,
    };
    let reference = format!("refs/heads/{}", copy.branch);
    let head = git.run(&["rev-parse", "--verify", "HEAD^{commit}"]);
    let mut done = head.clone();
    if done.code == 0 {
        // The empty last word makes git refuse a branch that exists.
        done = git.run(&["update-ref", &reference, head.stdout.trim(), ""]);
    }
    if done.code == 0 {
        done = git.run(&["symbolic-ref", "HEAD", &reference]);
    }
    if done.code == 0 {
        return Ok(());
    }
    Err(GitError::new(format!(
        "cannot start the branch {}: {}",
        copy.branch,
        first_line(&done.stderr)
    )))
}

/// Takes back a checkout that was not finished. The error says so when something is left.
pub(super) fn give_up(
    ctx: &Context<'_>,
    repository: &Repository,
    path: &Path,
    mut error: GitError,
) -> GitError {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let arg = path.to_string_lossy();
    with_worktree_lock(&repository.main, || {
        git.timed(&["worktree", "remove", "--force", &arg], TREE_TIMEOUT);
        let _ = fs::remove_dir_all(path);
    });
    if path.exists() {
        error
            .message
            .push_str(&format!(". Its folder {} is still there", path.display()));
    }
    error
}

/// Where `folder` is in its checkout, which may be a worktree beside the main one. `None` at the top.
pub(super) fn worksite_inside(ctx: &Context<'_>, folder: &Path) -> Option<String> {
    let top = Git { ctx, dir: folder }.run(&["rev-parse", "--show-toplevel"]);
    let top = (top.code == 0).then(|| PathBuf::from(top.stdout.trim_end_matches('\n')))?;
    subfolder_of(&top, folder)
}

/// The path of `target` inside `root`, or `None` when it is `root` itself or lies outside it.
pub fn subfolder_of(root: &Path, target: &Path) -> Option<String> {
    let inside = real(target).strip_prefix(real(root)).ok()?.to_path_buf();
    let mut parts = Vec::new();
    for component in inside.components() {
        let Component::Normal(part) = component else {
            return None;
        };
        parts.push(part.to_string_lossy().into_owned());
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Takes a folder name that no copy, saved patch or branch has. Creating the folder is what claims the name, so two
/// copies made at once cannot get the same one.
fn claim_folder(
    ctx: &Context<'_>,
    repository: &Repository,
    root: &Path,
) -> Result<(PathBuf, String), GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let time = utc_stamp(ctx.now);
    loop {
        let name = format!("{time}-{:016x}", ctx.random.bits());
        let patches = ctx.folder_for(repository);
        if patches.join(format!("{name}.patch")).exists() {
            continue;
        }
        let path = root.join(&name);
        match fs::create_dir(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(cannot_create(&path, &e)),
        }
        let branch = format!("{BRANCH_PREFIX}{name}");
        let reference = format!("refs/heads/{branch}");
        if git
            .run(&["show-ref", "--verify", "--quiet", &reference])
            .code
            == 0
        {
            let _ = fs::remove_dir(&path);
            continue;
        }
        return Ok((path, branch));
    }
}

fn cannot_create(path: &Path, error: &std::io::Error) -> GitError {
    GitError::new(format!(
        "cannot create the working copy folder {}: {}",
        path.display(),
        io_error_code(error)
    ))
}

/// The time as `20261224-210533`, in UTC so that names sort by age whatever the machine's time zone does.
fn utc_stamp(now: SystemTime) -> String {
    let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let (days, time) = (seconds / 86_400, seconds % 86_400);
    // Counts years from March, so that a leap day is the last day of its year (Howard Hinnant's civil_from_days).
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = era * 400 + year_of_era + u64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        time / 3600,
        time / 60 % 60,
        time % 60
    )
}

#[cfg(test)]
#[path = "copy_tests.rs"]
mod tests;
