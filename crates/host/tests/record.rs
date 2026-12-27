//! What git's own hooks tell of a session, in throwaway repositories.

use hopper_domain::leftovers::{Change, Thing, Touch};
use hopper_domain::{JobId, SessionId};
use hopper_host::git::{
    Checkout, Context, GitError, Recording, Repository, recording_env, take_records,
};
use hopper_host::{SystemRandom, run::SystemRunner};
use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

struct Repo {
    root: PathBuf,
    main: PathBuf,
    env: Vec<(String, String)>,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn git_with(dir: &Path, env: &[(String, String)], args: &[&str]) -> (bool, String) {
    let who = ["-c", "user.name=t", "-c", "user.email=t@t"];
    let mut command = Command::new("git");
    command.arg("-C").arg(dir).args(who).args(args);
    command.env("GIT_CONFIG_NOSYSTEM", "1");
    command.env("GIT_CONFIG_GLOBAL", "/dev/null");
    command.envs(env.iter().map(|(name, value)| (name, value)));
    let out = command.output().expect("git runs");
    let said = [out.stdout, out.stderr].concat();
    (
        out.status.success(),
        String::from_utf8_lossy(&said).trim().to_owned(),
    )
}

impl Repo {
    fn new(tag: &str, count: Option<&str>) -> Self {
        let root = std::env::temp_dir().join(format!("record it's-{tag}-{}", std::process::id()));
        fs::create_dir_all(&root).expect("a folder");
        let root = fs::canonicalize(root).expect("a path");
        let main = root.join("main");
        fs::create_dir(&main).expect("a folder");
        let mut repo = Self {
            env: Vec::new(),
            main,
            root,
        };
        repo.person(&["init", "-q", "-b", "main"]);
        repo.person(&["commit", "-q", "--allow-empty", "-m", "first"]);
        let ctx = Context {
            runner: &SystemRunner,
            random: &SystemRandom,
            pause: &std::thread::sleep,
            clock: &std::time::Instant::now,
            now: SystemTime::now(),
            copies: repo.root.join("copies"),
            checkout: Checkout::default(),
            ssh_command: None,
        };
        let repository = Repository {
            main: repo.main.clone(),
            label: "main".into(),
        };
        let recording = Recording {
            program: &[env!("CARGO_BIN_EXE_hopper-record").to_owned()],
            file: &repo.file(),
            job: Some(&JobId::mint(7)),
            session: &SessionId::mint(9),
        };
        repo.env = recording_env(&ctx, &repository, &recording, count).expect("an environment");
        repo
    }

    fn file(&self) -> PathBuf {
        self.root.join("touched.log")
    }

    fn person(&self, args: &[&str]) {
        let (ok, said) = git_with(&self.main, &[], args);
        assert!(ok, "git {args:?}: {said}");
    }

    fn agent_in(&self, dir: &Path, args: &[&str]) {
        let (ok, said) = git_with(dir, &self.env, args);
        assert!(ok, "git {args:?}: {said}");
    }

    fn agent(&self, args: &[&str]) {
        self.agent_in(&self.main, args);
    }

    fn take(&self) -> Vec<Touch> {
        let all = RefCell::new(Vec::new());
        take_records(&self.file(), |found| {
            all.borrow_mut().extend(found);
            Ok::<(), GitError>(())
        })
        .expect("reads");
        all.into_inner()
    }

    /// In short words, each once.
    fn heard(&self) -> Vec<String> {
        let mut heard: Vec<String> = Vec::new();
        for touch in self.take() {
            assert_eq!(touch.job, Some(JobId::mint(7)));
            assert_eq!(touch.session, Some(SessionId::mint(9)));
            assert_eq!(Path::new(&touch.repository), self.main);
            let thing = match touch.thing {
                Thing::Branch(name) => name,
                Thing::Worktree(path) => {
                    let path = path.strip_prefix(&format!("{}/", self.root.display()));
                    format!("[{}]", path.expect("inside"))
                }
                Thing::Kept(_) => panic!("no hook tells of these"),
            };
            let did = match touch.change {
                Change::Made => "+",
                Change::Touched => "",
                Change::Gone => "-",
            };
            let line = format!("{did}{thing}");
            if !heard.contains(&line) {
                heard.push(line);
            }
        }
        heard
    }
}

const COMMIT: [&str; 5] = ["commit", "-q", "--allow-empty", "-m", "more"];

#[test]
fn a_session_records_the_branches_and_worktrees_that_it_makes_and_uses() {
    let repo = Repo::new("all", None);
    let config = fs::read(repo.main.join(".git/config")).expect("a config");
    let none: [&str; 0] = [];
    repo.person(&["branch", "theirs"]);
    assert_eq!(repo.heard(), none);

    repo.agent(&["branch", "one"]);
    assert_eq!(repo.heard(), ["+one"]);
    // Moved by force, which looks to git's hook as if it were new.
    repo.agent(&["branch", "-f", "theirs", "HEAD"]);
    assert_eq!(repo.heard(), none, "it was there already");
    repo.agent(&["switch", "-q", "one"]);
    assert_eq!(repo.heard(), ["one"]);
    repo.agent(&COMMIT);
    assert_eq!(repo.heard(), ["one"]);
    repo.agent(&["branch", "-f", "theirs", "HEAD"]);
    assert_eq!(repo.heard(), ["theirs"]);
    repo.agent(&["pack-refs", "--all"]);
    repo.agent(&["status"]);
    repo.agent(&["tag", "v1"]);
    assert_eq!(repo.heard(), none);

    let tree = repo.root.join("tree");
    let path = tree.to_str().expect("a path");
    repo.agent(&["worktree", "add", "-q", "-b", "two", path]);
    assert_eq!(repo.heard(), ["+two", "two", "[tree]", "+[tree]"]);
    repo.agent_in(&tree, &COMMIT);
    assert_eq!(repo.heard(), ["two", "[tree]"]);
    repo.agent_in(&tree, &["switch", "-q", "--detach"]);
    repo.heard();
    repo.agent_in(&tree, &COMMIT);
    assert_eq!(repo.heard(), ["[tree]"]);
    // From inside a worktree, as an operator does.
    let next = repo.root.join("next");
    let beside = next.to_str().expect("a path");
    repo.agent_in(&tree, &["worktree", "add", "-q", "-b", "three", beside]);
    let heard = repo.heard();
    for one in ["+three", "+[next]"] {
        assert!(heard.contains(&one.to_owned()), "{heard:?}");
    }
    repo.person(&["worktree", "remove", "--force", beside]);
    repo.person(&["worktree", "remove", "--force", path]);
    assert_eq!(repo.heard(), none);

    repo.agent(&["branch", "-D", "two"]);
    assert_eq!(repo.heard(), ["-two"]);
    repo.agent(&["branch", "-m", "one", "uno"]);
    assert_eq!(repo.heard()[..1], ["-one"]);
    assert_eq!(
        fs::read(repo.main.join(".git/config")).expect("a config"),
        config
    );
}

#[test]
fn the_hooks_and_settings_of_the_repository_still_count() {
    let repo = Repo::new("theirs", Some("1"));
    let hooks = repo.main.join(".husky");
    fs::create_dir(&hooks).expect("a folder");
    let hook = |name: &str, text: &str| {
        let path = hooks.join(name);
        fs::write(&path, format!("#!/bin/sh\n{text}\n")).expect("writes");
        fs::set_permissions(&path, PermissionsExt::from_mode(0o755)).expect("runs");
    };
    hook("pre-commit", "echo checked >> ../seen");
    hook("reference-transaction", "echo refs >> ../seen");
    repo.person(&["config", "core.hooksPath", ".husky"]);
    let mut env = repo.env.clone();
    // What the person's own environment holds under the count that was passed in.
    env.push(("GIT_CONFIG_KEY_0".into(), "user.name".into()));
    env.push(("GIT_CONFIG_VALUE_0".into(), "theirs".into()));
    let (ok, said) = git_with(&repo.main, &env, &["config", "--get-all", "user.name"]);
    assert!(ok && said.contains("theirs"), "{said}");

    let (ok, said) = git_with(&repo.main, &env, &["switch", "-qc", "one"]);
    assert!(ok, "{said}");
    let (ok, said) = git_with(&repo.main, &env, &COMMIT);
    assert!(ok, "{said}");
    let seen = fs::read_to_string(repo.root.join("seen")).expect("they ran");
    assert!(seen.contains("checked") && seen.contains("refs"), "{seen}");
    assert_eq!(repo.heard(), ["+one", "one"]);

    hook("pre-commit", "exit 1");
    let (ok, _) = git_with(&repo.main, &env, &COMMIT);
    assert!(!ok, "their hook says no");
}

#[test]
fn recording_never_stops_git() {
    let mut repo = Repo::new("broken", None);
    // The folder is gone, as after Hopper was removed.
    let away = repo.root.join("nowhere/touched.log").display().to_string();
    let file = repo.file().display().to_string().replace('\'', r"'\''");
    let away = away.replace('\'', r"'\''");
    for (_, value) in &mut repo.env {
        *value = value.replace(&file, &away);
    }
    repo.agent(&["branch", "one"]);
    let program = env!("CARGO_BIN_EXE_hopper-record");
    for (_, value) in &mut repo.env {
        *value = value.replace(program, "/no/such/program");
    }
    let (ok, said) = git_with(&repo.main, &repo.env, &["branch", "two"]);
    assert_eq!((ok, said.as_str()), (true, ""));
}

#[test]
fn another_repository_is_no_concern_of_ours() {
    let repo = Repo::new("other", None);
    let other = repo.root.join("other");
    fs::create_dir(&other).expect("a folder");
    repo.agent_in(&other, &["init", "-q", "-b", "main"]);
    repo.agent_in(&other, &COMMIT);
    repo.agent_in(&other, &["branch", "one"]);
    assert_eq!(repo.take(), []);
}

#[test]
fn records_that_could_not_be_kept_are_handed_out_again() {
    let repo = Repo::new("again", None);
    repo.agent(&["branch", "one"]);
    let failed = take_records(&repo.file(), |_| Err(GitError::new("full")));
    assert_eq!(failed, Err(GitError::new("full")));
    repo.agent(&["branch", "two"]);
    assert_eq!(repo.heard(), ["+one", "+two"]);
    assert_eq!(repo.take(), []);
}
