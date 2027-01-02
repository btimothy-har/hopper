//! Runs the command that sends a text of the person's outbox.
//!
//! What it says of its end decides whether the text counts as sent, so this tells apart what [`super::CommandOutput`]
//! puts into one number: a command that ended with 124 by itself is not one that took too long.

use super::{KILL_GRACE, LAST_WORDS, Leash, STARTING, in_own_session, stop_group};
use crate::PrivateFolder;
use crate::below::{Patience, Tree};
use hopper_domain::outbox::{Outcome, Unsure};
use std::fs::File;
use std::io::{self, ErrorKind, PipeReader, Read};
use std::process::{Child, Command};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How long a command may take.
const LIMIT: Duration = Duration::from_secs(60);
/// How much of the end of what it prints is held, in bytes. The rules keep less of it.
const HELD: usize = 64 * 1024;
const LOOK_AGAIN: Duration = Duration::from_millis(10);

/// Runs `command` in a shell, once, and comes back when it is over and nothing of it runs any more.
///
/// It gets `input` on its standard input, `env` and no other variable, a new and empty folder, and no terminal. What it
/// left running is ended, in whatever process group of its session. Something that left the session and whose parent
/// has ended is not found. When this process ends, its group ends too.
pub fn send(command: &str, input: &str, env: &[(String, String)]) -> Outcome {
    send_within(command, input, env, (LIMIT, KILL_GRACE))
}

fn send_within(
    command: &str,
    input: &str,
    env: &[(String, String)],
    (limit, grace): (Duration, Duration),
) -> Outcome {
    let not_started = |why: String| Outcome::NotStarted { why };
    let (folder, input) = match PrivateFolder::new().and_then(|folder| Ok((folder, held(input)?))) {
        Ok(made) => made,
        Err(why) => return not_started(format!("its folder could not be made: {why}")),
    };
    // Unlike a git command, it must not outlive the server: nobody would know what came of it.
    let Some(leash) = Leash::new(grace) else {
        return not_started("no other program can be started now".into());
    };
    let mut cmd = Command::new("/bin/sh");
    cmd.args(["-c", command])
        .env_clear()
        .envs(env.iter().map(|(name, value)| (name, value)))
        .current_dir(folder.path())
        .stdin(input);
    in_own_session(&mut cmd);
    leash.hold(&mut cmd);
    let (mut child, printed) = match start(cmd) {
        Ok(started) => started,
        Err(why) => return not_started(format!("its shell could not be started: {why}")),
    };
    let printed = End::of(printed);
    let deadline = Instant::now() + limit;
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(LOOK_AGAIN),
            Ok(None) => break Err(Unsure::TookTooLong),
            Err(_) => break Err(Unsure::CutOff),
        }
    };
    end_all(&mut child, grace);
    let said = printed.so_far();
    match ended.map(|status| status.code()) {
        Ok(Some(code)) => Outcome::Ended { code, said },
        Ok(None) => Outcome::Lost {
            because: Unsure::CutOff,
            said,
        },
        Err(because) => Outcome::Lost { because, said },
    }
}

/// The text as a file to read from that has no name any more, so that it is nowhere once it was read.
fn held(text: &str) -> io::Result<File> {
    let folder = PrivateFolder::new()?;
    File::open(folder.write("text", text)?)
}

/// Its output and its errors come out of one pipe, in the order in which they were written.
fn start(mut cmd: Command) -> io::Result<(Child, PipeReader)> {
    // The pipe is made here too, or a program that starts meanwhile could hold it.
    let _turn = STARTING.take();
    let (printed, end) = io::pipe()?;
    cmd.stdout(end.try_clone()?).stderr(end);
    // This side's ends go with `cmd`.
    Ok((cmd.spawn()?, printed))
}

/// The first signal goes to the group as a whole, and what is in another group of the session is ended one by one.
fn end_all(leader: &mut Child, grace: Duration) {
    // Noted first: once a parent has ended, nothing leads to what it started in a session of its own.
    let noted = libc::pid_t::try_from(leader.id()).map(Tree::in_session);
    stop_group(leader, grace);
    if let Ok(Ok(mut left)) = noted {
        // What cannot be listed or ended changes nothing about what came of the command.
        let _ = left.end(Patience {
            by_itself: Duration::ZERO,
            asked: grace,
            killed: KILL_GRACE,
        });
    }
}

/// The end of what comes out of a pipe, read all the time so that whoever writes never waits.
struct End {
    held: Arc<Mutex<Vec<u8>>>,
    reader: JoinHandle<()>,
}

impl End {
    fn of(mut pipe: PipeReader) -> Self {
        let held = Arc::new(Mutex::new(Vec::new()));
        // Ends with the pipe, or with the next piece once nobody wants it.
        let wanted = Arc::downgrade(&held);
        let reader = thread::spawn(move || {
            let mut piece = [0; 8192];
            loop {
                let read = match pipe.read(&mut piece) {
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Ok(0) | Err(_) => return,
                    Ok(read) => read,
                };
                let Some(held) = wanted.upgrade() else {
                    return;
                };
                let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
                held.extend(&piece[..read]);
                if held.len() > 2 * HELD {
                    let over = held.len() - HELD;
                    held.drain(..over);
                }
            }
        });
        Self { held, reader }
    }

    /// Its writers have ended, so what is left is in the pipe. One that got away may hold it open.
    fn so_far(self) -> String {
        let until = Instant::now() + LAST_WORDS;
        while !self.reader.is_finished() && Instant::now() < until {
            thread::sleep(Duration::from_millis(1));
        }
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&held).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{CommandRunner, RunOptions, SystemRunner};
    use crate::test_folder::Folder;
    use std::fs;
    use std::path::Path;

    const GRACE: Duration = Duration::from_millis(300);
    /// Only ends a test that would hang.
    const LONG: Duration = Duration::from_secs(50);

    fn env() -> Vec<(String, String)> {
        vec![("PATH".to_owned(), "/usr/bin:/bin".to_owned())]
    }

    fn sent(command: &str, limit: Duration) -> Outcome {
        send_within(command, "the text", &env(), (limit, GRACE))
    }

    fn ended(code: i32, said: &str) -> Outcome {
        let said = said.to_owned();
        Outcome::Ended { code, said }
    }

    fn runs(pid: &str) -> bool {
        let options = RunOptions::default();
        let out = SystemRunner.run("ps", &["-o", "stat=", "-p", pid], options);
        let stat = out.stdout.trim();
        !stat.is_empty() && !stat.starts_with('Z')
    }

    /// The programs that wrote their ids into files of the folder with these names, and that still run.
    fn left(folder: &Path, names: &[&str]) -> Vec<String> {
        let pid = |name: &&str| fs::read_to_string(folder.join(name)).expect("its id");
        let pids: Vec<_> = names.iter().map(pid).collect();
        let left = pids.iter().map(|pid| pid.trim()).filter(|pid| runs(pid));
        // A failure leaves nothing behind either.
        left.map(|pid| {
            SystemRunner.run("kill", &["-9", pid], RunOptions::default());
            pid.to_owned()
        })
        .collect()
    }

    #[test]
    fn how_a_command_ends_is_what_came_of_it() {
        for (command, expected) in [
            (
                "echo one; echo two >&2; echo three",
                ended(0, "one\ntwo\nthree\n"),
            ),
            ("echo no answer; exit 75", ended(75, "no answer\n")),
            ("echo refused >&2; exit 1", ended(1, "refused\n")),
            // It says so itself, as `timeout` does for a program of its own.
            ("exit 124", ended(124, "")),
            (
                "echo begun; kill -KILL $$",
                Outcome::Lost {
                    because: Unsure::CutOff,
                    said: "begun\n".into(),
                },
            ),
        ] {
            assert_eq!(sent(command, LONG), expected, "{command}");
        }
    }

    #[test]
    fn a_program_that_is_not_there_is_named_in_what_was_printed() {
        let Outcome::Ended { code: 127, said } = sent("no-such-program-hopper", LONG) else {
            panic!("not the shell's own answer");
        };
        assert!(said.contains("no-such-program-hopper"), "{said}");
    }

    #[test]
    fn a_command_that_cannot_be_started_never_ran() {
        // No system takes a name like this.
        let env = [("A\0B".to_owned(), String::new())];
        let outcome = send_within("exit 0", "", &env, (LONG, GRACE));
        assert!(matches!(outcome, Outcome::NotStarted { .. }), "{outcome:?}");
    }

    #[test]
    fn a_command_that_hangs_is_ended_with_all_below_it() {
        let folder = Folder::new("sending-hangs");
        let at = folder.0.display();
        // One ignores the friendly signal, and one is in a session of its own.
        let command = format!(
            "echo begun\n\
             sh -c 'trap \"\" TERM; echo $$ > {at}/deaf; while :; do sleep 0.05; done' &\n\
             perl -MPOSIX -e 'POSIX::setsid(); open F, \">{at}/away\"; print F $$; close F; sleep 40' &\n\
             wait"
        );
        let outcome = sent(&command, Duration::from_secs(2));
        let because = Unsure::TookTooLong;
        let said = "begun\n".to_owned();
        assert_eq!(left(&folder.0, &["deaf", "away"]), Vec::<String>::new());
        assert_eq!(outcome, Outcome::Lost { because, said });
    }

    #[test]
    fn what_a_command_leaves_running_is_ended_and_holds_nothing_up() {
        let folder = Folder::new("sending-leaves");
        let at = folder.0.display();
        // The second one is in a process group of its own by the time the command ends.
        let command = format!(
            "sleep 40 & echo $! > {at}/same\n\
             perl -e 'setpgrp; open F, \">{at}/other\"; print F $$; close F; sleep 40' &\n\
             while [ ! -s {at}/other ]; do sleep 0.05; done\n\
             echo sent"
        );
        let begun = Instant::now();
        let outcome = sent(&command, LONG);
        let took = begun.elapsed();
        assert_eq!(left(&folder.0, &["same", "other"]), Vec::<String>::new());
        assert_eq!(outcome, ended(0, "sent\n"));
        assert!(took < Duration::from_secs(20), "{took:?}");
    }

    #[test]
    fn a_program_beside_it_lives_on_whatever_its_name() {
        // The same words as what the commands start, and the same parent as their shells.
        let mut beside = Command::new("sleep").arg("40").spawn().expect("start it");
        let left = sent("sleep 40 & echo sent", LONG);
        let hangs = sent("sleep 40", Duration::from_millis(300));
        let lives = beside.try_wait().expect("look").is_none();
        beside.kill().expect("end it");
        beside.wait().expect("wait");
        assert_eq!(left, ended(0, "sent\n"));
        assert!(matches!(hangs, Outcome::Lost { .. }), "{hangs:?}");
        assert!(lives, "it was ended too");
    }

    #[test]
    fn of_very_much_only_the_end_is_held() {
        let Outcome::Ended { code: 0, said } = sent("yes | head -c 20000000; echo last", LONG)
        else {
            panic!("it did not end well");
        };
        assert!(said.ends_with("y\nlast\n"));
        assert!(said.len() <= 2 * HELD, "{}", said.len());
    }
}
