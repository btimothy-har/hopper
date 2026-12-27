use super::*;
use crate::Random;
use crate::git::fetch::start_point;
use crate::git::locks::{is_fetching, with_fetch_lock};
use crate::git::test_support::{make_copy, *};
use crate::git::{ANSWERS_WITHIN, NETWORK_TIMEOUT};
use crate::git::{Checkout, has_remote, remove_copy};
use crate::run::{CommandRunner, RunOptions};
use hopper_domain::FloorId;
use hopper_domain::fleet::{Known, OtherDefault, Unreached};
use std::collections::HashSet;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Barrier, Mutex, mpsc};
use std::thread;
use std::time::Instant;

#[test]
fn copies_are_filed_by_label_inside_the_copies_folder() {
    let s = Scratch::new("sub");
    assert_eq!(
        subfolder_of(&s.main_dir, &s.main_dir.join("areas/team-a")),
        Some("areas/team-a".into())
    );
    assert_eq!(subfolder_of(&s.main_dir, &s.main_dir), None);
    assert_eq!(subfolder_of(&s.main_dir, &s.root.join("other")), None);
    let ctx = s.ctx(&SandboxRunner);
    for (label, folder) in [("..My Repo/Name!!", "My-Repo-Name-"), ("...", "repository")] {
        let copy = make_copy(&ctx, &s.repository(label), &s.main_dir, None).unwrap();
        assert_eq!(copy.path.parent(), Some(s.copies.join(folder).as_path()));
    }
}

#[test]
fn full_copy_fetches_origin_tip_preserves_ssh_command_and_handles_nested_subfolder() {
    let s = Scratch::new("plain");
    let pushed = commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    run_git(
        &s.main_dir,
        &["config", "core.sshCommand", "ssh -i /custom/key"],
    );
    let runner = Intercept::new(|_, _, _| None);
    let copy = s.make(&runner, &s.main_dir.join("areas/team-a")).unwrap();
    assert_eq!(copy.base, "refs/remotes/origin/main");
    assert_eq!(copy.subfolder.as_deref(), Some("areas/team-a"));
    assert_eq!(
        run_git(&copy.path, &["symbolic-ref", "--short", "HEAD"]),
        copy.branch
    );
    assert_eq!(run_git(&copy.path, &["rev-parse", "HEAD"]), pushed);
    assert_ne!(
        git_exit(
            &copy.path,
            &["config", "--get", &format!("branch.{}.remote", copy.branch)]
        ),
        0
    );
    assert_ne!(
        git_exit(
            &copy.path,
            &["config", "--get", &format!("branch.{}.merge", copy.branch)]
        ),
        0
    );
    let calls = runner.calls.lock().unwrap();
    assert!(calls.iter().any(|(p, a, e, t)| {
        p == "git"
            && a.contains(&"fetch".into())
            && *t == Some(NETWORK_TIMEOUT)
            && e.iter()
                .any(|(k, v)| k == "GIT_SSH_COMMAND" && v == "ssh -i /custom/key -o BatchMode=yes")
            && e.iter().any(|(k, v)| k == "LC_ALL" && v == "C")
    }));

    let untracked_sub = s.main_dir.join("areas/only-local");
    fs::create_dir_all(&untracked_sub).unwrap();
    assert_eq!(
        s.make(&SandboxRunner, &untracked_sub).unwrap().subfolder,
        None
    );
}

#[test]
fn an_origin_or_the_only_remote_is_the_remote_and_a_broken_answer_is_no_no() {
    let s = Scratch::new("remote");
    let repository = s.repository("r");
    let git = Intercept::new(|_, _, _| None);
    assert_eq!(has_remote(&s.ctx(&git), &repository), Ok(true));
    let broken = Intercept::new(|_, _, _| Some(cmd_out(128, "", "fatal: bad config\n")));
    assert!(has_remote(&s.ctx(&broken), &repository).is_err());
    for (what, change, expected) in [
        ("alone", &["rename", "origin", "upstream"][..], true),
        ("one of two", &["add", "fork", "/nowhere"], false),
        ("beside an origin", &["rename", "fork", "origin"], true),
        ("alone again", &["remove", "origin"], true),
        ("none", &["remove", "upstream"], false),
    ] {
        run_git(&s.main_dir, &[&["remote"], change].concat());
        assert_eq!(
            has_remote(&s.ctx(&git), &repository),
            Ok(expected),
            "{what}"
        );
    }
}

#[test]
fn a_start_asks_the_remote_in_quiet_cleans_up_after_a_hook_and_falls_back_to_local_names() {
    let s = Scratch::new("startpt");
    run_git(&s.main_dir, &["remote", "set-head", "origin", "-d"]);
    let ls_trace = Intercept::new(|_, _, _| None);
    assert_eq!(
        s.make(&ls_trace, &s.main_dir).unwrap().base,
        "refs/remotes/origin/main"
    );
    assert!(ls_trace.calls.lock().unwrap().iter().any(|(p, a, e, t)| {
        p == "git"
            && a.contains(&"ls-remote".into())
            && *t == Some(NETWORK_TIMEOUT)
            && e.iter()
                .any(|(k, v)| k == "GIT_SSH_COMMAND" && v.contains("-o BatchMode=yes"))
    }));

    run_git(&s.main_dir, &["remote", "set-head", "origin", "-d"]);
    let fails = Intercept::new(|p, a, _| {
        (p == "git" && a.contains(&"ls-remote"))
            .then(|| cmd_out(128, "", "warning: noise\nfatal: auth refused\n"))
    });
    assert!(
        s.make(&fails, &s.main_dir)
            .unwrap_err()
            .message
            .starts_with("git could not fetch from origin: fatal: auth refused. ")
    );

    // Real failing post-checkout hook leaves no folder and no worktree registration.
    let hooks = s.root.join("fail-hooks");
    fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("post-checkout");
    fs::write(&hook, "#!/bin/sh\necho 'fatal: hook boom' >&2\nexit 1\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    run_git(
        &s.main_dir,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    let wt_before = fs::read_dir(s.copies.join("alpha")).unwrap().count();
    let err = s.make(&SandboxRunner, &s.main_dir).unwrap_err();
    assert!(err.message.contains("git worktree add") && err.message.contains("fatal: hook boom"));
    assert_eq!(
        fs::read_dir(s.copies.join("alpha")).unwrap().count(),
        wt_before
    );
    let wt_count = run_git(&s.main_dir, &["worktree", "list", "--porcelain"])
        .lines()
        .filter(|l| l.starts_with("worktree "))
        .count();
    assert_eq!(wt_count, wt_before + 1);
    let branches = run_git(&s.main_dir, &["branch", "--list", "job/*"]);
    assert_eq!(branches.lines().count(), wt_before);
    run_git(&s.main_dir, &["config", "--unset", "core.hooksPath"]);

    run_git(&s.main_dir, &["remote", "remove", "origin"]);
    assert_eq!(
        s.make(&SandboxRunner, &s.main_dir).unwrap().base,
        "refs/heads/main"
    );
    run_git(&s.main_dir, &["branch", "-m", "main", "master"]);
    assert_eq!(
        s.make(&SandboxRunner, &s.main_dir).unwrap().base,
        "refs/heads/master"
    );
}

/// A repository of its own, with nothing in it, instead of the clone.
fn fresh(tag: &str) -> Scratch {
    let mut s = Scratch::new(tag);
    s.main_dir = s.root.join("fresh");
    run_git(&s.root, &["init", "-q", "-b", "main", "fresh"]);
    s
}

/// An origin that nothing was pushed to.
fn with_empty_origin(s: &Scratch) {
    run_git(
        &s.root,
        &["init", "-q", "--bare", "-b", "main", "empty.git"],
    );
    let empty = s.root.join("empty.git");
    let add = ["remote", "add", "origin", empty.to_str().unwrap()];
    run_git(&s.main_dir, &add);
}

/// A floor's folder where nothing is to be set up.
fn floor_folder(
    ctx: &Context<'_>,
    worksite: &Path,
    floor: &FloorId,
) -> Result<(PathBuf, Option<Finding>), GitError> {
    let made = crate::git::floor_folder(ctx, worksite, floor, None)?;
    Ok((made.path, made.found))
}

/// Where a floor's checkout and a job's copy start, by their commit, and what each is told of the remote. `pause` runs
/// before a remote is asked again.
fn starts(s: &Scratch, pause: &(dyn Fn(Duration) + Sync)) -> [(String, Option<Finding>); 2] {
    let ctx = Context {
        pause,
        ..s.ctx(&SandboxRunner)
    };
    let (floor, of_floor) = floor_folder(&ctx, &s.main_dir, &FloorId::mint(7)).unwrap();
    let made = crate::git::make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None);
    let (copy, of_job) = made.unwrap();
    let head = |folder: &Path| run_git(folder, &["rev-parse", "HEAD"]);
    [(head(&floor), of_floor), (head(&copy.path), of_job)]
}

fn unreached(s: &Scratch, from: Known) -> Option<Finding> {
    let origin = s.origin.display();
    Some(Finding::Unreached(Unreached {
        remote: "origin".into(),
        why: format!("fatal: '{origin}' does not appear to be a git repository"),
        from,
    }))
}

/// What is said of a remote that gave no answer.
fn away(found: Option<Finding>) -> Unreached {
    match found {
        Some(Finding::Unreached(unreached)) => unreached,
        other => panic!("the remote is not away: {other:?}"),
    }
}

/// `develop` is on the remote and is its default branch now. Answers with the newest commit of `main`.
fn moved_to_develop(s: &Scratch) -> String {
    let newest = commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    run_git(&s.peer, &["switch", "-qc", "develop"]);
    commit_file(&s.peer, "c.txt", "three");
    run_git(&s.peer, &["push", "-q", "origin", "develop"]);
    run_git(&s.origin, &["symbolic-ref", "HEAD", "refs/heads/develop"]);
    newest
}

#[test]
fn a_start_goes_on_from_the_recorded_branch_and_says_that_the_remote_has_another_default() {
    let s = Scratch::new("moved-default");
    let newest = moved_to_develop(&s);
    let other = OtherDefault {
        remote: "origin".into(),
        from: "main".into(),
        to: "develop".into(),
    };
    let expected = (newest, Some(Finding::OtherDefault(other)));
    assert_eq!(starts(&s, &|_| {}), [expected.clone(), expected]);
    let record = run_git(&s.main_dir, &["symbolic-ref", "refs/remotes/origin/HEAD"]);
    assert_eq!(record, "refs/remotes/origin/main");
}

#[test]
fn a_remote_that_does_not_name_its_default_soon_holds_up_neither_the_start_nor_others() {
    let s = Scratch::new("silent-default");
    let newest = moved_to_develop(&s);
    let asked = Mutex::new(Vec::new());
    let silent = Intercept::new(|_, args, options| {
        args.contains(&"ls-remote").then(|| {
            let is_held = is_fetching(&s.main_dir);
            asked.lock().unwrap().push((options.timeout, is_held));
            cmd_out(124, "", "")
        })
    });
    let ctx = s.ctx(&silent);
    let made = crate::git::make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None);
    let (copy, found) = made.unwrap();
    assert_eq!(run_git(&copy.path, &["rev-parse", "HEAD"]), newest);
    assert_eq!(found, None);
    assert_eq!(asked.into_inner().unwrap(), [(Some(ANSWERS_WITHIN), false)]);
}

#[test]
fn a_start_that_already_follows_the_new_default_branch_says_nothing_of_it() {
    let s = Scratch::new("renamed-default");
    moved_to_develop(&s);
    run_git(&s.origin, &["branch", "-D", "main"]);
    let newest = (run_git(&s.peer, &["rev-parse", "HEAD"]), None);
    assert_eq!(starts(&s, &|_| {}), [newest.clone(), newest]);
}

#[test]
fn a_remote_that_comes_back_during_a_start_is_not_missed() {
    let s = Scratch::new("drop");
    let newest = commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    let away = s.root.join("away");
    for pauses in [1, 2] {
        fs::rename(&s.origin, &away).unwrap();
        let left = Mutex::new(pauses);
        let comes_back = |_| {
            let mut left = left.lock().unwrap();
            *left -= 1;
            if *left == 0 {
                fs::rename(&away, &s.origin).unwrap();
            }
        };
        let ctx = Context {
            pause: &comes_back,
            ..s.ctx(&SandboxRunner)
        };
        let floor = floor_folder(&ctx, &s.main_dir, &FloorId::mint(pauses)).unwrap();
        assert_eq!(run_git(&floor.0, &["rev-parse", "HEAD"]), newest);
        assert_eq!(floor.1, None, "after {pauses}");

        run_git(
            &s.main_dir,
            &["update-ref", "refs/remotes/origin/main", "main"],
        );
        fs::rename(&s.origin, &away).unwrap();
        *left.lock().unwrap() = pauses;
        let made = crate::git::make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None);
        let (copy, unreached) = made.unwrap();
        assert_eq!(run_git(&copy.path, &["rev-parse", "HEAD"]), newest);
        assert_eq!(unreached, None, "after {pauses}");
        run_git(
            &s.main_dir,
            &["update-ref", "refs/remotes/origin/main", "main"],
        );
    }
}

#[test]
fn a_remote_that_stays_away_leaves_what_was_fetched_last() {
    let s = Scratch::new("stays-away");
    let known = run_git(&s.main_dir, &["rev-parse", "HEAD"]);
    commit_file(&s.main_dir, "b.txt", "not pushed");
    fs::rename(&s.origin, s.root.join("away")).unwrap();
    let paused = Mutex::new(Vec::new());
    let found = starts(&s, &|pause| paused.lock().unwrap().push(pause.as_secs()));
    let expected = (known, unreached(&s, Known::Fetched));
    assert_eq!(found, [expected.clone(), expected]);
    assert_eq!(paused.into_inner().unwrap(), [2, 5, 2, 5]);
}

#[test]
fn a_remote_that_was_never_fetched_and_is_away_leaves_the_local_default_branch() {
    let s = with_origin_by_hand("never-fetched");
    let local = commit_file(&s.main_dir, "b.txt", "not pushed");
    run_git(&s.main_dir, &["switch", "-qc", "topic"]);
    commit_file(&s.main_dir, "c.txt", "something else");
    fs::rename(&s.origin, s.root.join("away")).unwrap();
    let expected = (local, unreached(&s, Known::Local("main".into())));
    assert_eq!(starts(&s, &|_| {}), [expected.clone(), expected]);
}

#[test]
fn others_reach_the_repository_while_a_start_waits_for_its_remote() {
    let s = Scratch::new("pause");
    fs::rename(&s.origin, s.root.join("away")).unwrap();
    let held = Mutex::new(Vec::new());
    let look = |_| held.lock().unwrap().push(is_fetching(&s.main_dir));
    starts(&s, &look);
    assert_eq!(held.into_inner().unwrap(), [false; 4]);
}

#[test]
fn a_start_that_waited_for_another_does_not_ask_again_when_its_time_is_over() {
    let s = Scratch::new("waited");
    fs::rename(&s.origin, s.root.join("away")).unwrap();
    let (begun, late) = (Instant::now(), AtomicBool::new(false));
    let clock = || begun + Duration::from_secs(if late.load(Ordering::SeqCst) { 15 } else { 0 });
    let tries = Intercept::new(|_, _, _| None);
    thread::scope(|scope| {
        // Another start has the repository while this one pauses, and its remote hangs.
        let pause = |_| {
            let (has_it, waits) = mpsc::channel();
            let (main, late) = (&s.main_dir, &late);
            scope.spawn(move || {
                with_fetch_lock(main, |_| {
                    has_it.send(()).unwrap();
                    thread::sleep(Duration::from_millis(100));
                    late.store(true, Ordering::SeqCst);
                });
            });
            waits.recv().unwrap();
        };
        let ctx = Context {
            pause: &pause,
            clock: &clock,
            ..s.ctx(&tries)
        };
        let made = crate::git::make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None);
        assert_eq!(made.unwrap().1, unreached(&s, Known::Fetched));
    });
    let calls = tries.git_calls();
    let fetches = calls.iter().filter(|call| call.contains(&"fetch".into()));
    assert_eq!(fetches.count(), 1);
}

#[test]
fn a_remote_that_comes_back_after_the_last_pause_is_not_missed() {
    let s = Scratch::new("last-moment");
    let newest = commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    let away = s.root.join("away");
    // The first question whether it is there at all comes after the last try.
    let git = Intercept::new(|_, args, _| {
        if args.contains(&"ls-remote") && away.exists() {
            fs::rename(&away, &s.origin).unwrap();
        }
        None
    });
    let ctx = s.ctx(&git);
    fs::rename(&s.origin, &away).unwrap();
    let (floor, of_floor) = floor_folder(&ctx, &s.main_dir, &FloorId::mint(7)).unwrap();
    let back = ["update-ref", "refs/remotes/origin/main", "main"];
    run_git(&s.main_dir, &back);
    fs::rename(&s.origin, &away).unwrap();
    let made = crate::git::make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None);
    let (copy, of_job) = made.unwrap();
    for (folder, unreached) in [(floor, of_floor), (copy.path, of_job)] {
        assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), newest);
        assert_eq!(unreached, None);
    }
}

#[test]
fn what_another_start_fetched_meanwhile_is_new_enough_when_the_time_is_over() {
    let s = Scratch::new("meanwhile");
    let newest = commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    let away = s.root.join("away");
    fs::rename(&s.origin, &away).unwrap();
    let (begun, seconds) = (Instant::now(), AtomicU64::new(0));
    let clock = || begun + Duration::from_secs(seconds.load(Ordering::SeqCst));
    let pause = |_| {
        fs::rename(&away, &s.origin).unwrap();
        seconds.store(10, Ordering::SeqCst);
        let other = Context {
            clock: &clock,
            ..s.ctx(&SandboxRunner)
        };
        start_point(&other, &s.repository("alpha")).unwrap();
        fs::rename(&s.origin, &away).unwrap();
        seconds.store(17, Ordering::SeqCst);
    };
    let ctx = Context {
        pause: &pause,
        clock: &clock,
        ..s.ctx(&SandboxRunner)
    };
    let made = crate::git::make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None);
    let (copy, unreached) = made.unwrap();
    assert_eq!(run_git(&copy.path, &["rev-parse", "HEAD"]), newest);
    assert_eq!(unreached, None);
}

/// A repository that was made here, with an origin added by hand.
fn with_origin_by_hand(tag: &str) -> Scratch {
    let s = Scratch::new(tag);
    run_git(&s.main_dir, &["remote", "remove", "origin"]);
    let origin = s.origin.to_str().unwrap();
    run_git(&s.main_dir, &["remote", "add", "origin", origin]);
    s
}

#[test]
fn no_branch_of_an_origin_that_is_away_is_taken_for_its_default_one_without_a_record() {
    let clone_of_one = |tag, branch| {
        let mut s = Scratch::new(tag);
        run_git(&s.peer, &["push", "-q", "origin", "main:other"]);
        run_git(&s.origin, &["symbolic-ref", "HEAD", "refs/heads/other"]);
        let origin = s.origin.to_str().unwrap();
        let one = ["clone", "-q", "--single-branch", "--branch", branch];
        run_git(&s.root, &[&one[..], &[origin, "one"]].concat());
        s.main_dir = s.root.join("one");
        s
    };
    let pushed = clone_of_one("no-record-pushed", "main");
    commit_file(&pushed.main_dir, "b.txt", "two");
    run_git(&pushed.main_dir, &["push", "-q", "origin", "main"]);
    let topic = with_origin_by_hand("no-record-topic");
    run_git(&topic.main_dir, &["push", "-q", "origin", "main:topic"]);
    for (what, s) in [
        ("a clone of one branch", clone_of_one("no-record", "main")),
        ("the same, pushed to", pushed),
        ("a topic that was pushed", topic),
    ] {
        commit_file(&s.main_dir, "c.txt", "not pushed");
        fs::rename(&s.origin, s.root.join("away")).unwrap();
        let why = refusal(&s);
        let expected = "git could not fetch from origin: ";
        assert!(why.starts_with(expected), "{what}: {why}");
    }
}

#[test]
fn a_start_that_reaches_the_remote_records_its_default_branch_for_one_that_does_not() {
    let s = with_origin_by_hand("records");
    run_git(&s.main_dir, &["push", "-qu", "origin", "main"]);
    let pushed = run_git(&s.main_dir, &["rev-parse", "HEAD"]);
    s.make(&SandboxRunner, &s.main_dir).unwrap();
    commit_file(&s.main_dir, "b.txt", "not pushed");
    fs::rename(&s.origin, s.root.join("away")).unwrap();
    let expected = (pushed, unreached(&s, Known::Fetched));
    assert_eq!(starts(&s, &|_| {}), [expected.clone(), expected]);
}

#[test]
fn a_record_of_the_default_branch_that_is_there_is_not_changed() {
    let s = Scratch::new("record-stays");
    let record = "refs/remotes/origin/HEAD";
    // It names a branch that this clone does not have, so a start asks the remote.
    let odd = ["symbolic-ref", record, "refs/remotes/elsewhere/main"];
    run_git(&s.main_dir, &odd);
    s.make(&SandboxRunner, &s.main_dir).unwrap();
    let now = run_git(&s.main_dir, &["symbolic-ref", record]);
    assert_eq!(now, "refs/remotes/elsewhere/main");
}

#[test]
fn a_fetch_that_fails_here_while_the_remote_answers_refuses_the_job() {
    let s = Scratch::new("locked");
    let known = run_git(&s.main_dir, &["rev-parse", "HEAD"]);
    commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    // As a git that was killed leaves it.
    let lock = s.main_dir.join(".git/refs/remotes/origin/main.lock");
    fs::write(&lock, "").unwrap();
    let why = refusal_of_job(&s, &known);
    assert!(
        why.starts_with("git could not fetch from origin: error: ") && why.contains("lock"),
        "{why}"
    );
}

#[test]
fn a_fault_here_with_a_slow_remote_is_in_what_whoever_starts_is_told() {
    let s = Scratch::new("slow-locked");
    commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    let lock = s.main_dir.join(".git/refs/remotes/origin/main.lock");
    fs::write(&lock, "").unwrap();
    let (begun, seconds) = (Instant::now(), AtomicU64::new(0));
    let clock = || begun + Duration::from_secs(seconds.load(Ordering::SeqCst));
    let slow = Intercept::new(|_, args, _| {
        if args.contains(&"fetch") {
            seconds.fetch_add(16, Ordering::SeqCst);
        }
        None
    });
    let ctx = Context {
        clock: &clock,
        ..s.ctx(&slow)
    };
    let of_floor = floor_folder(&ctx, &s.main_dir, &FloorId::mint(7))
        .unwrap()
        .1;
    let made = crate::git::make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None);
    let of_job = made.unwrap().1;
    for told in [away(of_floor).told_foreman(), away(of_job).told_operator()] {
        let why = "(error: cannot lock ref 'refs/remotes/origin/main'";
        assert!(told.contains(why), "{told}");
    }
}

#[test]
fn a_floor_without_anything_fetched_is_told_what_keeps_git_from_fetching() {
    let locked = with_origin_by_hand("locked-floor");
    commit_file(&locked.main_dir, "b.txt", "not pushed");
    let folder = locked.main_dir.join(".git/refs/remotes/origin");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("main.lock"), "").unwrap();
    let why = refusal(&locked);
    assert!(why.contains("cannot lock ref"), "{why}");

    // This one answers too, and has branches but no default one.
    let no_default = with_origin_by_hand("no-default-floor");
    let nowhere = ["symbolic-ref", "HEAD", "refs/heads/nowhere"];
    run_git(&no_default.origin, &nowhere);
    let why = refusal(&no_default);
    assert!(why.contains("does not say which is its default"), "{why}");
}

/// Why neither a job nor a floor can start, with the repository's path as `REPO`.
fn refusal(s: &Scratch) -> String {
    let job = s.make(&SandboxRunner, &s.main_dir).unwrap_err().message;
    let floor = floor_folder(&s.ctx(&SandboxRunner), &s.main_dir, &FloorId::mint(7));
    assert_eq!(floor.unwrap_err().message, job);
    in_words(s, &job)
}

/// Why a job cannot start where a floor does, from this commit and without a word about the remote.
fn refusal_of_job(s: &Scratch, floor_at: &str) -> String {
    let (folder, unreached) =
        floor_folder(&s.ctx(&SandboxRunner), &s.main_dir, &FloorId::mint(7)).unwrap();
    assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), floor_at);
    assert_eq!(unreached, None);
    in_words(s, &s.make(&SandboxRunner, &s.main_dir).unwrap_err().message)
}

fn in_words(s: &Scratch, why: &str) -> String {
    why.replace(s.main_dir.to_str().unwrap(), "REPO")
}

/// Runs what a refusal names, and answers with what a copy is cut from afterwards.
fn helped(s: &Scratch, commands: &[&[&str]]) -> String {
    for command in commands {
        run_git(&s.main_dir, command);
    }
    s.make(&SandboxRunner, &s.main_dir).unwrap().base
}

const FIRST: &[&str] = &["commit", "--allow-empty", "-m", "First commit"];

/// The folder of a floor before the first commit, and why a job cannot start.
fn unborn(s: &Scratch) -> (PathBuf, String) {
    let inside = s.main_dir.join("inside");
    fs::create_dir(&inside).unwrap();
    let floor = floor_folder(&s.ctx(&SandboxRunner), &inside, &FloorId::mint(7));
    assert_eq!(floor, Ok((inside, None)));
    let floor = floor_folder(&s.ctx(&SandboxRunner), &s.main_dir, &FloorId::mint(7));
    let (folder, unreached) = floor.unwrap();
    assert_eq!(unreached, None);
    let why = s.make(&SandboxRunner, &s.main_dir).unwrap_err().message;
    (folder, in_words(s, &why))
}

#[test]
fn before_the_first_commit_a_floor_works_in_the_worksite_and_a_job_is_told_to_make_one() {
    let s = fresh("unborn");
    let (folder, why) = unborn(&s);
    assert_eq!(folder, s.main_dir);
    assert_eq!(
        why,
        "REPO has no commit yet, and work starts from one. Commit the files that are there, or make an empty commit \
         with `git commit --allow-empty -m \"First commit\"`, then try again"
    );
    run_git(&s.main_dir, FIRST);
    let first = (run_git(&s.main_dir, &["rev-parse", "HEAD"]), None);
    assert_eq!(starts(&s, &|_| {}), [first.clone(), first]);
    let floor = floor_folder(&s.ctx(&SandboxRunner), &s.main_dir, &FloorId::mint(7));
    assert!(floor.unwrap().0.starts_with(&s.copies));
}

#[test]
fn before_the_first_commit_an_empty_origin_needs_a_push_too() {
    let s = fresh("unborn-origin");
    with_empty_origin(&s);
    let (folder, why) = unborn(&s);
    assert_eq!(folder, s.main_dir);
    assert_eq!(
        why,
        "REPO has no commit yet, and nothing was pushed to its origin. Commit the files that are there, or make an \
         empty commit with `git commit --allow-empty -m \"First commit\"`, push it with `git push origin HEAD`, then \
         try again"
    );
    let push = &["push", "-q", "origin", "HEAD"];
    assert_eq!(helped(&s, &[FIRST, push]), "refs/remotes/origin/main");
}

#[test]
fn without_a_remote_and_a_usual_name_work_starts_from_the_branch_that_is_checked_out() {
    let s = Scratch::new("trunk");
    run_git(&s.main_dir, &["remote", "remove", "origin"]);
    run_git(&s.main_dir, &["branch", "older"]);
    run_git(&s.main_dir, &["branch", "-m", "main", "trunk"]);
    let newest = (commit_file(&s.main_dir, "b.txt", "two"), None);
    assert_eq!(starts(&s, &|_| {}), [newest.clone(), newest]);
}

#[test]
fn without_a_branch_of_the_persons_checked_out_the_refusal_says_to_check_one_out() {
    let s = Scratch::new("no-branch-out");
    run_git(&s.main_dir, &["remote", "remove", "origin"]);
    run_git(&s.main_dir, &["branch", "-m", "main", "trunk"]);
    for elsewhere in [&["--detach"][..], &["-c", "job/heron"]] {
        run_git(&s.main_dir, &[&["switch", "-q"], elsewhere].concat());
        assert_eq!(
            refusal(&s),
            "REPO has no main or master branch, and no other branch of yours is checked out. Check out the one that \
             work is to start from with `git switch BRANCH`, then try again",
            "{elsewhere:?}"
        );
    }
    let switch: &[&str] = &["switch", "-q", "trunk"];
    assert_eq!(helped(&s, &[switch]), "refs/heads/trunk");
}

/// git lists an origin that a person has settings for in every repository, also where there is none.
#[test]
fn settings_for_a_remote_that_is_not_there_make_none() {
    let s = Scratch::new("settings");
    run_git(&s.main_dir, &["remote", "rename", "origin", "upstream"]);
    let with_settings = Intercept::new(|program, args, options| {
        let mut env = options.env.to_vec();
        env.push(("GIT_CONFIG_COUNT", "2".into()));
        env.push(("GIT_CONFIG_KEY_0", "remote.origin.prune".into()));
        env.push(("GIT_CONFIG_VALUE_0", "true".into()));
        env.push(("GIT_CONFIG_KEY_1", "remote.fork.prune".into()));
        env.push(("GIT_CONFIG_VALUE_1", "true".into()));
        let options = RunOptions {
            env: &env,
            ..*options
        };
        Some(SandboxRunner.run(program, args, options))
    });
    let base = || s.make(&with_settings, &s.main_dir).unwrap().base;
    assert_eq!(base(), "refs/remotes/upstream/main");
    run_git(&s.main_dir, &["remote", "remove", "upstream"]);
    assert_eq!(base(), "refs/heads/main");
}

#[test]
fn the_only_remote_is_fetched_from_and_named_whatever_it_is_called() {
    let s = Scratch::new("upstream");
    run_git(&s.main_dir, &["remote", "rename", "origin", "upstream"]);
    let newest = commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    let expected = (newest.clone(), None);
    assert_eq!(starts(&s, &|_| {}), [expected.clone(), expected]);

    fs::rename(&s.origin, s.root.join("away")).unwrap();
    let made = crate::git::make_copy(
        &s.ctx(&SandboxRunner),
        &s.repository("alpha"),
        &s.main_dir,
        None,
    );
    let (copy, of_job) = made.unwrap();
    assert_eq!(run_git(&copy.path, &["rev-parse", "HEAD"]), newest);
    assert_eq!(away(of_job).remote, "upstream");
}

#[test]
fn several_remotes_without_an_origin_need_one() {
    let s = Scratch::new("several");
    run_git(&s.main_dir, &["remote", "rename", "origin", "upstream"]);
    run_git(&s.main_dir, &["remote", "add", "fork", "/nowhere"]);
    run_git(&s.main_dir, &["branch", "-m", "main", "topic"]);
    assert_eq!(
        refusal(&s),
        "REPO has several remotes, but none called origin, and no main or master branch of its own. Rename the remote \
         that work is pushed to with `git remote rename REMOTE origin`, then try again"
    );
    let rename: &[&str] = &["remote", "rename", "upstream", "origin"];
    assert_eq!(helped(&s, &[rename]), "refs/remotes/origin/main");
}

#[test]
fn an_origin_that_nothing_was_pushed_to_needs_a_push() {
    let s = fresh("unpushed");
    with_empty_origin(&s);
    let local = commit_file(&s.main_dir, "a.txt", "one");
    assert_eq!(
        refusal_of_job(&s, &local),
        "nothing was pushed to the origin of REPO yet, and work starts from its default branch. Push that branch \
         with `git push origin BRANCH`, then try again"
    );
    let push: &[&str] = &["push", "-q", "origin", "main"];
    assert_eq!(helped(&s, &[push]), "refs/remotes/origin/main");
}

#[test]
fn an_origin_without_a_default_branch_has_to_be_told_which_one_it_is() {
    let s = fresh("no-default");
    with_empty_origin(&s);
    commit_file(&s.main_dir, "a.txt", "one");
    run_git(&s.main_dir, &["push", "-q", "origin", "main:trunk"]);
    assert_eq!(
        refusal(&s),
        "the origin of REPO has branches but does not say which is its default. Choose the one that work starts from \
         with `git fetch origin BRANCH:refs/remotes/origin/BRANCH && git remote set-head origin BRANCH`, then try again"
    );
    let commands: [&[&str]; 2] = [
        &["fetch", "-q", "origin", "trunk:refs/remotes/origin/trunk"],
        &["remote", "set-head", "origin", "trunk"],
    ];
    assert_eq!(helped(&s, &commands), "refs/remotes/origin/trunk");
}

/// The clone knows origin's default branch from before, so a floor still starts from what was fetched last.
#[test]
fn an_origin_that_lost_its_default_branch_is_not_taken_for_one_that_cannot_be_reached() {
    let s = Scratch::new("lost-default");
    run_git(&s.peer, &["push", "-q", "origin", "main:trunk"]);
    run_git(&s.origin, &["branch", "-D", "main"]);
    // As in a clone of a single branch, where a plain fetch asks for the one that is gone.
    let only = "+refs/heads/main:refs/remotes/origin/main";
    run_git(&s.main_dir, &["config", "remote.origin.fetch", only]);
    let why = s.make(&SandboxRunner, &s.main_dir).unwrap_err().message;
    assert!(why.contains(" does not say which is its default."), "{why}");
    let commands: [&[&str]; 2] = [
        &["fetch", "-q", "origin", "trunk:refs/remotes/origin/trunk"],
        &["remote", "set-head", "origin", "trunk"],
    ];
    assert_eq!(helped(&s, &commands), "refs/remotes/origin/trunk");
}

#[test]
fn an_origin_that_was_made_anew_needs_a_push() {
    let s = Scratch::new("anew");
    run_git(&s.origin, &["branch", "-D", "main"]);
    let why = s.make(&SandboxRunner, &s.main_dir).unwrap_err().message;
    assert!(why.starts_with("nothing was pushed to the origin"), "{why}");
    let push: &[&str] = &["push", "-q", "origin", "main"];
    assert_eq!(helped(&s, &[push]), "refs/remotes/origin/main");
}

#[test]
fn commits_on_no_branch_can_be_pushed_to_an_empty_origin() {
    let s = fresh("unpushed-no-branch");
    with_empty_origin(&s);
    commit_file(&s.main_dir, "a.txt", "one");
    run_git(&s.main_dir, &["switch", "-q", "--detach"]);
    run_git(&s.main_dir, &["branch", "-D", "main"]);
    assert_eq!(
        refusal(&s),
        "nothing was pushed to the origin of REPO yet, and work starts from its default branch. Push the commit that \
         is checked out with `git push origin HEAD:refs/heads/main`, then try again"
    );
    let push: &[&str] = &["push", "-q", "origin", "HEAD:refs/heads/main"];
    assert_eq!(helped(&s, &[push]), "refs/remotes/origin/main");
}

#[test]
fn commits_on_no_branch_need_one() {
    let s = Scratch::new("no-branch");
    run_git(&s.main_dir, &["remote", "remove", "origin"]);
    run_git(&s.main_dir, &["switch", "-q", "--detach"]);
    run_git(&s.main_dir, &["branch", "-D", "main"]);
    assert_eq!(
        refusal(&s),
        "REPO has commits but no branch of yours, and without a remote work starts from one. Make one from the commit \
         that is checked out with `git branch main`, then try again"
    );
    assert_eq!(helped(&s, &[&["branch", "main"]]), "refs/heads/main");
}

/// An origin whose repository was not made yet.
fn with_origin_to_come(s: &Scratch) -> PathBuf {
    let origin = s.root.join("to-come.git");
    let add = ["remote", "add", "origin", origin.to_str().unwrap()];
    run_git(&s.main_dir, &add);
    origin
}

#[test]
fn before_the_first_commit_an_origin_that_cannot_be_reached_refuses_a_job() {
    let s = fresh("away-job");
    let away = ["remote", "add", "origin", "/nowhere/x.git"];
    run_git(&s.main_dir, &away);
    let why = s.make(&SandboxRunner, &s.main_dir).unwrap_err().message;
    assert_eq!(
        in_words(&s, &why),
        "git could not fetch from origin: fatal: '/nowhere/x.git' does not appear to be a git repository. Run \
         `git fetch origin` in REPO to see all that git says. If origin cannot be reached, look at its address, your \
         connection and your sign-in there. Then try again"
    );
}

#[test]
fn before_the_first_commit_a_floor_works_in_the_worksite_until_its_origin_has_a_branch() {
    let s = fresh("away-floor");
    let origin = with_origin_to_come(&s);
    let floor = || floor_folder(&s.ctx(&SandboxRunner), &s.main_dir, &FloorId::mint(7));
    let in_worksite = Ok((s.main_dir.clone(), None));
    assert_eq!(floor(), in_worksite, "it is away");

    let init = ["init", "-q", "--bare", "-b", "main", "to-come.git"];
    run_git(&s.root, &init);
    assert_eq!(floor(), in_worksite, "it is empty");

    run_git(&s.peer, &["push", "-q", origin.to_str().unwrap(), "main"]);
    let pushed = run_git(&s.peer, &["rev-parse", "HEAD"]);
    let (folder, unreached) = floor().unwrap();
    assert!(folder.starts_with(&s.copies), "{}", folder.display());
    assert_eq!(run_git(&folder, &["rev-parse", "HEAD"]), pushed);
    assert_eq!(unreached, None);
}

#[test]
fn after_the_first_commit_work_starts_from_it_while_the_origin_is_still_away() {
    let s = fresh("away-first");
    let origin = with_origin_to_come(&s);
    let floor = floor_folder(&s.ctx(&SandboxRunner), &s.main_dir, &FloorId::mint(7));
    assert_eq!(floor.unwrap().0, s.main_dir);
    let first = commit_file(&s.main_dir, "a.txt", "one");
    let origin = origin.display();
    let unreached = Unreached {
        remote: "origin".into(),
        why: format!("fatal: '{origin}' does not appear to be a git repository"),
        from: Known::Local("main".into()),
    };
    let expected = (first, Some(Finding::Unreached(unreached)));
    assert_eq!(starts(&s, &|_| {}), [expected.clone(), expected]);
}

#[test]
fn atomic_claim_resampling_and_non_eexist_failure_match_rules() {
    let s = Scratch::new("conc");
    let ts = "20261208-144223";
    let dir = s.copies.join("alpha");
    fs::create_dir_all(&dir).unwrap();

    struct Race<'a>(&'a Barrier, Dealt, AtomicBool);
    impl Random for Race<'_> {
        fn bits(&self) -> u64 {
            if self.2.swap(false, Ordering::SeqCst) {
                self.0.wait();
            }
            self.1.bits()
        }
    }
    let shared = 0xaaaa;
    let barrier = Barrier::new(2);
    let (s_r, b_r) = (&s, &barrier);
    let pair: Vec<WorkingCopy> = thread::scope(|scope| {
        let handles: Vec<_> = [0xbbbb, 0xcccc]
            .into_iter()
            .map(|fb| {
                scope.spawn(move || {
                    let u = Race(b_r, Dealt::new(&[shared, fb]), AtomicBool::new(true));
                    make_copy(
                        &s_r.ctx_with(&SandboxRunner, &u),
                        &s_r.repository("alpha"),
                        &s_r.main_dir,
                        None,
                    )
                    .unwrap()
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    assert_ne!(pair[0].path, pair[1].path);
    assert!(
        pair.iter()
            .any(|c| c.path == dir.join(format!("{ts}-{shared:016x}")))
    );
    for c in &pair {
        assert_eq!(
            run_git(&c.path, &["symbolic-ref", "--short", "HEAD"]),
            c.branch
        );
    }

    let ids: [u64; 4] = [1, 2, 3, 4];
    fs::create_dir(dir.join(format!("{ts}-{:016x}", ids[0]))).unwrap();
    fs::write(dir.join(format!("{ts}-{:016x}.patch", ids[1])), "x").unwrap();
    run_git(
        &s.main_dir,
        &["branch", &format!("job/{ts}-{:016x}", ids[2])],
    );
    let numbers = Dealt::new(&ids);
    let copy = make_copy(
        &s.ctx_with(&SandboxRunner, &numbers),
        &s.repository("alpha"),
        &s.main_dir,
        None,
    )
    .unwrap();
    assert_eq!(copy.path, dir.join(format!("{ts}-{:016x}", ids[3])));
    assert!(dir.join(format!("{ts}-{:016x}", ids[0])).is_dir());
    assert_eq!(
        fs::read_to_string(dir.join(format!("{ts}-{:016x}.patch", ids[1]))).unwrap(),
        "x"
    );
    assert_eq!(
        git_exit(
            &s.main_dir,
            &[
                "show-ref",
                "--verify",
                "--quiet",
                &format!("refs/heads/job/{ts}-{:016x}", ids[2])
            ]
        ),
        0
    );
    assert!(!dir.join(format!("{ts}-{:016x}", ids[2])).exists());

    // Non-AlreadyExists claim error returns immediately with OS error code (EACCES).
    // Root ignores the folder's mode, so there is nothing to see when the tests run as root.
    if !is_root() {
        let ro_dir = s.copies.join("read-only");
        fs::create_dir_all(&ro_dir).unwrap();
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o500)).unwrap();
        let u = Dealt::new(&[5]);
        let err = make_copy(
            &s.ctx_with(&SandboxRunner, &u),
            &s.repository("read-only"),
            &s.main_dir,
            None,
        )
        .unwrap_err();
        fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            err.message
                .contains("cannot create the working copy folder")
                && err.message.ends_with(": EACCES")
        );
    }
}

fn is_root() -> bool {
    let id = SandboxRunner.run("id", &["-u"], RunOptions::default());
    id.stdout.trim() == "0"
}

#[test]
fn seven_copies_at_once_each_get_their_own_folder_and_branch() {
    let s = Scratch::new("seven");
    let copies: Vec<WorkingCopy> = thread::scope(|scope| {
        let handles: Vec<_> = (0..7)
            .map(|_| scope.spawn(|| s.make(&SandboxRunner, &s.main_dir)))
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap()
                    .expect("a copy made at the same time as others")
            })
            .collect()
    });
    let paths: HashSet<_> = copies.iter().map(|c| &c.path).collect();
    let branches: HashSet<_> = copies.iter().map(|c| &c.branch).collect();
    assert_eq!((paths.len(), branches.len()), (7, 7));
    for copy in &copies {
        let head = run_git(&copy.path, &["symbolic-ref", "--short", "HEAD"]);
        assert_eq!(head, copy.branch);
    }
}

#[test]
fn a_renamed_default_branch_is_found_again() {
    let s = Scratch::new("renamed");
    run_git(&s.peer, &["push", "-q", "origin", "main:trunk"]);
    run_git(&s.origin, &["symbolic-ref", "HEAD", "refs/heads/trunk"]);
    run_git(&s.origin, &["branch", "-D", "main"]);
    let copy = s.make(&SandboxRunner, &s.main_dir).unwrap();
    assert_eq!(copy.base, "refs/remotes/origin/trunk");
}

#[test]
fn stamps_are_utc_dates() {
    for (seconds, stamp) in [
        (0, "19700101-000000"),
        (951_782_399, "20000228-235959"),
        (951_782_400, "20000229-000000"),
        (951_868_800, "20000301-000000"),
        (1_796_740_943, "20261208-144223"),
        (1_798_761_599, "20261231-235959"),
        (1_798_761_600, "20270101-000000"),
        (4_107_542_400, "21000301-000000"),
    ] {
        assert_eq!(
            utc_stamp(UNIX_EPOCH + std::time::Duration::from_secs(seconds)),
            stamp
        );
    }
}

fn folders(s: &Scratch) -> usize {
    fs::read_dir(s.copies.join("alpha")).unwrap().count()
}

fn worktrees(s: &Scratch) -> usize {
    let list = run_git(&s.main_dir, &["worktree", "list", "--porcelain"]);
    list.lines().filter(|l| l.starts_with("worktree ")).count()
}

fn branches(s: &Scratch) -> String {
    run_git(&s.main_dir, &["branch", "--list", "job/*"])
}

fn make_with(s: &Scratch, command: &str, limit: Duration) -> Result<WorkingCopy, GitError> {
    let env = [("FROM_THE_SHELL".to_owned(), "yes".to_owned())];
    let setup = Setup {
        command,
        env: &env,
        running: &|_| (),
    };
    make_copy_within(
        &s.ctx(&SandboxRunner),
        &s.repository("alpha"),
        &s.main_dir.join("areas/team-a"),
        Some((setup, "kestrel")),
        limit,
    )
    .map(|(copy, _)| copy)
}

#[test]
fn a_setup_command_runs_in_the_copy_before_its_branch_exists() {
    let s = Scratch::new("setup");
    let command = concat!(
        r#"git show-ref --quiet "refs/heads/$HOPPER_BRANCH" && touch early; "#,
        r#"printf '%s|' "$PWD" "$HOPPER_COPY" "$HOPPER_WORK_DIR" "$HOPPER_BRANCH" "#,
        r#""$HOPPER_MAIN" "$HOPPER_JOB" "$HOPPER_FOREMAN" "$FROM_THE_SHELL" > seen"#
    );
    let copy = make_with(&s, command, Duration::from_secs(20)).unwrap();
    assert!(!copy.path.join("early").exists());
    let seen = fs::read_to_string(copy.path.join("seen")).unwrap();
    let path = copy.path.display();
    let main = s.main_dir.display();
    let branch = &copy.branch;
    assert_eq!(
        seen,
        format!("{path}|{path}|{path}/areas/team-a|{branch}|{main}|kestrel||yes|")
    );
    assert_eq!(
        run_git(&copy.path, &["symbolic-ref", "--short", "HEAD"]),
        copy.branch
    );
}

#[test]
fn a_setup_command_that_fails_leaves_nothing_behind() {
    let s = Scratch::new("setup-fails");
    let command = "touch made; echo first >&2; printf 'no \\033[31mpackages\\n\\n' >&2; exit 3";
    let error = make_with(&s, command, Duration::from_secs(20)).unwrap_err();
    let start = "the repository's set-up command failed (exit 3): no ";
    assert!(error.message.starts_with(start), "{error}");
    assert!(error.message.ends_with("packages"), "{error}");
    assert!(!error.message.contains('\u{1b}'));
    let error = make_with(&s, "echo out; exit 1", Duration::from_secs(20)).unwrap_err();
    assert!(error.message.ends_with("(exit 1): out"), "{error}");
    let error = make_with(&s, "sleep 30", Duration::from_millis(200)).unwrap_err();
    assert!(error.message.ends_with("timed out after 200 ms"), "{error}");
    assert_eq!((folders(&s), worktrees(&s)), (0, 1));
    assert_eq!(branches(&s), "");
}

#[test]
fn a_branch_that_the_setup_command_made_is_kept() {
    let s = Scratch::new("setup-branch");
    let command = r#"git update-ref "refs/heads/$HOPPER_BRANCH" HEAD"#;
    let error = make_with(&s, command, Duration::from_secs(20)).unwrap_err();
    assert!(
        error.message.starts_with("cannot start the branch job/"),
        "{error}"
    );
    assert_eq!((folders(&s), worktrees(&s)), (0, 1));
    assert!(branches(&s).starts_with("job/"));
}

#[test]
fn a_copy_goes_where_the_person_wants_it_with_the_files_they_named() {
    let s = Scratch::new("copy-set");
    let worksite = s.main_dir.join("areas/team-a");
    let mut ctx = s.ctx(&SandboxRunner);
    ctx.checkout = Checkout {
        folder: Some(s.root.join("elsewhere")),
        only: Some(vec!["tools".into()]),
    };
    let copy = make_copy(&ctx, &s.repository("alpha"), &worksite, None).unwrap();
    assert_eq!(copy.path.parent().unwrap(), s.root.join("elsewhere"));
    assert_eq!(copy.subfolder.as_deref(), Some("areas/team-a"));
    let has = |file: &str| copy.path.join(file).exists();
    assert!(has("a.txt") && has("areas/team-a/a.txt") && has("tools/meta/cfg.yml"));
    assert!(!has("areas/team-b"));
    assert_eq!(run_git(&copy.path, &["status", "--porcelain"]), "");
    // Nobody else's checkout loses a file.
    assert!(s.main_dir.join("areas/team-b/b.txt").exists());
    assert_eq!(run_git(&s.main_dir, &["status", "--porcelain"]), "");
    let whole = s.make(&SandboxRunner, &s.main_dir).unwrap();
    assert!(whole.path.join("areas/team-b/b.txt").exists());

    // What is written outside those folders is saved too, and the patch is where all the others are.
    commit_file(&copy.path, "areas/team-a/a.txt", "mine");
    fs::create_dir(copy.path.join("areas/team-b")).unwrap();
    fs::write(copy.path.join("areas/team-b/new.txt"), "new").unwrap();
    let removed = remove_copy(&ctx, &s.repository("alpha"), &copy);
    assert!(!removed.kept, "{}", removed.line);
    let patch = removed.patch_path.unwrap();
    assert_eq!(patch.parent().unwrap(), s.copies.join("alpha"));
    let patch = fs::read_to_string(patch).unwrap();
    assert!(
        patch.contains("team-b/new.txt") && !patch.contains("deleted file"),
        "{patch}"
    );
}

#[test]
fn a_part_of_a_repository_that_cannot_be_checked_out_leaves_nothing_behind() {
    let s = Scratch::new("copy-part");
    let fails = Intercept::new(|_, args: &[&str], _: &RunOptions<'_>| {
        args.contains(&"sparse-checkout")
            .then(|| cmd_out(128, "", "fatal: no room"))
    });
    let mut ctx = s.ctx(&fails);
    ctx.checkout.only = Some(Vec::new());
    let err = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap_err();
    assert!(err.message.contains("fatal: no room"), "{err}");
    assert_eq!(fs::read_dir(s.copies.join("alpha")).unwrap().count(), 0);
    let list = run_git(&s.main_dir, &["worktree", "list"]);
    assert_eq!(list.lines().count(), 1, "{list}");
}
