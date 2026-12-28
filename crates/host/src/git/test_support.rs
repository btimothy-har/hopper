//! Real repositories in a temporary folder, and runners that watch or fake git.

use super::{Checkout, Context, GitError, Repository, Setup, WorkingCopy};
use crate::run::{CommandOutput, CommandRunner, RunOptions, SystemRunner};
use crate::{Random, SystemRandom};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 2026-12-08 14:42:23 UTC.
pub(super) fn fixed_time() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_796_740_943)
}

/// Hands out the given numbers in turn.
pub(super) struct Dealt(Mutex<VecDeque<u64>>);
impl Dealt {
    pub(super) fn new(numbers: &[u64]) -> Self {
        Self(Mutex::new(numbers.iter().copied().collect()))
    }
}
impl Random for Dealt {
    fn bits(&self) -> u64 {
        self.0
            .lock()
            .unwrap()
            .pop_front()
            .expect("a number is left")
    }
}

pub(crate) struct SandboxRunner;
impl CommandRunner for SandboxRunner {
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        let mut env = options.env.to_vec();
        env.push(("GIT_CONFIG_NOSYSTEM", "1".into()));
        env.push(("GIT_CONFIG_GLOBAL", "/dev/null".into()));
        let opts = RunOptions {
            env: &env,
            ..options
        };
        SystemRunner.run(program, args, opts)
    }
}

pub(super) type Recorded = (String, Vec<String>, Vec<(String, String)>, Option<Duration>);

pub(super) struct Intercept<F> {
    pub(super) calls: Mutex<Vec<Recorded>>,
    hook: F,
}
impl<F: Fn(&str, &[&str], &RunOptions<'_>) -> Option<CommandOutput> + Send + Sync> Intercept<F> {
    pub(super) fn new(hook: F) -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            hook,
        }
    }
    pub(super) fn git_calls(&self) -> Vec<Vec<String>> {
        let g = self.calls.lock().unwrap();
        g.iter()
            .filter(|(p, ..)| p == "git")
            .map(|(_, a, ..)| a.clone())
            .collect()
    }
}
impl<F: Fn(&str, &[&str], &RunOptions<'_>) -> Option<CommandOutput> + Send + Sync> CommandRunner
    for Intercept<F>
{
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        let env = options
            .env
            .iter()
            .map(|(k, v)| ((*k).into(), v.clone()))
            .collect();
        self.calls.lock().unwrap().push((
            program.into(),
            args.iter().map(|s| (*s).into()).collect(),
            env,
            options.timeout,
        ));
        (self.hook)(program, args, &options)
            .unwrap_or_else(|| SandboxRunner.run(program, args, options))
    }
}

pub(super) fn cmd_out(code: i32, stdout: &str, stderr: &str) -> CommandOutput {
    CommandOutput {
        code,
        stdout: stdout.into(),
        stderr: stderr.into(),
    }
}

pub(crate) fn run_git(cwd: &Path, args: &[&str]) -> String {
    let mut full = vec![
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "-c",
        "commit.gpgsign=false",
    ];
    full.extend_from_slice(args);
    let opts = RunOptions {
        cwd: Some(cwd),
        ..Default::default()
    };
    let res = SandboxRunner.run("git", &full, opts);
    assert_eq!(res.code, 0, "git {args:?}: {}", res.stderr);
    res.stdout.trim().to_string()
}

pub(super) fn git_exit(cwd: &Path, args: &[&str]) -> i32 {
    SandboxRunner
        .run(
            "git",
            args,
            RunOptions {
                cwd: Some(cwd),
                ..Default::default()
            },
        )
        .code
}

pub(crate) fn commit_file(dir: &Path, rel: &str, text: &str) -> String {
    let full = dir.join(rel);
    if let Some(p) = full.parent() {
        fs::create_dir_all(p).unwrap();
    }
    fs::write(&full, text).unwrap();
    run_git(dir, &["add", rel]);
    run_git(dir, &["commit", "-q", "-m", &format!("change {rel}")]);
    run_git(dir, &["rev-parse", "HEAD"])
}

/// A copy whose remote answers, or whose test does not mind.
pub(super) fn make_copy(
    ctx: &Context<'_>,
    repository: &Repository,
    folder: &Path,
    setup: Option<(Setup<'_>, &str)>,
) -> Result<WorkingCopy, GitError> {
    super::make_copy(ctx, repository, folder, setup).map(|(copy, _)| copy)
}

pub(super) struct Scratch {
    pub(super) root: PathBuf,
    pub(super) copies: PathBuf,
    pub(super) origin: PathBuf,
    pub(super) peer: PathBuf,
    pub(super) main_dir: PathBuf,
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Scratch {
    pub(super) fn new(tag: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let raw = std::env::temp_dir().join(format!(
            "hopper-copies-{tag}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&raw).unwrap();
        let root = fs::canonicalize(&raw).unwrap();
        let (copies, origin, peer, main_dir) = (
            root.join("copies"),
            root.join("origin.git"),
            root.join("peer"),
            root.join("alpha"),
        );
        let (o, p, m) = (
            origin.to_str().unwrap(),
            peer.to_str().unwrap(),
            main_dir.to_str().unwrap(),
        );
        run_git(&root, &["init", "-q", "--bare", "-b", "main", o]);
        run_git(&root, &["clone", "-q", o, p]);
        for rel in ["areas/team-a", "areas/team-b", "tools/meta"] {
            fs::create_dir_all(peer.join(rel)).unwrap();
        }
        fs::write(peer.join("a.txt"), "one").unwrap();
        fs::write(peer.join(".gitignore"), "*.log\n").unwrap();
        fs::write(peer.join("areas/team-a/a.txt"), "a\n").unwrap();
        fs::write(peer.join("areas/team-b/b.txt"), "b\n").unwrap();
        fs::write(peer.join("tools/meta/cfg.yml"), "ok: true\n").unwrap();
        run_git(&peer, &["add", "-A"]);
        run_git(&peer, &["commit", "-q", "-m", "initial"]);
        run_git(&peer, &["push", "-q", "origin", "main"]);
        run_git(&root, &["clone", "-q", o, m]);
        Self {
            root,
            copies,
            origin,
            peer,
            main_dir,
        }
    }

    pub(super) fn repository(&self, label: &str) -> Repository {
        Repository {
            main: self.main_dir.clone(),
            label: label.into(),
        }
    }

    pub(super) fn ctx<'a>(&self, runner: &'a dyn CommandRunner) -> Context<'a> {
        self.ctx_with(runner, &SystemRandom)
    }

    pub(super) fn ctx_with<'a>(
        &self,
        runner: &'a dyn CommandRunner,
        random: &'a dyn Random,
    ) -> Context<'a> {
        Context {
            runner,
            random,
            pause: &|_| {},
            clock: &std::time::Instant::now,
            now: fixed_time(),
            copies: self.copies.clone(),
            checkout: Checkout::default(),
            ssh_command: None,
        }
    }

    pub(super) fn make(
        &self,
        runner: &dyn CommandRunner,
        folder: &Path,
    ) -> Result<WorkingCopy, GitError> {
        make_copy(&self.ctx(runner), &self.repository("alpha"), folder, None)
    }
}
