//! Records which branches and worktrees the agents make and use, through git's own hooks.
//!
//! The hooks are set in the environment of a session and nowhere else, so the person's repository and git settings stay
//! as they are, and what the person does themselves is not recorded. The hooks run beside those of the repository. They
//! need git 2.54. An older git passes over the settings, and then only what Hopper makes itself is recorded.
//!
//! git calls no hook when a branch is renamed (only the old name is seen to go), nor when a worktree is moved or removed.
//! [`super::leftovers`] makes up for that.

use super::{Checkout, Context, Git, GitError, Repository, real};
use crate::random::SystemRandom;
use crate::run::SystemRunner;
use hopper_domain::leftovers::{Change, Thing, Touch};
use hopper_domain::{JobId, SessionId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const REFS: &str = "reference-transaction";
const CHECKOUT: &str = "post-checkout";
/// What the names of our hooks begin with in git's settings.
const OURS: &str = "hook.hopper-";

/// Who works in a repository, and where to write down what they do to it.
pub struct Recording<'a> {
    /// What calls [`record`] with the words that follow it.
    pub program: &'a [String],
    pub file: &'a Path,
    pub job: Option<&'a JobId>,
    pub session: &'a SessionId,
}

/// The settings that make git record what a session does in this repository, for its environment. `count` is the
/// `GIT_CONFIG_COUNT` it has already, since the person may use that too.
pub fn recording_env(
    ctx: &Context<'_>,
    repository: &Repository,
    recording: &Recording<'_>,
    count: Option<&str>,
) -> Result<Vec<(String, String)>, GitError> {
    let first: usize = match count {
        None | Some("") => 0,
        Some(count) => count
            .parse()
            .map_err(|_| GitError::new("GIT_CONFIG_COUNT is no number"))?,
    };
    let common = common_dir(&Git {
        ctx,
        dir: &repository.main,
    })
    .ok_or_else(|| GitError::new("git does not say where the repository keeps its files"))?;
    let job = recording.job.map_or("-", JobId::as_str);
    let file = recording.file.to_string_lossy();
    let common = common.to_string_lossy();
    let main = repository.main.to_string_lossy();
    let words = recording.program.iter().map(String::as_str);
    let words = words.chain([&file, &common, &main, job, recording.session.as_str()]);
    let call: Vec<String> = words.map(quoted).collect();
    let call = call.join(" ");
    let mut env = Vec::new();
    let mut at = first;
    for event in [REFS, CHECKOUT] {
        // git takes a failing hook for a no, and nothing here may stop a git command.
        let command = format!("f() {{ {call} {event} \"$@\" 2>/dev/null || :; }}; f");
        for (key, value) in [("command", command.as_str()), ("event", event)] {
            env.push((
                format!("GIT_CONFIG_KEY_{at}"),
                format!("{OURS}{event}.{key}"),
            ));
            env.push((format!("GIT_CONFIG_VALUE_{at}"), value.to_owned()));
            at += 1;
        }
    }
    env.push(("GIT_CONFIG_COUNT".to_owned(), at.to_string()));
    Ok(env)
}

/// Takes those settings out again, for an environment that came from a session, as when an agent started the server. The
/// person's own stay, and are numbered anew.
pub(crate) fn without_recording(mut env: Vec<(String, String)>) -> Vec<(String, String)> {
    let get = |name: &str| {
        env.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    };
    let all = (0..env.len()).map_while(|at| {
        let key = get(&format!("GIT_CONFIG_KEY_{at}"))?;
        Some((key.clone(), get(&format!("GIT_CONFIG_VALUE_{at}"))?.clone()))
    });
    let (ours, theirs): (Vec<_>, Vec<_>) = all.partition(|(key, _)| key.starts_with(OURS));
    if ours.is_empty() {
        return env;
    }
    env.retain(|(name, _)| {
        !name.starts_with("GIT_CONFIG_KEY_") && !name.starts_with("GIT_CONFIG_VALUE_")
    });
    env.retain(|(name, _)| name != "GIT_CONFIG_COUNT");
    if !theirs.is_empty() {
        env.push(("GIT_CONFIG_COUNT".to_owned(), theirs.len().to_string()));
    }
    for (at, (key, value)) in theirs.into_iter().enumerate() {
        env.push((format!("GIT_CONFIG_KEY_{at}"), key));
        env.push((format!("GIT_CONFIG_VALUE_{at}"), value));
    }
    env
}

fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

fn common_dir(git: &Git<'_>) -> Option<PathBuf> {
    let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let out = git.run(&args);
    (out.code == 0).then(|| real(Path::new(out.stdout.trim_end_matches('\n'))))
}

/// One line of the file.
#[derive(Serialize, Deserialize)]
struct Line {
    at: i64,
    repository: String,
    job: Option<String>,
    session: String,
    kind: Kind,
    name: String,
    change: Did,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Branch,
    Worktree,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Did {
    Made,
    Touched,
    Gone,
}

/// What git calls as a hook, with the words from [`recording_env`] and git's own after them. Whatever goes wrong here
/// is passed over: the git command matters more than the record of it.
pub fn record(args: &[OsString]) {
    let words: Vec<String> = args
        .iter()
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    let [file, common, main, job, session, event, rest @ ..] = words.as_slice() else {
        return;
    };
    let mut said = String::new();
    if event == REFS && io::stdin().read_to_string(&mut said).is_err() {
        return;
    }
    let ctx = Context {
        runner: &SystemRunner,
        random: &SystemRandom,
        pause: &std::thread::sleep,
        clock: &std::time::Instant::now,
        now: SystemTime::now(),
        copies: PathBuf::new(),
        checkout: Checkout::default(),
        ssh_command: None,
    };
    let hook = Hook {
        git: Git {
            ctx: &ctx,
            dir: Path::new("."),
        },
        common: Path::new(common),
    };
    let found = match event.as_str() {
        REFS => hook.refs(rest, &said),
        CHECKOUT => hook.checkout(rest),
        _ => return,
    };
    let at = ctx.now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let line = |(kind, name, change)| Line {
        at: i64::try_from(at.as_millis()).unwrap_or(i64::MAX),
        repository: main.clone(),
        job: (job != "-").then(|| job.clone()),
        session: session.clone(),
        kind,
        name,
        change,
    };
    let lines: Vec<Line> = found.into_iter().map(line).collect();
    if let Err(e) = write(Path::new(file), &lines) {
        eprintln!("hopper: cannot record this: {e}");
    }
}

type Found = Vec<(Kind, String, Did)>;

fn is_nothing(oid: &str) -> bool {
    !oid.is_empty() && oid.bytes().all(|b| b == b'0')
}

struct Hook<'a> {
    git: Git<'a>,
    common: &'a Path,
}

impl Hook<'_> {
    /// git tells of a change to refs before it makes it and after. It names no old commit for a new branch, for one that
    /// is moved by force, and for each branch when it packs them, which its own housekeeping does. What there is before
    /// the change tells these apart.
    fn refs(&self, args: &[String], said: &str) -> Found {
        let state = args.first().map(String::as_str).unwrap_or_default();
        let mut unsure = Vec::new();
        let mut moved = Vec::new();
        let mut going = Vec::new();
        let mut moves_here = false;
        for line in said.lines() {
            let mut parts = line.splitn(3, ' ');
            let (Some(old), Some(new), Some(name)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            moves_here |= name == "HEAD";
            let Some(branch) = name.strip_prefix("refs/heads/") else {
                continue;
            };
            match (is_nothing(old), is_nothing(new)) {
                (_, true) => going.push(branch),
                (true, false) => unsure.push((branch, new)),
                (false, false) => moved.push(branch),
            }
        }
        let matters = match state {
            "prepared" | "aborted" => !unsure.is_empty(),
            "committed" => moves_here || !moved.is_empty() || !going.is_empty(),
            _ => false,
        };
        if !matters || !self.is_here() {
            return Vec::new();
        }
        let branch = |name: &str, did| (Kind::Branch, name.to_owned(), did);
        let now = self.branches();
        if state != "committed" {
            let did = |(name, new): (&str, &str)| match (state, now.get(name)) {
                ("prepared", None) => Some(branch(name, Did::Made)),
                ("prepared", Some(tip)) if tip != new => Some(branch(name, Did::Touched)),
                ("aborted", None) => Some(branch(name, Did::Gone)),
                _ => None,
            };
            return unsure.into_iter().filter_map(did).collect();
        }
        let here = (moves_here || !moved.is_empty()).then(|| self.worktree());
        let moved = moved.into_iter().map(|name| branch(name, Did::Touched));
        // A branch that was packed goes from the file it had alone.
        let gone = going.into_iter().filter(|name| !now.contains_key(*name));
        moved
            .chain(gone.map(|name| branch(name, Did::Gone)))
            .chain(
                here.flatten()
                    .map(|path| (Kind::Worktree, path, Did::Touched)),
            )
            .collect()
    }

    /// Files were checked out: in a new worktree, on another branch, or some of them.
    fn checkout(&self, args: &[String]) -> Found {
        if !self.is_here() {
            return Vec::new();
        }
        let mut found: Found = Vec::new();
        if let Some(path) = self.worktree() {
            let is_new = args.first().is_some_and(|old| is_nothing(old));
            let did = if is_new { Did::Made } else { Did::Touched };
            found.push((Kind::Worktree, path, did));
        }
        let head = self.git.run(&["symbolic-ref", "-q", "HEAD"]);
        if let Some(branch) = head.stdout.trim().strip_prefix("refs/heads/") {
            found.push((Kind::Branch, branch.to_owned(), Did::Touched));
        }
        found
    }

    /// Agents use other repositories too, such as those their tests make.
    fn is_here(&self) -> bool {
        let common = common_dir(&self.git);
        if common.is_none() {
            eprintln!("hopper: git does not say which repository this is");
        }
        common.is_some_and(|common| common == self.common)
    }

    /// Every local branch and its commit.
    fn branches(&self) -> HashMap<String, String> {
        let format = "--format=%(objectname) %(refname)";
        let out = self.git.run(&["for-each-ref", format, "refs/heads"]);
        let split = |line: &str| {
            let (tip, name) = line.split_once(" refs/heads/")?;
            Some((name.to_owned(), tip.to_owned()))
        };
        out.stdout.lines().filter_map(split).collect()
    }

    /// The linked worktree that git works in, if it is in one.
    fn worktree(&self) -> Option<String> {
        let own = self.git.run(&["rev-parse", "--absolute-git-dir"]);
        let own = real(Path::new(own.stdout.trim_end_matches('\n')));
        if own == self.common {
            return None;
        }
        let link = fs::read_to_string(own.join("gitdir")).ok()?;
        let top = own.join(link.trim_end_matches('\n'));
        Some(real(top.parent()?).to_string_lossy().into_owned())
    }
}

/// Held while a line is added or the file is taken away, so that no line falls between.
fn locked(file: &Path) -> io::Result<File> {
    let lock = OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(file.with_extension("lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn write(file: &Path, lines: &[Line]) -> io::Result<()> {
    if lines.is_empty() {
        return Ok(());
    }
    let mut text = String::new();
    for line in lines {
        text.push_str(&serde_json::to_string(line)?);
        text.push('\n');
    }
    let _lock = locked(file)?;
    OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(file)?
        .write_all(text.as_bytes())
}

/// Hands what was recorded since the last time to `keep`, oldest first. It is handed out again when `keep` fails, or
/// when this process ends before that is done.
pub fn take_records<E>(file: &Path, keep: impl Fn(Vec<Touch>) -> Result<(), E>) -> Result<(), E>
where
    E: From<GitError>,
{
    let wrong = |e: io::Error| GitError::new(format!("read {}: {e}", file.display()));
    let taken = file.with_extension("taken");
    // Twice, since the first round may only finish what an earlier one left.
    for _ in 0..2 {
        if !taken.exists() {
            if !file.exists() {
                return Ok(());
            }
            let _lock = locked(file).map_err(wrong)?;
            fs::rename(file, &taken).map_err(wrong)?;
        }
        let text = fs::read_to_string(&taken).map_err(wrong)?;
        keep(text.lines().filter_map(touch).collect())?;
        fs::remove_file(&taken).map_err(wrong)?;
    }
    Ok(())
}

/// A line that was cut off by a full disk is passed over.
fn touch(line: &str) -> Option<Touch> {
    let line: Line = serde_json::from_str(line).ok()?;
    Some(Touch {
        repository: line.repository,
        thing: match line.kind {
            Kind::Branch => Thing::Branch(line.name),
            Kind::Worktree => Thing::Worktree(line.name),
        },
        change: match line.change {
            Did::Made => Change::Made,
            Did::Touched => Change::Touched,
            Did::Gone => Change::Gone,
        },
        job: line.job.and_then(|id| JobId::parse(&id).ok()),
        session: Some(SessionId::parse(&line.session).ok()?),
        at: line.at,
    })
}
