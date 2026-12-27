//! What runs below a program, and seeing to it that all of it ends.
//!
//! An engine starts its commands in sessions of their own, so no signal to a group reaches them. Who started whom does,
//! for as long as the one in between runs. What has let go of its parent by the time somebody looks is not found.

use crate::run::{CommandRunner, RunOptions, SystemRunner};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// When a program started, as the system writes it. An id is given to another program once its own has ended, and the
/// two together never are.
type Born = String;

/// Every program that runs, by its id: which one started it, and when.
type Running = BTreeMap<libc::pid_t, (libc::pid_t, Born)>;

const LOOK_AGAIN: Duration = Duration::from_millis(50);

/// How long each thing may take that ends programs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Patience {
    /// To end by itself, once its parent was told to.
    pub(crate) by_itself: Duration,
    /// After it was asked to end.
    pub(crate) asked: Duration,
    /// To be gone after it was killed.
    pub(crate) killed: Duration,
}

/// A program and all below it, as it was noted.
#[derive(Debug, Default)]
pub(crate) struct Tree(BTreeMap<libc::pid_t, Born>);

impl Tree {
    /// Notes the program with this id and what is below it.
    pub(crate) fn of(top: libc::pid_t) -> Result<Self, String> {
        let running = running()?;
        // The first program of all is everybody's parent, and is never what somebody means to end.
        let born = running.get(&top).filter(|_| top > 1);
        let mut tree = Self(
            born.map(|(_, born)| (top, born.clone()))
                .into_iter()
                .collect(),
        );
        tree.grow(&running);
        Ok(tree)
    }

    /// Adds what those that still run have started, and what that has started.
    fn grow(&mut self, running: &Running) {
        loop {
            let new: Vec<_> = running
                .iter()
                .filter(|(id, (parent, _))| !self.is(running, **id) && self.is(running, *parent))
                .map(|(id, (_, born))| (*id, born.clone()))
                .collect();
            if new.is_empty() {
                return;
            }
            self.0.extend(new);
        }
    }

    /// Whether this id belongs to a noted program now.
    fn is(&self, running: &Running, id: libc::pid_t) -> bool {
        let noted = self.0.get(&id);
        noted.is_some_and(|born| running.get(&id).is_some_and(|(_, now)| now == born))
    }

    fn left(&self, running: &Running) -> Vec<libc::pid_t> {
        let ids = self.0.keys().copied();
        ids.filter(|id| self.is(running, *id)).collect()
    }

    /// Waits until none is left, for as long as `limit`. What they start meanwhile counts too.
    fn is_gone_within(&mut self, limit: Duration) -> Result<bool, String> {
        let begun = Instant::now();
        loop {
            let running = running()?;
            self.grow(&running);
            if self.left(&running).is_empty() {
                return Ok(true);
            }
            if begun.elapsed() >= limit {
                return Ok(false);
            }
            std::thread::sleep(LOOK_AGAIN);
        }
    }

    #[allow(unsafe_code)]
    fn send(&mut self, signal: libc::c_int) -> Result<(), String> {
        // Looked up right before, so that no id is of another program by now.
        let running = running()?;
        self.grow(&running);
        for id in self.left(&running) {
            // SAFETY: takes two integers and touches no memory. The id is above 1, so it means one program.
            unsafe { libc::kill(id, signal) };
        }
        Ok(())
    }

    /// Sees to it that all of it ends, after its top was told to. Comes back once none is left.
    pub(crate) fn end(mut self, patience: Patience) -> Result<(), String> {
        if self.is_gone_within(patience.by_itself)? {
            return Ok(());
        }
        self.send(libc::SIGTERM)?;
        if self.is_gone_within(patience.asked)? {
            return Ok(());
        }
        let begun = Instant::now();
        // More than once, since one may have started another right before its end.
        while begun.elapsed() < patience.killed {
            self.send(libc::SIGKILL)?;
            if self.is_gone_within(Duration::from_millis(500))? {
                return Ok(());
            }
        }
        Err("some of what the program started does not end, although it was killed".to_owned())
    }
}

/// One that is dead and that nobody has waited for does not count.
fn running() -> Result<Running, String> {
    if cfg!(target_os = "linux") {
        let all = std::fs::read_dir("/proc").map_err(|e| format!("/proc cannot be read: {e}"))?;
        // One that ends while this looks has no file any more.
        let stats = all.flatten().filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            Some((id, std::fs::read_to_string(entry.path().join("stat")).ok()?))
        });
        return Ok(stats
            .filter_map(|(id, stat)| Some((id, of_stat(&stat)?)))
            .collect());
    }
    let options = RunOptions {
        env: &[("LC_ALL", "C".to_owned())],
        ..Default::default()
    };
    let out = SystemRunner.run("/bin/ps", &["-axo", "pid=,ppid=,stat=,lstart="], options);
    if out.code != 0 {
        return Err(format!(
            "the programs that run cannot be listed: {}",
            out.stderr.trim()
        ));
    }
    Ok(out.stdout.lines().filter_map(of_ps).collect())
}

/// The parent and the start from a line of Linux. The program's name stands in brackets and can hold anything.
fn of_stat(stat: &str) -> Option<(libc::pid_t, Born)> {
    let (_, rest) = stat.rsplit_once(')')?;
    let words: Vec<&str> = rest.split_whitespace().collect();
    let is_dead = matches!(*words.first()?, "Z" | "X");
    (!is_dead).then_some((words.get(1)?.parse().ok()?, (*words.get(19)?).to_owned()))
}

/// macOS can leave the state of a program blank.
fn of_ps(line: &str) -> Option<(libc::pid_t, (libc::pid_t, Born))> {
    let words: Vec<&str> = line.split_whitespace().collect();
    // "Mon Dec 28 02:22:01 2026"
    let (before, born) = words.split_at_checked(words.len().checked_sub(5)?)?;
    let is_dead = before.get(2).is_some_and(|state| state.starts_with('Z'));
    let [id, parent] = [before.first()?, before.get(1)?].map(|word| word.parse().ok());
    (!is_dead).then_some((id?, (parent?, born.join(" "))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command};

    const SHORT: Patience = Patience {
        by_itself: Duration::from_millis(100),
        asked: Duration::from_millis(100),
        killed: Duration::from_secs(10),
    };

    /// It ends by itself after a minute.
    fn sleeper() -> (Child, libc::pid_t) {
        let child = Command::new("sleep").arg("60").spawn().expect("sleep");
        let id = libc::pid_t::try_from(child.id()).expect("an id");
        (child, id)
    }

    #[test]
    fn an_id_that_belongs_to_another_program_by_now_is_left_alone() {
        let (mut child, id) = sleeper();
        let mut noted = Tree::of(id).expect("a look");
        assert_eq!(noted.0.keys().copied().collect::<Vec<_>>(), [id]);
        noted.0.insert(id, "long ago".to_owned());
        assert_eq!(noted.end(SHORT), Ok(()));
        let still_runs = child.try_wait().expect("a look").is_none();
        child.kill().expect("kill");
        child.wait().expect("wait");
        assert!(still_runs);
    }

    #[test]
    fn a_line_says_who_started_a_program_and_when() {
        let born = "Mon Dec 28 02:22:01 2026".to_owned();
        for (line, wanted) in [
            (
                "  42     7 Ss   Mon Dec 28 02:22:01 2026",
                Some((42, (7, born.clone()))),
            ),
            (
                "  42     7      Mon Dec 28 02:22:01 2026",
                Some((42, (7, born))),
            ),
            ("  42     7 Z    Mon Dec 28 02:22:01 2026", None),
            ("", None),
        ] {
            assert_eq!(of_ps(line), wanted, "{line}");
        }
        let after = "7 42 42 0 -1 4194304 1 0 0 0 0 0 0 0 20 0 1 0 98765 1000 1";
        let stat = |state: &str| format!("42 (a) b) {state} {after}");
        assert_eq!(of_stat(&stat("S")), Some((7, "98765".to_owned())));
        assert_eq!(of_stat(&stat("Z")), None);
    }
}
