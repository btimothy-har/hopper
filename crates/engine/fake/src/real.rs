//! What the tests of every real engine set up and look at alike.

use crate::contract::{Rig, Run};
use crate::script::Script;
use hopper_engine::wire::TurnEnded;
use hopper_engine::{Engine, Entry, EntryKind, Models, Role};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Whether a test that cannot run is to fail, not to be skipped. `HOPPER_REQUIRE_ALL=1` says so for every one of them,
/// and the variable `name` for whatever needs one thing.
pub fn is_required(name: &str) -> bool {
    [name, "HOPPER_REQUIRE_ALL"]
        .iter()
        .any(|one| std::env::var_os(one).is_some())
}

/// Where the engine's program is, or `None` on a machine without it. The variable `required` turns that into a failure.
pub fn program(name: &str, required: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let found = std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|program| program.is_file());
    assert!(
        found.is_some() || !is_required(required),
        "{name} is not on the PATH"
    );
    found
}

/// A folder for one test, by its real path, with a repository in `work` and what [`Rig`] wants. `prefix` is short,
/// because an engine may put sockets below it.
pub fn folder(prefix: &str) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("{prefix}-{}-{number}", std::process::id());
    let folder = std::env::temp_dir().join(name);
    for part in ["work", "files", "home", "tmp"] {
        fs::create_dir_all(folder.join(part)).expect("a folder");
    }
    // git on a Mac makes up who commits, and on many Linux machines it refuses to. So it refuses here on both.
    fs::write(
        folder.join("home/.gitconfig"),
        "[user]\n\tuseConfigOnly = true\n",
    )
    .expect("a file");
    git(&folder.join("work"), &["init", "-q", "-b", "main"]);
    folder.canonicalize().expect("a real path")
}

/// The environment that every engine gets in such a folder. The machine's own would lead out of it.
pub fn env(folder: &Path) -> Vec<(String, String)> {
    let inside = |part: &str| folder.join(part).display().to_string();
    [
        ("PATH", std::env::var("PATH").expect("a PATH")),
        ("HOME", inside("home")),
        ("TMPDIR", inside("tmp")),
        ("SHELL", "/bin/sh".to_owned()),
        ("LANG", "en_US.UTF-8".to_owned()),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .to_vec()
}

struct Folder(PathBuf);

/// For how long the folder has to stay away.
const SETTLING: Duration = Duration::from_millis(300);

impl Drop for Folder {
    /// An engine may leave a helper that goes on without its session for a while, and that may only just have started. It
    /// then writes into the folder, and makes it anew. So whoever still uses it is ended first, and the folder goes once
    /// nobody is found: it is this test's alone.
    fn drop(&mut self) {
        let end = Instant::now() + Duration::from_secs(10);
        let mut gone = Instant::now();
        while gone.elapsed() < SETTLING && Instant::now() < end {
            let users = users_of(&self.0);
            for pid in &users {
                let kill = Command::new("kill").args(["-9", &pid.to_string()]).output();
                kill.expect("run kill");
            }
            if !users.is_empty() || self.0.exists() {
                gone = Instant::now();
            }
            if users.is_empty() {
                let _ = fs::remove_dir_all(&self.0);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The other processes that have a file open in this folder or work in it. On Linux also those that were started with an
/// environment that names it, and those whose files in it are gone.
fn users_of(folder: &Path) -> Vec<u32> {
    let mut found = Vec::new();
    if cfg!(target_os = "linux") {
        let named = format!("={}/", folder.display()).into_bytes();
        for entry in fs::read_dir("/proc").expect("/proc").flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse() else {
                continue;
            };
            let env = fs::read(entry.path().join("environ")).unwrap_or_default();
            let open = fs::read_dir(entry.path().join("fd")).into_iter().flatten();
            let mut links: Vec<_> = open.flatten().map(|file| file.path()).collect();
            links.push(entry.path().join("cwd"));
            let is_there =
                |link: &PathBuf| fs::read_link(link).is_ok_and(|at| at.starts_with(folder));
            if env.windows(named.len()).any(|part| part == named) || links.iter().any(is_there) {
                found.push(pid);
            }
        }
    } else if folder.exists() {
        // It fails when it finds nobody.
        let out = Command::new("lsof")
            .args(["-w", "-t", "+D"])
            .arg(folder)
            .output();
        let out = String::from_utf8(out.expect("run lsof").stdout).expect("text");
        found.extend(out.lines().filter_map(|pid| pid.parse::<u32>().ok()));
    }
    found.retain(|pid| *pid != std::process::id());
    found
}

/// Writes the engine's files into its folder, which goes when the test ends.
pub fn rig(engine: impl Engine + 'static, folder: PathBuf, env: Vec<(String, String)>) -> Rig {
    for file in engine.files() {
        let path = folder.join("files").join(file.path);
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, file.contents).expect("a file");
    }
    let env = env.into_iter();
    Rig {
        engine: Box::new(engine),
        role: Role::Foreman,
        models: Models::default(),
        env: env
            .map(|(name, value)| (name.into(), value.into()))
            .collect(),
        patience: Duration::from_secs(30),
        keep: Box::new(Folder(folder.clone())),
        folder,
    }
}

/// Everything that the stand-in for a model was asked, oldest first.
#[derive(Clone, Default)]
pub struct Requests(Arc<Mutex<Vec<Value>>>);

impl Requests {
    fn lock(&self) -> MutexGuard<'_, Vec<Value>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers with how many there were before.
    pub fn add(&self, body: &Value) -> usize {
        let mut requests = self.lock();
        requests.push(body.clone());
        requests.len() - 1
    }

    pub fn all(&self) -> Vec<Value> {
        self.lock().clone()
    }
}

/// Plays one script to its end and answers with the end and the conversation.
pub fn play(rig: Rig, script: &Script) -> (Run, TurnEnded, Vec<Entry>) {
    let mut run = rig.start();
    let post = run.server.post(&script.words());
    let end = run.end_of(&post);
    let entries = run.entries(|kind| matches!(kind, EntryKind::Said { .. }));
    (run, end, entries)
}

/// What the tool calls returned, and whether they failed.
pub fn returned(entries: &[Entry]) -> Vec<(String, bool)> {
    let results = entries.iter().filter_map(|entry| match &entry.kind {
        EntryKind::Returned { text, failed, .. } => Some((text.clone(), *failed)),
        _ => None,
    });
    results.collect()
}

/// Runs git as somebody with a name, and answers with what it said.
pub fn git(folder: &Path, args: &[&str]) -> String {
    try_git(folder, args).unwrap_or_else(|said| panic!("{args:?}: {said}"))
}

/// Like `git`, but a git that fails is an answer too, for who polls with `until_git`.
pub fn try_git(folder: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git");
    if !out.status.success() {
        return Err(format!("{out:?}"));
    }
    Ok(String::from_utf8(out.stdout)
        .expect("text")
        .trim()
        .to_owned())
}

/// Asks until what git says holds. A git that fails means "not yet": `git worktree list` can fail while a worktree is
/// being removed.
pub fn until_git(
    limit: Duration,
    what: &str,
    mut ask: impl FnMut() -> Result<String, String>,
    holds: impl Fn(&str) -> bool,
) {
    let deadline = Instant::now() + limit;
    loop {
        let said = ask();
        if said.as_deref().is_ok_and(&holds) {
            return;
        }
        assert!(Instant::now() < deadline, "it never came: {what}: {said:?}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Stdio;

    #[test]
    fn a_git_that_fails_once_is_asked_again() {
        let mut answers = [Err("fatal: Invalid path".to_owned()), Ok("one".to_owned())].into_iter();
        let ask = || answers.next().expect("no more is asked");
        until_git(Duration::from_secs(5), "one", ask, |said| said == "one");
    }

    #[test]
    #[should_panic(expected = "fatal: Invalid path")]
    fn a_git_that_goes_on_failing_fails_the_poll_with_its_words() {
        let ask = || Err("fatal: Invalid path".to_owned());
        until_git(Duration::from_millis(100), "one", ask, |_| true);
    }

    #[test]
    fn a_helper_that_outlives_its_session_does_not_bring_the_folder_back() {
        let folder = folder("hf");
        let kept = Folder(folder.clone());
        // It has a file open, and writes again a second later.
        let script = "exec 3>open; echo; sleep 1; mkdir -p \"$0\" && echo late >\"$0/late\"";
        let mut helper = Command::new("/bin/sh")
            .args(["-c", script])
            .arg(folder.join("home"))
            .current_dir(folder.join("tmp"))
            .stdout(Stdio::piped())
            .spawn()
            .expect("start it");
        let mut said = helper.stdout.take().expect("its output");
        std::io::Read::read_exact(&mut said, &mut [0]).expect("it has the file open");
        drop(kept);
        helper.wait().expect("wait");
        std::thread::sleep(Duration::from_secs(1));
        assert!(!folder.exists());
    }

    /// One that has only just started has nothing open there yet.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_helper_that_only_knows_the_folder_is_ended_too() {
        let folder = folder("hf");
        let kept = Folder(folder.clone());
        let mut helper = Command::new("sleep")
            .arg("30")
            .env("HOME", folder.join("home"))
            .spawn()
            .expect("start it");
        drop(kept);
        assert!(!helper.wait().expect("wait").success(), "it was not ended");
        assert!(!folder.exists());
    }
}
