use super::*;
use crate::git::test_support::{SandboxRunner, Scratch, commit_file, run_git};
use std::path::{Path, PathBuf};

const BRANCH: &str = "job/work";

/// A clone whose branch `job/work` has two commits. `peer` is where others change the default branch.
struct Case(Scratch);

/// What somebody does with the branch, and a name for it.
type Way = (&'static str, fn(&Case));

impl Case {
    fn new(tag: &str) -> Self {
        let case = Self(Scratch::new(tag));
        case.git(&["switch", "-qc", BRANCH]);
        commit_file(&case.0.main_dir, "a.txt", "two");
        commit_file(&case.0.main_dir, "b.txt", "new");
        case.git(&["push", "-q", "origin", BRANCH]);
        case.git(&["switch", "-q", "main"]);
        case.peer(&["fetch", "-q"]);
        case
    }

    fn git(&self, args: &[&str]) -> String {
        run_git(&self.0.main_dir, args)
    }

    fn peer(&self, args: &[&str]) -> String {
        run_git(&self.0.peer, args)
    }

    fn squash(&self) {
        self.peer(&["merge", "-q", "--squash", "origin/job/work"]);
        self.peer(&["commit", "-qm", "The work (#1)"]);
    }

    /// What the server would learn after the others have pushed.
    fn standing(&self) -> Standing {
        self.peer(&["push", "-q", "origin", "main"]);
        let runner = SandboxRunner;
        let repository = self.0.repository("alpha");
        standing(&self.0.ctx(&runner), &repository, BRANCH).expect("git answers")
    }

    fn landed(&self) -> bool {
        match self.standing() {
            Standing::Landed { tip } => {
                assert_eq!(tip, self.git(&["rev-parse", BRANCH]));
                true
            }
            Standing::Open => false,
            Standing::Gone => panic!("the branch is there"),
        }
    }

    fn delete(&self, branch: &str, tip: &str) -> Result<String, GitError> {
        delete_branch(
            &self.0.ctx(&SandboxRunner),
            &self.0.repository("alpha"),
            branch,
            tip,
        )
    }

    fn has(&self, branch: &str) -> bool {
        !self.git(&["branch", "--list", branch]).is_empty()
    }
}

#[test]
fn work_lands_by_a_merge_a_fast_forward_a_rebase_or_a_squash() {
    let ways: [Way; 5] = [
        ("merge", |case| {
            commit_file(&case.0.peer, "other.txt", "x");
            case.peer(&["merge", "-q", "--no-ff", "origin/job/work", "-m", "Merge"]);
        }),
        ("forward", |case| {
            case.peer(&["merge", "-q", "--ff-only", "origin/job/work"]);
        }),
        ("rebase", |case| {
            commit_file(&case.0.peer, "other.txt", "x");
            case.peer(&["cherry-pick", "origin/main..origin/job/work"]);
        }),
        ("squash", Case::squash),
        ("caught-up", |case| {
            // The branch merged the default branch into itself before it was squashed.
            commit_file(&case.0.peer, "other.txt", "x");
            case.peer(&["push", "-q", "origin", "main"]);
            case.git(&["fetch", "-q"]);
            case.git(&["switch", "-q", BRANCH]);
            case.git(&["merge", "-q", "--no-edit", "origin/main"]);
            case.git(&["push", "-q", "origin", BRANCH]);
            case.git(&["switch", "-q", "main"]);
            case.peer(&["fetch", "-q"]);
            case.squash();
        }),
    ];
    for (name, land) in ways {
        let case = Case::new(name);
        assert!(!case.landed(), "{name}: before");
        land(&case);
        assert!(case.landed(), "{name}");
        // What others do to the same lines later does not take that back.
        commit_file(&case.0.peer, "a.txt", "three");
        assert!(case.landed(), "{name}: later");
    }
}

#[test]
fn work_that_is_not_all_there_or_was_taken_back_has_not_landed() {
    let ways: [Way; 9] = [
        ("half", |case| {
            case.peer(&["cherry-pick", "origin/job/work~1"]);
        }),
        ("more", |case| {
            case.squash();
            case.git(&["switch", "-q", BRANCH]);
            commit_file(&case.0.main_dir, "c.txt", "later");
            case.git(&["switch", "-q", "main"]);
        }),
        ("spaces", |case| {
            // git calls these the same, and in some languages they are not.
            case.squash();
            case.git(&["switch", "-q", BRANCH]);
            commit_file(&case.0.main_dir, "b.txt", "  new");
            case.git(&["switch", "-q", "main"]);
        }),
        ("spaces-in-one", |case| {
            case.peer(&["cherry-pick", "origin/job/work~1"]);
            commit_file(&case.0.peer, "b.txt", "  new");
        }),
        ("changed", |case| {
            case.peer(&["merge", "-q", "--squash", "origin/job/work"]);
            commit_file(&case.0.peer, "a.txt", "not quite");
        }),
        ("reverted-squash", |case| {
            case.squash();
            case.peer(&["revert", "--no-edit", "HEAD"]);
        }),
        ("reverted-without-words", |case| {
            case.squash();
            case.peer(&["revert", "--no-commit", "HEAD"]);
            case.peer(&["commit", "-qm", "Reverts #1"]);
        }),
        ("reverted-merge", |case| {
            case.peer(&["merge", "-q", "--no-ff", "origin/job/work", "-m", "Merge"]);
            case.peer(&["revert", "--no-edit", "-m1", "HEAD"]);
        }),
        ("reverted-forward", |case| {
            case.peer(&["merge", "-q", "--ff-only", "origin/job/work"]);
            case.peer(&["revert", "--no-edit", "HEAD"]);
        }),
    ];
    for (name, change) in ways {
        let case = Case::new(name);
        change(&case);
        assert!(!case.landed(), "{name}");
    }
}

#[test]
fn a_branch_whose_changes_cancel_out_is_kept() {
    let case = Case::new("nothing");
    case.git(&["switch", "-q", BRANCH]);
    case.git(&["revert", "--no-edit", "HEAD", "HEAD~1"]);
    case.git(&["switch", "-q", "main"]);
    assert!(!case.landed());
}

#[test]
fn without_a_remote_the_local_default_branch_counts() {
    let case = Case::new("local");
    case.git(&["remote", "remove", "origin"]);
    let stands = |branch: &str| {
        let runner = SandboxRunner;
        let found = standing(&case.0.ctx(&runner), &case.0.repository("alpha"), branch);
        found.expect("git answers")
    };
    assert_eq!(stands(BRANCH), Standing::Open);
    assert_eq!(stands("job/never"), Standing::Gone);
    case.git(&["merge", "-q", "--ff-only", BRANCH]);
    assert!(matches!(stands(BRANCH), Standing::Landed { .. }));
}

#[test]
fn only_a_branch_that_did_not_move_and_is_checked_out_nowhere_is_deleted() {
    let case = Case::new("delete");
    let tip = case.git(&["rev-parse", BRANCH]);
    let before = case.git(&["rev-parse", "main"]);
    assert!(case.delete(BRANCH, &before).is_err());

    let elsewhere: PathBuf = case.0.root.join("elsewhere");
    let path = elsewhere.to_str().expect("a path");
    case.git(&["worktree", "add", "-q", path, BRANCH]);
    assert!(case.delete(BRANCH, &tip).is_err());
    // Also when that folder is not there just now, such as on a disk that is not plugged in.
    std::fs::rename(&elsewhere, case.0.root.join("away")).expect("moves");
    assert!(case.delete(BRANCH, &tip).is_err());
    std::fs::rename(case.0.root.join("away"), &elsewhere).expect("moves");
    assert!(case.has(BRANCH) && Path::new(path).exists());
    assert_eq!(case.git(&["for-each-ref", "refs/hopper"]), "");

    case.git(&["worktree", "remove", path]);
    let kept = case.delete(BRANCH, &tip).expect("deletes");
    assert!(!case.has(BRANCH));
    assert_eq!(case.git(&["rev-parse", &kept]), tip);
    let remote = case.git(&["ls-remote", "--heads", "origin", BRANCH]);
    assert!(remote.starts_with(&tip), "{remote}");
}

#[test]
fn nobody_can_say_how_a_branch_stands_while_the_remote_is_away() {
    let case = Case::new("away");
    case.squash();
    assert!(case.landed());
    std::fs::rename(&case.0.origin, case.0.root.join("away")).expect("moves");
    let paused = std::sync::Mutex::new(0);
    let pause = |_| *paused.lock().expect("a count") += 1;
    let ctx = Context {
        pause: &pause,
        ..case.0.ctx(&SandboxRunner)
    };
    assert!(standing(&ctx, &case.0.repository("alpha"), BRANCH).is_err());
    // It is looked at again when the next job closes or its days are over, so nothing waits for the remote now.
    assert_eq!(*paused.lock().expect("a count"), 0);
}
