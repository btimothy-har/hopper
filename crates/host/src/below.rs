//! What runs below a program, and seeing to it that all of it ends.
//!
//! An engine starts its commands in sessions of their own, so no signal to a group reaches them. Who started whom does,
//! for as long as the one in between runs. After that the session tells, when somebody noted still leads it. What has let
//! go of both by the time somebody looks is not found.

use crate::run::{CommandRunner, RunOptions, SystemRunner};
use serde_json::json;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// When a program started, as the system writes it. Linux counts from the start of the machine, so there it says which
/// start of it that was. An id is given to another program once its own has ended, and the two together never are.
type Born = String;

/// Every program that runs, by its id.
type Running = BTreeMap<libc::pid_t, Program>;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Program {
    /// Which one started it. The first program of all, once that one has ended.
    parent: libc::pid_t,
    born: Born,
}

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

/// Programs with all below them, as they were noted. The one that notes is never among them, nor what it started: it
/// may run below the very program that it ends, and has to live to see that through.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tree(BTreeMap<libc::pid_t, Born>);

impl Tree {
    /// Notes the program with this id and what is below it.
    pub(crate) fn of(top: libc::pid_t) -> Result<Self, String> {
        let running = running()?;
        let mut tree = Self::default();
        // The first program of all is everybody's parent, and is never what somebody means to end.
        if let Some(program) = running.get(&top)
            && top > 1
            && top != own_id()
        {
            tree.0.insert(top, program.born.clone());
        }
        tree.grow(&running);
        Ok(tree)
    }

    /// Notes what runs in the session with this id and what is below that, also once its leader has ended.
    pub(crate) fn in_session(leader: libc::pid_t) -> Result<Self, String> {
        let running = running()?;
        let in_it = |id: libc::pid_t| leader > 1 && id != own_id() && session_of(id) == leader;
        let noted = running.iter().filter(|(id, _)| in_it(**id));
        let noted = noted.map(|(id, program)| (*id, program.born.clone()));
        let mut tree = Self(noted.collect());
        tree.grow(&running);
        Ok(tree)
    }

    /// For another process to end later. An id is worth nothing without the start beside it.
    pub(crate) fn to_text(&self) -> String {
        json!(self.0).to_string()
    }

    pub(crate) fn from_text(text: &str) -> Result<Self, String> {
        let noted = serde_json::from_str(text);
        noted
            .map(Self)
            .map_err(|_| "what was noted of its programs cannot be read".to_owned())
    }

    /// Notes what those in it have started since. It has to happen before they end: nothing leads to it afterwards.
    pub(crate) fn follow(&mut self) -> Result<(), String> {
        self.grow(&running()?);
        Ok(())
    }

    pub(crate) fn add(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    /// Adds what those that still run have started, what runs in a session that one of them leads, and so on.
    fn grow(&mut self, running: &Running) {
        let me = own_id();
        loop {
            let is_new = |id: libc::pid_t, program: &Program| {
                id != me
                    && !self.is(running, id)
                    && (self.is(running, program.parent) || self.is(running, session_of(id)))
            };
            let new: Vec<_> = running
                .iter()
                .filter(|(id, program)| is_new(**id, program))
                .map(|(id, program)| (*id, program.born.clone()))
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
        noted.is_some_and(|born| running.get(&id).is_some_and(|now| now.born == *born))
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
    pub(crate) fn end(&mut self, patience: Patience) -> Result<(), String> {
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

fn own_id() -> libc::pid_t {
    libc::pid_t::try_from(std::process::id()).unwrap_or(0)
}

/// The id of the program that leads the session, or led it. Below 1 when that cannot be said.
#[allow(unsafe_code)]
fn session_of(id: libc::pid_t) -> libc::pid_t {
    // SAFETY: takes an integer and touches no memory.
    unsafe { libc::getsid(id) }
}

/// One that is dead and that nobody has waited for does not count.
fn running() -> Result<Running, String> {
    if cfg!(target_os = "linux") {
        let unreadable = |e| format!("/proc cannot be read: {e}");
        let all = std::fs::read_dir("/proc").map_err(unreadable)?;
        let boot =
            std::fs::read_to_string("/proc/sys/kernel/random/boot_id").map_err(unreadable)?;
        // One that ends while this looks has no file any more.
        let stats = all.flatten().filter_map(|entry| {
            let id = entry.file_name().to_str()?.parse().ok()?;
            Some((id, std::fs::read_to_string(entry.path().join("stat")).ok()?))
        });
        return Ok(stats
            .filter_map(|(id, stat)| {
                let mut program = of_stat(&stat)?;
                program.born = format!("{} {}", boot.trim(), program.born);
                Some((id, program))
            })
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

/// The whole command line of a program that runs, its arguments joined by spaces. Just after a start, Linux can still
/// give the line of the one that started it: it lets that one go on before the new program's memory is in place. Then
/// for a moment there is none, and then the program's own.
pub(crate) fn command_line(pid: libc::pid_t) -> Option<String> {
    if cfg!(target_os = "linux") {
        let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
        return of_proc(&raw);
    }
    let out = SystemRunner.run(
        "/bin/ps",
        // Twice, or it cuts a long line short.
        &["-ww", "-o", "args=", "-p", &pid.to_string()],
        RunOptions::default(),
    );
    (out.code == 0).then_some(out.stdout)
}

/// The bytes that `/proc/<pid>/cmdline` gave, joined by spaces. Empty bytes are no line: the new program's memory is in
/// place and its arguments are not noted there yet, so nothing is known until they are.
fn of_proc(raw: &[u8]) -> Option<String> {
    (!raw.is_empty()).then(|| String::from_utf8_lossy(raw).replace('\0', " "))
}

/// From a line of Linux. The program's name stands in brackets and can hold anything.
fn of_stat(stat: &str) -> Option<Program> {
    let (_, rest) = stat.rsplit_once(')')?;
    let words: Vec<&str> = rest.split_whitespace().collect();
    let is_dead = matches!(*words.first()?, "Z" | "X");
    (!is_dead).then_some(Program {
        parent: words.get(1)?.parse().ok()?,
        born: (*words.get(19)?).to_owned(),
    })
}

/// macOS can leave the state of a program blank.
fn of_ps(line: &str) -> Option<(libc::pid_t, Program)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    // "Mon Dec 28 02:22:01 2026"
    let (before, born) = words.split_at_checked(words.len().checked_sub(5)?)?;
    let is_dead = before.get(2).is_some_and(|state| state.starts_with('Z'));
    let [id, parent] = [before.first()?, before.get(1)?].map(|word| word.parse().ok());
    let program = Program {
        parent: parent?,
        born: born.join(" "),
    };
    (!is_dead).then_some((id?, program))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;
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

    /// Nothing is read from the system here: the bytes are given, as they are before a program is set up.
    #[test]
    fn an_empty_command_line_is_not_known_yet() {
        assert_eq!(of_proc(b""), None);
        assert_eq!(of_proc(b"sleep\0x\0"), Some("sleep x ".to_owned()));
    }

    #[test]
    fn the_command_line_of_a_program_is_read_whole() {
        let long = "x".repeat(3000);
        // Its own name is the long part, since `sleep` takes no other words.
        let mut child = Command::new("sleep")
            .arg0(&long)
            .arg("60")
            .spawn()
            .expect("sleep");
        let id = libc::pid_t::try_from(child.id()).expect("an id");
        // The system may not have set the program up yet. Until it has, the line is this test's own or none.
        let end = Instant::now() + Duration::from_secs(10);
        let (came, last) = loop {
            let said = command_line(id);
            let came = said.as_ref().is_some_and(|line| line.contains(&long));
            if came || Instant::now() >= end {
                break (came, said);
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        child.kill().expect("our own");
        child.wait().expect("an end");
        assert!(came, "the last line read: {last:?}");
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
    fn what_one_process_noted_another_one_ends() {
        let (mut child, id) = sleeper();
        let noted = Tree::of(id).expect("a look").to_text();
        let mut told = Tree::from_text(&noted).expect("what was noted");
        // The test is its parent, and has to wait for it before it is gone.
        let waited = std::thread::spawn(move || child.wait());
        assert_eq!(told.end(SHORT), Ok(()));
        assert!(!waited.join().expect("a wait").expect("wait").success());
        assert!(Tree::from_text("[1]").is_err());

        // The same id at another start, such as after another boot, is of another program.
        let (mut other, id) = sleeper();
        let text = json!({ id.to_string(): "another boot" }).to_string();
        let mut told = Tree::from_text(&text).expect("what was noted");
        assert_eq!(told.end(SHORT), Ok(()));
        assert!(other.try_wait().expect("a look").is_none());
        other.kill().expect("kill");
        other.wait().expect("wait");
    }

    /// An agent can have Hopper end agents, itself among them.
    #[test]
    fn whoever_ends_a_program_that_it_runs_below_is_left_out() {
        let parent = libc::pid_t::try_from(std::os::unix::process::parent_id()).expect("an id");
        let noted = Tree::of(parent).expect("a look");
        assert!(noted.0.contains_key(&parent));
        assert!(!noted.0.contains_key(&own_id()));
        assert!(Tree::of(own_id()).expect("a look").0.is_empty());
    }

    #[test]
    fn a_line_says_who_started_a_program_and_when() {
        let of_7 = |born: &str| Program {
            parent: 7,
            born: born.to_owned(),
        };
        let then = "Mon Dec 28 02:22:01 2026";
        for (state, wanted) in [
            ("Ss", Some((42, of_7(then)))),
            ("  ", Some((42, of_7(then)))),
            ("Z ", None),
        ] {
            assert_eq!(
                of_ps(&format!("  42     7 {state}   {then}")),
                wanted,
                "{state}"
            );
        }
        assert_eq!(of_ps(""), None);
        let after = "7 42 42 0 -1 4194304 1 0 0 0 0 0 0 0 20 0 1 0 98765 1000 1";
        let stat = |state: &str| format!("42 (a) b) {state} {after}");
        assert_eq!(of_stat(&stat("S")), Some(of_7("98765")));
        assert_eq!(of_stat(&stat("Z")), None);
    }
}
