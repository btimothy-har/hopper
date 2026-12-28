use super::*;
use crate::git::test_support::*;
use crate::git::{close_copy, make_copy, remove_floor_folder};
use hopper_domain::FloorId;
use std::fs;
use std::os::unix::fs::PermissionsExt;

/// Stands for an engine that makes its subagents' copies in `subs`.
fn of_subs(inside: &Path) -> Option<String> {
    let name = inside.file_name()?.to_str()?;
    inside
        .parent()?
        .ends_with("subs")
        .then(|| format!("sub-{name}"))
}

/// A subagent's copy inside another one.
fn sub(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join("subs").join(name);
    let at = path.to_str().unwrap();
    let branch = format!("sub-{name}");
    run_git(folder, &["worktree", "add", "-q", "-b", &branch, at]);
    path
}

fn file_on(s: &Scratch, branch: &str, file: &str) -> String {
    run_git(&s.main_dir, &["show", &format!("{branch}:{file}")])
}

#[test]
fn what_subagents_had_not_committed_is_on_branches_that_the_note_names() {
    let s = Scratch::new("subs-saved");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    let (copy, _) = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
    let outer = sub(&copy.path, "outer");
    let inner = sub(&outer, "inner");
    let idle = sub(&copy.path, "idle");
    let elsewhere = sub(&copy.path, "elsewhere");
    fs::write(outer.join("out.txt"), "out").unwrap();
    fs::write(inner.join("in.txt"), "in").unwrap();
    // The one that it went to has nothing new, and the one that it left has.
    commit_file(&elsewhere, "left.txt", "left");
    run_git(&elsewhere, &["checkout", "-q", "-b", "looked-at", "HEAD~1"]);
    // A hook that refuses, a key that nobody unlocks, and a copy that the engine locked.
    let hook = s.main_dir.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    run_git(&s.main_dir, &["config", "commit.gpgsign", "true"]);
    run_git(&s.main_dir, &["config", "gpg.program", "false"]);
    run_git(&copy.path, &["worktree", "lock", outer.to_str().unwrap()]);

    let (done, _) = close_copy(&ctx, &repository, &copy, &|_| true, &of_subs);

    assert!(!done.kept && !copy.path.exists(), "{}", done.line);
    assert_eq!(file_on(&s, "sub-outer", "out.txt").trim(), "out");
    assert_eq!(file_on(&s, "sub-inner", "in.txt").trim(), "in");
    let mut named = done.subagents.clone();
    named.sort();
    assert_eq!(named, ["sub-elsewhere", "sub-inner", "sub-outer"]);
    let [first, second, last] = &done.subagents[..] else {
        panic!("{:?}", done.subagents);
    };
    let words = format!("not finished is on the branches {first}, {second} and {last}");
    assert!(done.line.contains(&words), "{}", done.line);
    assert_eq!(done.patch_path, None, "{}", done.line);
    let left = run_git(&s.main_dir, &["worktree", "list"]);
    assert_eq!(left.lines().count(), 1, "{left}");
    assert!(!idle.exists());
    // Nothing was done on it, and what it is at has landed.
    let branches = run_git(&s.main_dir, &["branch", "--format=%(refname:short)"]);
    assert!(!branches.contains("sub-idle"), "{branches}");
}

#[test]
fn a_subagents_copy_in_the_persons_own_folder_is_not_touched() {
    let s = Scratch::new("subs-main");
    let ctx = s.ctx(&SandboxRunner);
    let theirs = sub(&s.main_dir, "theirs");
    fs::write(theirs.join("half.txt"), "half").unwrap();
    let main = WorkingCopy {
        path: s.main_dir.clone(),
        branch: "main".into(),
        base: String::new(),
        subfolder: None,
    };

    let (done, _) = close_copy(&ctx, &s.repository("alpha"), &main, &|_| true, &of_subs);

    assert!(done.kept, "{}", done.line);
    let status = run_git(&theirs, &["status", "--porcelain"]);
    assert_eq!(status.trim(), "?? half.txt");
}

#[test]
fn a_subagents_copy_that_cannot_be_saved_stays_with_the_one_around_it() {
    let s = Scratch::new("subs-stuck");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    let (copy, _) = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
    let [stuck, fine] = ["stuck", "fine"].map(|name| {
        let path = sub(&copy.path, name);
        fs::write(path.join("half.txt"), "half").unwrap();
        path
    });
    let own = run_git(&stuck, &["rev-parse", "--absolute-git-dir"]);
    fs::write(Path::new(own.trim()).join("index.lock"), "").unwrap();

    let (done, _) = close_copy(&ctx, &repository, &copy, &|_| true, &of_subs);

    assert!(done.kept, "{}", done.line);
    assert_eq!(fs::read(stuck.join("half.txt")).unwrap(), b"half");
    let at = format!("at {}, and could not be saved", real(&stuck).display());
    assert!(done.line.contains(&at), "{}", done.line);
    assert!(
        done.line.ends_with("is on the branch sub-fine"),
        "{}",
        done.line
    );
    assert!(!fine.exists());
}

/// The git of a server that was killed goes on for a while, in the job's copy or in a subagent's.
#[test]
fn a_copy_whose_index_is_still_being_written_is_saved_once_that_is_over() {
    let s = Scratch::new("subs-busy");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    let (copy, _) = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
    let inner = sub(&copy.path, "inner");
    let locks = [&copy.path, &inner].map(|path| {
        fs::write(path.join("half.txt"), "half").unwrap();
        let own = run_git(path, &["rev-parse", "--absolute-git-dir"]);
        let lock = Path::new(own.trim()).join("index.lock");
        fs::write(&lock, "").unwrap();
        lock
    });
    // The subagent's comes first. Each is over after the second pause.
    let looks = std::sync::Mutex::new(0);
    let pause = |_| {
        let mut looks = looks.lock().unwrap();
        *looks += 1;
        match *looks {
            2 => fs::remove_file(&locks[1]).unwrap(),
            4 => fs::remove_file(&locks[0]).unwrap(),
            _ => {}
        }
    };
    let ctx = Context {
        pause: &pause,
        ..ctx
    };

    let (done, _) = close_copy(&ctx, &repository, &copy, &|_| true, &of_subs);

    assert!(!done.kept && !copy.path.exists(), "{}", done.line);
    assert_eq!(file_on(&s, "sub-inner", "half.txt"), "half");
    let patch = fs::read_to_string(done.patch_path.unwrap()).unwrap();
    assert!(patch.contains("+half"), "{patch}");
    assert_eq!(*looks.lock().unwrap(), 4);
}

/// The job's own history does not have it, and the default branch does.
#[test]
fn a_branch_that_goes_since_its_work_has_landed_is_not_named() {
    let s = Scratch::new("subs-landed");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    let (copy, _) = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
    let [landed, open] = ["landed", "open"].map(|name| sub(&copy.path, name));
    commit_file(&landed, "landed.txt", "landed");
    run_git(&landed, &["push", "-q", "origin", "HEAD:main"]);
    fs::write(open.join("half.txt"), "half").unwrap();

    let (done, deleted) = close_copy(&ctx, &repository, &copy, &|_| true, &of_subs);

    assert!(
        deleted.iter().any(|(name, _)| name == "sub-landed"),
        "{deleted:?}"
    );
    assert!(!done.line.contains("sub-landed"), "{}", done.line);
    assert!(
        done.line.ends_with("is on the branch sub-open"),
        "{}",
        done.line
    );
    assert_eq!(done.subagents, ["sub-open"]);
}

#[test]
fn ignored_files_that_go_with_a_subagents_copy_are_told_of() {
    let s = Scratch::new("subs-ignored");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    let (copy, _) = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
    let exclude = s.main_dir.join(".git/info/exclude");
    fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    fs::write(exclude, "*.log\n").unwrap();
    for name in ["one", "two"] {
        fs::write(sub(&copy.path, name).join("result.log"), "42").unwrap();
    }

    let (done, _) = close_copy(&ctx, &repository, &copy, &|_| true, &of_subs);

    let words = "; 2 ignored file(s) or folder(s) went with the working copies of its subagents";
    assert!(!done.kept && done.line.contains(words), "{}", done.line);
}

/// Whatever the engine does not call its own is somebody's.
#[test]
fn another_worktree_inside_is_left_alone() {
    let s = Scratch::new("subs-other");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    let (copy, _) = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
    let theirs = sub(&copy.path, "theirs");
    fs::write(theirs.join("half.txt"), "half").unwrap();

    let (done, _) = close_copy(&ctx, &repository, &copy, &|_| true, &|_| None);

    assert!(done.kept, "{}", done.line);
    let status = run_git(&theirs, &["status", "--porcelain"]);
    assert_eq!(status.trim(), "?? half.txt");
}

#[test]
fn a_closed_floor_saves_what_its_subagents_left_too() {
    let s = Scratch::new("subs-floor");
    let ctx = s.ctx(&SandboxRunner);
    let floor: FloorId = FloorId::mint(7);
    let folder = crate::git::floor_folder(&ctx, &s.main_dir, &floor, None).unwrap();
    let copy = sub(&folder.path, "one");
    fs::write(copy.join("half.txt"), "half").unwrap();

    let done = remove_floor_folder(&ctx, &s.main_dir, &floor, &of_subs).unwrap();

    assert!(!done.kept && !folder.path.exists(), "{}", done.line);
    assert_eq!(file_on(&s, "sub-one", "half.txt").trim(), "half");
    assert_eq!(done.subagents, ["sub-one"]);
}
