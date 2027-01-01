//! The Foreman's own checkout: a worktree on no branch, at the default branch. It is named after its floor, so that a
//! floor finds it again.

use super::copy::{
    RunsFor, SETUP_TIMEOUT, Setup, add_worktree, give_up, set_up, work_dir, worksite_inside,
};
use super::fetch::{start_of_floor, start_point};
use super::find::is_in_repository;
use super::leftovers::present;
use super::moved::{belongs_to, common_dir, home_of};
use super::remove::{is_linked_worktree, remove_with_subagents};
use super::subagents::Subagents;
use super::{
    Context, Git, GitError, Removed, Repository, TREE_TIMEOUT, WorkingCopy, find_repository,
    first_line, private_dir, real,
};
use hopper_domain::FloorId;
use hopper_domain::fleet::{Finding, LeftBehind, SetupFailed, Unsaved};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often a worksite can go to a clone while one floor is open.
const MOST_CHECKOUTS: usize = 20;

fn name(floor: &FloorId) -> String {
    format!("floor-{floor}")
}

/// The folder a floor works in, and what went wrong on the way to it without keeping the floor from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloorFolder {
    pub path: PathBuf,
    /// What there is to say of the remote, when it was made now.
    pub found: Option<Finding>,
    /// The set-up command ran now and did not succeed.
    pub setup_failed: Option<SetupFailed>,
    /// The set-up command ran now and left files that git does not ignore, which holds the checkout where it is.
    pub setup_left_files: bool,
}

impl FloorFolder {
    fn plain(path: PathBuf) -> Self {
        Self {
            path,
            found: None,
            setup_failed: None,
            setup_left_files: false,
        }
    }
}

/// A set-up command, and what says whether Hopper is being stopped. That is asked when the command did not succeed.
pub type FloorSetup<'a> = (Setup<'a>, &'a dyn Fn() -> bool);

/// Lies in the git folder of a checkout from when its set-up command begins until it ends by itself or by its limit.
/// One that is found was cut off.
const SETTING_UP: &str = "hopper-setting-up";

/// The folder a floor over `worksite` works in: its own checkout, or the folder in it that matches the worksite. It is
/// made when it is not there, and `setup` runs in it then. Outside git it is the worksite itself, and so it is before
/// the first commit, and nothing runs there.
pub fn floor_folder(
    ctx: &Context<'_>,
    worksite: &Path,
    floor: &FloorId,
    setup: Option<FloorSetup<'_>>,
) -> Result<FloorFolder, GitError> {
    floor_folder_within(ctx, worksite, floor, setup, SETUP_TIMEOUT)
}

fn floor_folder_within(
    ctx: &Context<'_>,
    worksite: &Path,
    floor: &FloorId,
    setup: Option<FloorSetup<'_>>,
    limit: Duration,
) -> Result<FloorFolder, GitError> {
    if !is_in_repository(ctx, worksite)? {
        return Ok(FloorFolder::plain(worksite.to_owned()));
    }
    let repository = find_repository(ctx, worksite)?;
    let path = path_of(ctx, &repository, floor)?;
    let inside = worksite_inside(ctx, worksite);
    let mut found = None;
    let is_new = !path.exists();
    if is_new {
        let Some(start) = start_of_floor(ctx, &repository)? else {
            return Ok(FloorFolder::plain(worksite.to_owned()));
        };
        let root = ctx.checkouts_for(&repository);
        private_dir(&root)
            .map_err(|e| GitError::new(format!("cannot create {}: {e}", root.display())))?;
        add_worktree(ctx, &repository, &path, &start.base, inside.as_deref())
            .map_err(|error| give_up(ctx, &repository, &path, error))?;
        found = start.found;
    } else if !is_linked_worktree(ctx, &repository, &path).map_err(GitError::new)? {
        return Err(GitError::new(format!(
            "{} is in the way: it is no checkout of this repository. Move it somewhere else",
            path.display()
        )));
    }
    // A folder that exists only in the person's checkout is not in this one.
    let inside = inside.filter(|folder| path.join(folder).is_dir());
    let folder = work_dir(&path, inside.as_deref());
    let marker = setting_up(ctx, &path);
    let cut_off = marker.as_ref().is_some_and(|marker| marker.exists());
    let mut setup_failed = None;
    let mut setup_left_files = false;
    if let Some((setup, stopping)) = setup.filter(|_| is_new || cut_off) {
        // Without the mark a run that is cut off is not seen again, which is no reason to keep the floor waiting.
        if let Some(marker) = &marker {
            let _ = std::fs::write(marker, "");
        }
        let folders = (path.as_path(), folder.as_path());
        let ran = set_up(ctx, &repository, folders, RunsFor::Foreman, setup, limit);
        setup_failed = ran.err().map(|failed| SetupFailed {
            why: failed.message,
            // How it ended does not tell: a service's stop reaches the command too, and a program that was told to stop
            // ends with any code it likes.
            runs_again: marker.is_some() && stopping(),
        });
        // What holds up a refresh, asked as the refresh asks it. One that runs again has not left anything yet.
        let ended = !setup_failed
            .as_ref()
            .is_some_and(|failed| failed.runs_again);
        let status = Git { ctx, dir: &path }.timed(&["status", "--porcelain"], TREE_TIMEOUT);
        setup_left_files = ended && status.code == 0 && !status.stdout.trim().is_empty();
    }
    let runs_again = setup_failed
        .as_ref()
        .is_some_and(|failed| failed.runs_again);
    if let Some(marker) = marker.filter(|_| !runs_again) {
        let _ = std::fs::remove_file(marker);
    }
    Ok(FloorFolder {
        path: folder,
        found,
        setup_failed,
        setup_left_files,
    })
}

/// Where the mark of a running set-up is, in the git folder that only this checkout has.
fn setting_up(ctx: &Context<'_>, checkout: &Path) -> Option<PathBuf> {
    let git = Git { ctx, dir: checkout };
    let out = git.run(&["rev-parse", "--absolute-git-dir"]);
    (out.code == 0).then(|| Path::new(out.stdout.trim()).join(SETTING_UP))
}

/// The names that a floor's checkouts can have, the first one first.
fn names(floor: &FloorId) -> impl DoubleEndedIterator<Item = String> {
    let name = name(floor);
    (1..=MOST_CHECKOUTS).map(move |n| match n {
        1 => name.clone(),
        n => format!("{name}-{n}"),
    })
}

/// The checkout that a floor has now, also when the repository of its worksite is not there any more. Then it is looked
/// for where that repository's checkouts went, by the names of the folders that the worksite was in.
pub fn floor_checkout(ctx: &Context<'_>, worksite: &Path, floor: &FloorId) -> Option<PathBuf> {
    if worksite.is_dir() {
        let repository = find_repository(ctx, worksite).ok()?;
        let path = path_of(ctx, &repository, floor).ok()?;
        return path.exists().then_some(path);
    }
    let roots = worksite.ancestors().filter_map(|folder| {
        let label = folder.file_name()?.to_string_lossy().into();
        Some(ctx.checkouts_for(&Repository {
            main: folder.to_owned(),
            label,
        }))
    });
    // The last one is the one that it works in.
    let mut all = roots.flat_map(|root| names(floor).rev().map(move |name| root.join(name)));
    all.find(|path| home_of(path).is_some())
}

/// Where a floor's checkout is, or is to be. One that was made before another folder was set stays where it is. So does
/// one of another repository, which the worksite was in before the person gave it a clone: the next name is free then.
fn path_of(
    ctx: &Context<'_>,
    repository: &Repository,
    floor: &FloorId,
) -> Result<PathBuf, GitError> {
    let root = ctx.checkouts_for(repository);
    let present = present(ctx, repository)?;
    let names = || names(floor);
    let home = common_dir(ctx, repository)?;
    for name in names() {
        let path = root.join(&name);
        let known = present.has_path(&real(&path)).then_some(path);
        let known = known.or_else(|| present.named(&name));
        if let Some(own) = known.filter(|path| belongs_to(path, &home)) {
            return Ok(own);
        }
    }
    for name in names() {
        let path = root.join(&name);
        // Somebody's own folder is not passed by: whoever asks refuses it with its path.
        if !path.exists() || home_of(&path).is_none() {
            return Ok(path);
        }
    }
    Err(GitError::new(format!(
        "there are {MOST_CHECKOUTS} old checkouts of this Foreman in {}. Remove those that nobody needs",
        root.display()
    )))
}

/// Moves a floor's checkout to the default branch as the remote has it now. One that would lose something stays as it
/// is, and the answer says why. `may_move` is asked last, since fetching can take a while.
pub fn refresh_floor_folder(
    ctx: &Context<'_>,
    worksite: &Path,
    floor: &FloorId,
    may_move: &dyn Fn() -> bool,
) -> Result<Option<LeftBehind>, GitError> {
    if !is_in_repository(ctx, worksite)? {
        return Ok(None);
    }
    let repository = find_repository(ctx, worksite)?;
    let path = path_of(ctx, &repository, floor)?;
    if !is_linked_worktree(ctx, &repository, &path).map_err(GitError::new)? {
        return Ok(None);
    }
    let newest = start_point(ctx, &repository)?;
    let git = Git { ctx, dir: &path };
    let ask = |args: &[&str]| {
        let out = git.timed(args, TREE_TIMEOUT);
        match out.code {
            0 => Ok(out.stdout.trim().to_owned()),
            _ => Err(GitError::new(format!(
                "git {} failed: {}",
                args[0],
                first_line(&out.stderr)
            ))),
        }
    };
    let count = |range: String| {
        let said = ask(&["rev-list", "--count", &range])?;
        said.parse::<u32>()
            .map_err(|e| GitError::new(e.to_string()))
    };
    let by = count(format!("HEAD..{newest}"))?;
    if by == 0 {
        return Ok(None);
    }
    let left = |because| Ok(Some(LeftBehind { by, because }));
    if !ask(&["status", "--porcelain"])?.is_empty() {
        return left(Unsaved::Changes);
    }
    if count(format!("{newest}..HEAD"))? > 0 {
        return left(Unsaved::Commits);
    }
    if !may_move() {
        return Err(GitError::new("somebody works in it"));
    }
    // git itself refuses to write over a change, and with this over an ignored file too.
    ask(&[
        "checkout",
        "--quiet",
        "--no-overwrite-ignore",
        "--detach",
        &newest,
    ])?;
    Ok(None)
}

/// Removes a floor's own checkout as [`super::remove_copy`] does, so nothing in it is lost. `None` when it has none.
pub fn remove_floor_folder(
    ctx: &Context<'_>,
    worksite: &Path,
    floor: &FloorId,
    subagents: Subagents<'_>,
) -> Option<Removed> {
    let repository = find_repository(ctx, worksite).ok()?;
    let path = path_of(ctx, &repository, floor).ok()?;
    let copy = WorkingCopy {
        // Commits that nothing else holds get a branch whose name starts with this.
        branch: format!("job/{}", name(floor)),
        base: String::new(),
        subfolder: None,
        path,
    };
    copy.path
        .exists()
        .then(|| remove_with_subagents(ctx, &repository, &copy, subagents))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::Checkout;
    use crate::git::test_support::*;
    use std::fs;
    use std::sync::Mutex;

    fn floor_folder(
        ctx: &Context<'_>,
        worksite: &Path,
        floor: &FloorId,
    ) -> Result<PathBuf, GitError> {
        super::floor_folder(ctx, worksite, floor, None).map(|folder| folder.path)
    }

    /// Makes or finds the checkout of a worksite of `main_dir` with a set-up command.
    fn set_up_with(s: &Scratch, floor: &FloorId, command: &str, limit: Duration) -> FloorFolder {
        set_up_while(s, floor, command, limit, false)
    }

    fn set_up_while(
        s: &Scratch,
        floor: &FloorId,
        command: &str,
        limit: Duration,
        stopping: bool,
    ) -> FloorFolder {
        let env = [("FROM_THE_SHELL".to_owned(), "yes".to_owned())];
        let stopping = move || stopping;
        let setup: FloorSetup<'_> = (
            Setup {
                command,
                env: &env,
                running: &|_| (),
            },
            &stopping,
        );
        let worksite = s.main_dir.join("areas/team-a");
        let ctx = s.ctx(&SandboxRunner);
        floor_folder_within(&ctx, &worksite, floor, Some(setup), limit).unwrap()
    }

    #[test]
    fn a_new_checkout_is_set_up_once_and_the_command_knows_that_it_is_for_the_foreman() {
        let s = Scratch::new("floor-setup");
        let command = concat!(
            r#"printf '%s|' "$PWD" "$HOPPER_COPY" "$HOPPER_WORK_DIR" "$HOPPER_MAIN" "#,
            r#""$HOPPER_FOREMAN" "$HOPPER_JOB" "$HOPPER_BRANCH" "$FROM_THE_SHELL" >> seen"#
        );
        let limit = Duration::from_secs(20);
        let made = set_up_with(&s, &floor(), command, limit);
        assert_eq!(made.setup_failed, None);
        let top = made.path.ancestors().nth(2).unwrap().to_owned();
        let seen = fs::read_to_string(top.join("seen")).unwrap();
        let (top_text, main) = (top.display(), s.main_dir.display());
        let folder = made.path.display();
        assert_eq!(
            seen,
            format!("{top_text}|{top_text}|{folder}|{main}|1|||yes|")
        );

        // Found again, and brought up to date, it is not run again.
        assert_eq!(set_up_with(&s, &floor(), command, limit).path, made.path);
        assert_eq!(fs::read_to_string(top.join("seen")).unwrap(), seen);
        fs::remove_file(top.join("seen")).unwrap();
        commit_file(&s.peer, "b.txt", "two");
        run_git(&s.peer, &["push", "-q", "origin", "main"]);
        let ctx = s.ctx(&SandboxRunner);
        let refreshed = refresh_floor_folder(&ctx, &s.main_dir, &floor(), &|| true);
        assert_eq!(refreshed, Ok(None));
        set_up_with(&s, &floor(), command, limit);
        assert!(!top.join("seen").exists());
    }

    #[test]
    fn a_set_up_says_when_it_begins_and_ends_and_nothing_where_none_runs() {
        let s = Scratch::new("floor-setup-says");
        let ctx = s.ctx(&SandboxRunner);
        let env = [];
        // The command finds a file if it was told of before it ran.
        let began = s.root.join("began");
        let said = Mutex::new(Vec::new());
        let running = |is: bool| {
            said.lock().unwrap().push(is);
            if is {
                fs::write(&began, "").unwrap();
            }
        };
        let command = format!("test -e '{}'", began.display());
        let setup = Setup {
            command: &command,
            env: &env,
            running: &running,
        };
        let made = super::floor_folder(&ctx, &s.main_dir, &floor(), Some((setup, &|| false)));
        assert_eq!(made.unwrap().setup_failed, None);
        assert_eq!(*said.lock().unwrap(), [true, false]);
        super::floor_folder(&ctx, &s.main_dir, &floor(), Some((setup, &|| false))).unwrap();
        assert_eq!(*said.lock().unwrap(), [true, false]);
    }

    #[test]
    fn a_set_up_that_fails_or_runs_long_leaves_the_checkout_and_says_why() {
        let s = Scratch::new("floor-setup-fails");
        for (number, command, why) in [
            (
                1,
                "touch made; echo no packages >&2; exit 3",
                "(exit 3): no packages",
            ),
            (2, "touch made; sleep 30", "timed out after 200 ms"),
        ] {
            let floor = FloorId::mint(number);
            let made = set_up_with(&s, &floor, command, Duration::from_millis(200));
            let failed = made.setup_failed.expect("it failed");
            assert!(failed.why.ends_with(why), "{}", failed.why);
            assert!(!failed.runs_again);
            assert!(made.path.ancestors().nth(2).unwrap().join("made").exists());
            // It is not run again.
            let again = set_up_with(&s, &floor, "exit 1", Duration::from_secs(20));
            assert_eq!(again.setup_failed, None);
        }
    }

    #[test]
    fn a_set_up_that_leaves_files_git_does_not_ignore_says_so_once() {
        let s = Scratch::new("floor-setup-left");
        let limit = Duration::from_secs(20);
        // What a repository ignores is no matter: it holds no refresh up.
        let exclude = s.main_dir.join(".git/info/exclude");
        fs::write(exclude, "installed\n").unwrap();
        for (number, command, left) in [
            (1, "touch installed", false),
            (2, "touch new-file", true),
            (3, "echo more >> a.txt; exit 1", true),
        ] {
            let floor = FloorId::mint(number);
            let made = set_up_with(&s, &floor, command, limit);
            assert_eq!(made.setup_left_files, left, "{command}");
            assert!(!set_up_with(&s, &floor, command, limit).setup_left_files);
        }
    }

    #[test]
    fn a_set_up_that_fails_while_hopper_is_stopped_is_run_again() {
        let s = Scratch::new("floor-setup-stopped");
        let limit = Duration::from_secs(20);
        // A package manager that is told to stop may end with a failure of its own, as if it had gone wrong by itself.
        let made = set_up_while(&s, &floor(), "exit 1", limit, true);
        let failed = made.setup_failed.expect("it did not end");
        assert!(failed.runs_again, "{}", failed.why);
        let again = set_up_with(&s, &floor(), "touch again", limit);
        assert_eq!(again.setup_failed, None);
        let top = made.path.ancestors().nth(2).unwrap();
        assert!(top.join("again").exists());
        set_up_with(&s, &floor(), "touch third", limit);
        assert!(!top.join("third").exists());
    }

    #[test]
    fn a_set_up_that_is_killed_while_hopper_goes_on_is_not_run_again() {
        let s = Scratch::new("floor-setup-killed");
        let limit = Duration::from_secs(20);
        // As a step that the system ends for the memory it takes.
        let made = set_up_with(&s, &floor(), "sh -c 'kill -KILL $$'; exit $?", limit);
        let failed = made.setup_failed.expect("it failed");
        assert!(failed.why.contains("(exit 137)"), "{}", failed.why);
        assert!(!failed.runs_again);
        set_up_with(&s, &floor(), "touch again", limit);
        assert!(!made.path.ancestors().nth(2).unwrap().join("again").exists());
    }

    #[test]
    fn a_set_up_that_was_cut_off_is_run_again() {
        let s = Scratch::new("floor-setup-cut");
        let limit = Duration::from_secs(20);
        let made = set_up_with(&s, &floor(), "true", limit);
        let ctx = s.ctx(&SandboxRunner);
        // As a server that stopped in the middle of it leaves it.
        fs::write(setting_up(&ctx, &made.path).unwrap(), "").unwrap();
        set_up_with(&s, &floor(), "touch again", limit);
        assert!(made.path.ancestors().nth(2).unwrap().join("again").exists());
        assert!(!setting_up(&ctx, &made.path).unwrap().exists());
    }

    fn floor() -> FloorId {
        FloorId::mint(7)
    }

    #[test]
    fn a_floor_has_one_checkout_of_the_default_branch_for_all_its_life() {
        let s = Scratch::new("floor");
        let ctx = s.ctx(&SandboxRunner);
        // The person is in the middle of something else.
        run_git(&s.main_dir, &["checkout", "-q", "-b", "theirs"]);
        commit_file(&s.main_dir, "a.txt", "theirs");
        fs::write(s.main_dir.join("open.txt"), "open").unwrap();
        let pushed = commit_file(&s.peer, "b.txt", "two");
        run_git(&s.peer, &["push", "-q", "origin", "main"]);

        let worksite = s.main_dir.join("areas/team-a");
        let folder = floor_folder(&ctx, &worksite, &floor()).unwrap();
        assert!(folder.ends_with(format!("floor-{}/areas/team-a", floor())));
        assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), pushed);
        assert_ne!(git_exit(&folder, &["symbolic-ref", "-q", "HEAD"]), 0);
        let status = run_git(&s.main_dir, &["status", "--porcelain"]);
        assert_eq!(status.trim(), "?? open.txt");

        fs::write(folder.join("mine.txt"), "mine").unwrap();
        assert_eq!(floor_folder(&ctx, &worksite, &floor()).unwrap(), folder);
        assert!(folder.join("mine.txt").exists());
        let other = floor_folder(&ctx, &worksite, &FloorId::mint(8)).unwrap();
        assert_ne!(other, folder);

        let top = folder.ancestors().nth(2).unwrap().to_owned();
        fs::remove_dir_all(&top).unwrap();
        assert_eq!(floor_folder(&ctx, &worksite, &floor()).unwrap(), folder);
        assert!(!folder.join("mine.txt").exists());
    }

    #[test]
    fn a_checkout_follows_the_default_branch_and_loses_nothing() {
        let s = Scratch::new("floor-moves");
        let ctx = s.ctx(&SandboxRunner);
        let folder = floor_folder(&ctx, &s.main_dir, &floor()).unwrap();
        let theirs = run_git(&s.main_dir, &["rev-parse", "HEAD"]);
        let head = || run_git(&folder, &["rev-parse", "HEAD"]);
        let push = |file: &str| {
            let commit = commit_file(&s.peer, file, "new");
            run_git(&s.peer, &["push", "-q", "origin", "main"]);
            commit
        };
        let refresh = |may: bool| refresh_floor_folder(&ctx, &s.main_dir, &floor(), &|| may);
        let left = |by, because| Ok(Some(LeftBehind { by, because }));

        assert_eq!(refresh(true), Ok(None));
        let first = push("one.txt");
        assert!(refresh(false).is_err());
        assert_ne!(head(), first);
        assert_eq!(refresh(true), Ok(None));
        assert_eq!(head(), first);

        let second = push("two.txt");
        fs::write(folder.join("open.txt"), "open").unwrap();
        assert_eq!(refresh(true), left(1, Unsaved::Changes));
        assert_eq!(head(), first);
        fs::remove_file(folder.join("open.txt")).unwrap();
        let own = commit_file(&folder, "own.txt", "own");
        assert_eq!(refresh(true), left(1, Unsaved::Commits));
        assert_eq!(head(), own);
        run_git(&folder, &["checkout", "-q", &first]);
        assert_eq!(refresh(true), Ok(None));
        assert_eq!(head(), second);

        // Nobody waits for this one, so a remote that is away is asked once. The next look comes by itself.
        push("three.txt");
        let away = s.root.join("away");
        fs::rename(&s.origin, &away).unwrap();
        let paused = Mutex::new(0);
        let pause = |_| *paused.lock().unwrap() += 1;
        let patient = Context {
            pause: &pause,
            ..s.ctx(&SandboxRunner)
        };
        assert!(refresh_floor_folder(&patient, &s.main_dir, &floor(), &|| true).is_err());
        assert_eq!((head(), *paused.lock().unwrap()), (second, 0));
        fs::rename(&away, &s.origin).unwrap();

        // A file that git was told to ignore, and that somebody else committed.
        let exclude = run_git(&folder, &["rev-parse", "--git-path", "info/exclude"]);
        let exclude = folder.join(exclude.trim());
        fs::create_dir_all(exclude.parent().unwrap()).unwrap();
        fs::write(exclude, "notes.txt\n").unwrap();
        fs::write(folder.join("notes.txt"), "mine").unwrap();
        push("notes.txt");
        assert!(refresh(true).is_err());
        assert_eq!(
            fs::read_to_string(folder.join("notes.txt")).unwrap(),
            "mine"
        );
        assert_eq!(run_git(&s.main_dir, &["rev-parse", "HEAD"]), theirs);
    }

    #[test]
    fn a_removed_checkout_loses_neither_changes_nor_commits() {
        let s = Scratch::new("floor-gone");
        let ctx = s.ctx(&SandboxRunner);
        assert_eq!(
            remove_floor_folder(&ctx, &s.main_dir, &floor(), &|_| None),
            None
        );
        let folder = floor_folder(&ctx, &s.main_dir, &floor()).unwrap();
        let commit = commit_file(&folder, "c.txt", "kept");
        fs::write(folder.join("open.txt"), "open").unwrap();
        let removed = remove_floor_folder(&ctx, &s.main_dir, &floor(), &|_| None).unwrap();
        assert!(!removed.kept && !folder.exists(), "{}", removed.line);
        let patch = fs::read_to_string(removed.patch_path.unwrap()).unwrap();
        assert!(patch.contains("open.txt"));
        let holds = run_git(&s.main_dir, &["branch", "--contains", &commit]);
        assert!(holds.contains("job/floor-"), "{holds}");
    }

    #[test]
    fn before_the_first_commit_a_floor_has_no_checkout_to_refresh_or_remove() {
        let s = Scratch::new("floor-unborn");
        let ctx = s.ctx(&SandboxRunner);
        let fresh = s.root.join("fresh");
        run_git(&s.root, &["init", "-q", "-b", "main", "fresh"]);
        assert_eq!(floor_folder(&ctx, &fresh, &floor()).unwrap(), fresh);
        let env = [];
        let command = "touch ran";
        let setup: FloorSetup<'_> = (
            Setup {
                command,
                env: &env,
                running: &|_| (),
            },
            &|| false,
        );
        let found = super::floor_folder(&ctx, &fresh, &floor(), Some(setup)).unwrap();
        assert_eq!(found, FloorFolder::plain(fresh.clone()));
        assert!(!fresh.join("ran").exists());
        let refreshed = refresh_floor_folder(&ctx, &fresh, &floor(), &|| true);
        assert_eq!(refreshed, Ok(None));
        assert_eq!(remove_floor_folder(&ctx, &fresh, &floor(), &|_| None), None);
        assert!(fresh.join(".git").is_dir());
    }

    #[test]
    fn outside_git_a_floor_works_in_its_worksite() {
        let s = Scratch::new("floor-plain");
        let ctx = s.ctx(&SandboxRunner);
        let plain = s.root.join("plain");
        fs::create_dir(&plain).unwrap();
        assert_eq!(floor_folder(&ctx, &plain, &floor()).unwrap(), plain);
        let env = [];
        let command = "touch ran";
        let setup: FloorSetup<'_> = (
            Setup {
                command,
                env: &env,
                running: &|_| (),
            },
            &|| false,
        );
        let found = super::floor_folder(&ctx, &plain, &floor(), Some(setup)).unwrap();
        assert_eq!(found, FloorFolder::plain(plain.clone()));
        assert!(!plain.join("ran").exists());
        assert_eq!(remove_floor_folder(&ctx, &plain, &floor(), &|_| None), None);
        assert!(plain.is_dir());
    }

    #[test]
    fn a_folder_of_somebody_elses_under_that_name_is_left_alone() {
        let s = Scratch::new("floor-taken");
        let ctx = s.ctx(&SandboxRunner);
        let folder = floor_folder(&ctx, &s.main_dir, &FloorId::mint(8)).unwrap();
        let taken = folder.with_file_name(name(&floor()));
        fs::create_dir_all(&taken).unwrap();
        fs::write(taken.join("x"), "x").unwrap();
        let refused = floor_folder(&ctx, &s.main_dir, &floor()).unwrap_err();
        assert!(refused.message.contains("is in the way"), "{refused}");
        assert!(taken.join("x").exists());
    }

    #[test]
    fn a_floor_stays_where_it_is_when_another_folder_is_set() {
        let s = Scratch::new("floor-set");
        let mut ctx = s.ctx(&SandboxRunner);
        let worksite = s.main_dir.join("areas/team-a");
        let before = floor_folder(&ctx, &worksite, &floor()).unwrap();
        fs::write(before.join("mine.txt"), "mine").unwrap();
        ctx.checkout = Checkout {
            folder: Some(s.root.join("elsewhere")),
            only: Some(Vec::new()),
        };
        assert_eq!(floor_folder(&ctx, &worksite, &floor()).unwrap(), before);

        let other = FloorId::mint(8);
        let folder = floor_folder(&ctx, &worksite, &other).unwrap();
        assert!(folder.starts_with(s.root.join("elsewhere")));
        assert!(folder.join("a.txt").exists());
        assert!(!folder.join("../team-b").exists());
        commit_file(&s.peer, "areas/team-b/b.txt", "newer");
        let pushed = commit_file(&s.peer, "areas/team-a/a.txt", "newer");
        run_git(&s.peer, &["push", "-q", "origin", "main"]);
        let refreshed = refresh_floor_folder(&ctx, &worksite, &other, &|| true);
        assert_eq!(refreshed, Ok(None));
        assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), pushed);
        assert!(!folder.join("../team-b").exists());

        for (id, folder) in [(floor(), before), (other, folder)] {
            let removed = remove_floor_folder(&ctx, &worksite, &id, &|_| None).unwrap();
            assert!(!removed.kept && !folder.exists(), "{}", removed.line);
        }
    }
}
