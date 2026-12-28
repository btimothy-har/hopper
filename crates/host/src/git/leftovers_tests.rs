use super::*;
use crate::git::close_copy;
use crate::git::test_support::{SandboxRunner, Scratch, commit_file, make_copy, run_git};

const LONG: Duration = Duration::from_secs(1_000_000_000);

struct Case(Scratch);

impl Case {
    fn new(tag: &str) -> Self {
        Self(Scratch::new(tag))
    }

    fn git(&self, args: &[&str]) -> String {
        run_git(&self.0.main_dir, args)
    }

    fn with<T>(&self, work: impl FnOnce(&Context<'_>, &Repository) -> T) -> T {
        let runner = SandboxRunner;
        work(&self.0.ctx(&runner), &self.0.repository("alpha"))
    }

    fn branch(&self, name: &str, since: SystemTime) -> Result<Cleared, GitError> {
        self.with(|ctx, repository| clear_branch(ctx, repository, name, since))
    }

    fn tree(&self, path: &Path, since: SystemTime) -> Result<Cleared, GitError> {
        self.with(|ctx, repository| clear_worktree(ctx, repository, path, since))
    }

    fn present(&self) -> Present {
        self.with(present).expect("git answers")
    }

    fn add(&self, name: &str, more: &[&str]) -> PathBuf {
        let path = self.0.root.join(name);
        let mut args = vec!["worktree", "add", "-q", path.to_str().expect("a path")];
        args.extend_from_slice(more);
        self.git(&args);
        path
    }
}

fn later() -> SystemTime {
    SystemTime::now() + LONG
}

fn earlier() -> SystemTime {
    SystemTime::now() - LONG
}

#[test]
fn an_unused_branch_goes_and_its_last_commit_stays_for_a_while() {
    let case = Case::new("left-branch");
    case.git(&["switch", "-qc", "one"]);
    let tip = commit_file(&case.0.main_dir, "one.txt", "one");
    // It is checked out here, then nowhere.
    assert_eq!(case.branch("one", later()), Ok(Cleared::InUse));
    case.git(&["switch", "-q", "main"]);
    assert!(matches!(
        case.branch("one", earlier()),
        Ok(Cleared::Used(_))
    ));
    assert!(case.present().has_branch("one"));

    let Ok(Cleared::Branch { kept }) = case.branch("one", later()) else {
        panic!("it goes");
    };
    assert!(!case.present().has_branch("one"));
    case.git(&["branch", "back", &kept]);
    assert_eq!(case.git(&["rev-parse", "back"]), tip);
    let forget = |name: &str| case.with(|ctx, repository| forget_kept(ctx, repository, name));
    assert!(forget("refs/heads/back").is_err());
    assert_eq!(forget(&kept), Ok(()));
    assert_eq!(case.git(&["for-each-ref", "refs/hopper"]), "");
    assert!(case.branch("one", later()).is_err());
}

#[test]
fn moving_an_old_commit_onto_a_branch_counts_as_using_it() {
    let case = Case::new("left-reflog");
    let env = [("GIT_COMMITTER_DATE", "2020-01-01T00:00:00Z".to_owned())];
    let runner = SandboxRunner;
    let ctx = case.0.ctx(&runner);
    let git = Git {
        ctx: &ctx,
        dir: &case.0.main_dir,
    };
    let old = git.exec(
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit-tree",
            "HEAD^{tree}",
            "-m",
            "old",
        ],
        None,
        &env,
    );
    case.git(&["branch", "one", old.stdout.trim()]);
    let since = SystemTime::now() - Duration::from_secs(3600);
    assert!(matches!(case.branch("one", since), Ok(Cleared::Used(_))));
}

#[test]
fn while_the_remote_is_away_nobody_guesses_which_branch_is_the_default() {
    let case = Case::new("left-guess");
    run_git(&case.0.peer, &["push", "-q", "origin", "main:trunk"]);
    run_git(
        &case.0.origin,
        &["symbolic-ref", "HEAD", "refs/heads/trunk"],
    );
    case.git(&["fetch", "-q"]);
    case.git(&["remote", "set-head", "origin", "-d"]);
    case.git(&["branch", "-q", "trunk", "origin/trunk"]);
    fs::rename(&case.0.origin, case.0.root.join("away")).expect("moves");
    assert!(case.branch("trunk", later()).is_err());
    assert!(case.present().has_branch("trunk"));
}

#[test]
fn the_default_branch_stays() {
    let case = Case::new("left-main");
    case.git(&["switch", "-qc", "one"]);
    assert_eq!(case.branch("main", later()), Ok(Cleared::InUse));
    case.git(&["remote", "rename", "origin", "upstream"]);
    assert_eq!(case.branch("main", later()), Ok(Cleared::InUse));
    case.git(&["remote", "remove", "upstream"]);
    assert_eq!(case.branch("main", later()), Ok(Cleared::InUse));
}

#[test]
fn without_a_remote_the_branch_that_is_checked_out_makes_no_other_one_unused() {
    let case = Case::new("left-trunk");
    case.git(&["remote", "remove", "origin"]);
    case.git(&["branch", "-m", "main", "trunk"]);
    case.git(&["switch", "-qc", "one"]);
    assert!(case.branch("trunk", later()).is_err());
    assert!(case.present().has_branch("trunk"));
}

#[test]
fn an_unused_worktree_goes_and_nothing_in_it_is_lost() {
    let case = Case::new("left-tree");
    let tree = case.add("tree", &["--detach"]);
    let loose = commit_file(&tree, "loose.txt", "loose");
    fs::write(tree.join("open.txt"), "open").expect("writes");
    let past = SystemTime::now() - Duration::from_secs(5);
    assert!(matches!(case.tree(&tree, past), Ok(Cleared::Used(_))));

    case.git(&["worktree", "lock", tree.to_str().expect("a path")]);
    assert_eq!(case.tree(&tree, later()), Ok(Cleared::InUse));
    case.git(&["worktree", "unlock", tree.to_str().expect("a path")]);
    let inner = case.add("tree/noise.log", &["--detach"]);
    assert_eq!(case.tree(&tree, later()), Ok(Cleared::InUse));
    fs::write(inner.join("x"), "x").expect("writes");
    assert_eq!(
        case.tree(&inner, later()),
        Ok(Cleared::Worktree { branch: None })
    );

    let Ok(Cleared::Worktree {
        branch: Some(branch),
    }) = case.tree(&tree, later())
    else {
        panic!("it goes");
    };
    assert!(!tree.exists());
    assert_eq!(case.git(&["rev-parse", &branch]), loose);
    let patches = fs::read_dir(case.0.copies.join("alpha")).expect("patches");
    let saved: Vec<String> = patches
        .flatten()
        .map(|entry| fs::read_to_string(entry.path()).expect("a patch"))
        .collect();
    assert_eq!(saved.len(), 2, "each has its own");
    assert!(saved.iter().any(|patch| patch.contains("open.txt")));
    // The person's own checkout is no leftover.
    assert!(case.tree(&case.0.main_dir, later()).is_err());
}

#[test]
fn a_worktree_that_somebody_moved_or_made_anew_is_theirs() {
    let case = Case::new("left-moved");
    let tree = case.add("tree", &["--detach"]);
    let made = SystemTime::now();
    assert!(case.present().has_worktree(&tree, made));
    // Another one in its place, long after.
    assert!(!case.present().has_worktree(&tree, made - LONG));
    let to = case.0.root.join("moved");
    let words = ["worktree", "move", "tree", "moved"];
    run_git(
        &case.0.main_dir,
        &[
            "-C",
            "..",
            "--git-dir=alpha/.git",
            words[0],
            words[1],
            words[2],
            words[3],
        ],
    );
    assert!(!case.present().has_worktree(&tree, made));
    assert!(to.exists());
}

#[test]
fn a_worktree_whose_folder_was_deleted_no_longer_holds_its_branch() {
    let case = Case::new("left-gone");
    let tree = case.add("disk/tree", &["-b", "one"]);
    let disk = case.0.root.join("disk");
    let away = case.0.root.join("away");
    // The whole disk is not there now.
    fs::rename(&disk, &away).expect("moves");
    assert_eq!(case.tree(&tree, later()), Ok(Cleared::InUse));
    assert_eq!(case.branch("one", later()), Ok(Cleared::InUse));
    fs::rename(&away, &disk).expect("moves");
    fs::remove_dir_all(&tree).expect("deletes");
    assert!(case.present().has_worktree(&tree, earlier()));
    assert_eq!(
        case.tree(&tree, later()),
        Ok(Cleared::Worktree { branch: None })
    );
    assert!(matches!(
        case.branch("one", later()),
        Ok(Cleared::Branch { .. })
    ));
}

#[test]
fn git_knows_the_new_name_of_a_branch() {
    let case = Case::new("left-renamed");
    case.git(&["branch", "one"]);
    case.git(&["branch", "one-more"]);
    let new = |old: &str| case.with(|ctx, repository| renamed(ctx, repository, old));
    assert_eq!(new("one"), None);
    case.git(&["branch", "-m", "one", "uno"]);
    assert_eq!(new("one").as_deref(), Some("uno"));
    assert_eq!(new("one-more"), None);
    case.git(&["branch", "-D", "uno"]);
    assert_eq!(new("one"), None);
}

#[test]
fn a_closed_copy_takes_its_branch_along_only_when_the_work_has_landed() {
    let case = Case::new("left-close");
    let make = || {
        case.with(|ctx, repository| make_copy(ctx, repository, &repository.main, None))
            .expect("a copy")
    };
    let close = |copy: &WorkingCopy, ours: bool| {
        case.with(|ctx, repository| close_copy(ctx, repository, copy, &|_| ours, &|_| None))
    };
    let open = make();
    commit_file(&open.path, "a.txt", "not there");
    let (removed, deleted) = close(&open, true);
    assert!(
        removed.line.contains(&format!("{} stays", open.branch)),
        "{}",
        removed.line
    );
    assert_eq!(deleted, []);

    // The operator went on under another name, and that landed.
    for ours in [false, true] {
        let copy = make();
        run_git(&copy.path, &["switch", "-qc", "named"]);
        commit_file(&copy.path, &format!("{ours}.txt"), "there");
        run_git(&copy.path, &["push", "-q", "origin", "HEAD:main"]);
        let (removed, deleted) = close(&copy, ours);
        let gone: Vec<&str> = deleted.iter().map(|(name, _)| name.as_str()).collect();
        if ours {
            assert_eq!(gone, [copy.branch.as_str(), "named"], "{}", removed.line);
        } else {
            assert_eq!(gone, [copy.branch.as_str()], "{}", removed.line);
            assert!(removed.line.contains("named stays"), "{}", removed.line);
            case.git(&["branch", "-D", "named"]);
        }
        assert!(!removed.kept && !copy.path.exists());
    }
}

#[test]
fn a_copy_stays_while_another_worktree_is_inside_it() {
    let case = Case::new("left-inside");
    let copy = case
        .with(|ctx, repository| make_copy(ctx, repository, &repository.main, None))
        .expect("a copy");
    let inner = copy.path.join("noise.log");
    case.git(&[
        "worktree",
        "add",
        "-q",
        "--detach",
        inner.to_str().expect("a path"),
    ]);
    fs::write(inner.join("open.txt"), "open").expect("writes");
    let (removed, deleted) =
        case.with(|ctx, repository| close_copy(ctx, repository, &copy, &|_| true, &|_| None));
    assert!(
        removed.kept && removed.line.contains("is inside it"),
        "{}",
        removed.line
    );
    assert!(deleted.is_empty() && inner.join("open.txt").exists());
}
