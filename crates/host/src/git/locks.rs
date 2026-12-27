//! Locks per repository, keyed by its real path.
//!
//! git reads every folder in `.git/worktrees` when it adds or removes one, and fails if another is half made, so one
//! repository's worktrees change one at a time. Fetches take turns too, or they collide on the refs they write.
//!
//! Take the fetch lock before the worktree lock, never the other way round. Hold neither while the person's own
//! commands run. The locks live in this process, so only one Hopper host may work in a repository.

use super::real;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

type RepoLockMap<T> = Mutex<HashMap<PathBuf, Arc<Mutex<T>>>>;

/// The last fetch of a repository's default branch that worked.
pub(super) struct LastFetch {
    pub at: Instant,
    /// The full ref that it wrote.
    pub branch: String,
}

static WORKTREE_LOCKS: LazyLock<RepoLockMap<()>> = LazyLock::new(|| Mutex::new(HashMap::new()));

static FETCH_LOCKS: LazyLock<RepoLockMap<Option<LastFetch>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn lock_for<T: Default>(table: &LazyLock<RepoLockMap<T>>, repo_main: &Path) -> Arc<Mutex<T>> {
    let key = real(repo_main);
    let mut guard = table.lock().unwrap_or_else(|e| e.into_inner());
    Arc::clone(guard.entry(key).or_default())
}

/// Adds or removes a worktree. Hold it for that git command and its undoing, and nothing longer.
pub(super) fn with_worktree_lock<T>(repo_main: &Path, f: impl FnOnce() -> T) -> T {
    let lock = lock_for(&WORKTREE_LOCKS, repo_main);
    let _guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    f()
}

/// Finds and fetches the default branch, and knows what the last one who did so has.
pub(super) fn with_fetch_lock<T>(
    repo_main: &Path,
    f: impl FnOnce(&mut Option<LastFetch>) -> T,
) -> T {
    let lock = lock_for(&FETCH_LOCKS, repo_main);
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// Whether somebody holds the fetch lock of a repository.
#[cfg(test)]
pub(super) fn is_fetching(repo_main: &Path) -> bool {
    lock_for(&FETCH_LOCKS, repo_main).try_lock().is_err()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_support::{Intercept, SandboxRunner, Scratch};
    use crate::git::{Repository, fetch::start_point};
    use crate::run::{CommandRunner, RunOptions};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn start_point_serializes_same_repo_via_symlink_without_blocking_other_repos() {
        let repo_a = Scratch::new("fetch-lock-a");
        let repo_b = Scratch::new("fetch-lock-b");
        let symlink_a = {
            let link = repo_a.root.join("repo-a-link");
            std::os::unix::fs::symlink(&repo_a.main_dir, &link).unwrap();
            link
        };

        let (f1_tx, f1_rx) = mpsc::channel();
        let (f2_tx, f2_rx) = mpsc::channel();
        let (go_tx, go_rx) = mpsc::channel();
        let (f1_tx, f2_tx, go_rx) = (
            Mutex::new(Some(f1_tx)),
            Mutex::new(Some(f2_tx)),
            Mutex::new(Some(go_rx)),
        );
        let (active_a, max_active_a, fetches_a) = (
            AtomicUsize::new(0),
            AtomicUsize::new(0),
            AtomicUsize::new(0),
        );
        let blocking_fetch = Intercept::new(|p, a, opts| {
            if p != "git" || !a.contains(&"fetch") {
                return None;
            }
            let idx = fetches_a.fetch_add(1, Ordering::SeqCst);
            let cur = active_a.fetch_add(1, Ordering::SeqCst) + 1;
            max_active_a.fetch_max(cur, Ordering::SeqCst);
            if idx == 0 {
                // Acquiring the worktree lock while holding the fetch lock must not deadlock.
                with_worktree_lock(&repo_a.main_dir, || {});
                if let Some(tx) = f1_tx.lock().unwrap().take() {
                    let _ = tx.send(());
                }
                if let Some(rx) = go_rx.lock().unwrap().take() {
                    let _ = rx.recv();
                }
            } else if let Some(tx) = f2_tx.lock().unwrap().take() {
                let _ = tx.send(());
            }
            let out = SandboxRunner.run(
                p,
                a,
                RunOptions {
                    cwd: opts.cwd,
                    env: opts.env,
                    env_remove: opts.env_remove,
                    timeout: opts.timeout,
                    stdin_file: opts.stdin_file,
                    ends_with_us: opts.ends_with_us,
                },
            );
            active_a.fetch_sub(1, Ordering::SeqCst);
            Some(out)
        });

        let a = repo_a.repository("app-a");
        let a_via_link = Repository {
            main: symlink_a,
            label: "app-a".into(),
        };
        let b = repo_b.repository("app-b");
        thread::scope(|scope| {
            let t1 = scope.spawn(|| start_point(&repo_a.ctx(&blocking_fetch), &a).unwrap());
            f1_rx.recv_timeout(Duration::from_secs(5)).unwrap();

            // Unrelated repository must not block while repo A holds its fetch lock.
            let b_ref = start_point(&repo_b.ctx(&SandboxRunner), &b).unwrap();
            assert_eq!(b_ref, "refs/remotes/origin/main");

            // Same repository reached through a symlink must wait until t1 finishes.
            let t2 =
                scope.spawn(|| start_point(&repo_a.ctx(&blocking_fetch), &a_via_link).unwrap());
            assert!(
                f2_rx.recv_timeout(Duration::from_millis(80)).is_err(),
                "second fetch on the same repo (via symlink) must wait while first holds the fetch lock"
            );
            go_tx.send(()).unwrap();
            f2_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(t1.join().unwrap(), "refs/remotes/origin/main");
            assert_eq!(t2.join().unwrap(), "refs/remotes/origin/main");
        });
        assert_eq!(fetches_a.load(Ordering::SeqCst), 2);
        assert_eq!(max_active_a.load(Ordering::SeqCst), 1);
    }
}
