use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

mod sending;

pub use sending::send;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);
/// The code of a program that overran its time.
pub const TIMED_OUT: i32 = 124;
pub const KILL_GRACE: Duration = Duration::from_secs(2);
/// How long to read what a stopped program printed. Something that left its group may hold the output open.
const LAST_WORDS: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Default)]
pub struct RunOptions<'a> {
    pub cwd: Option<&'a Path>,
    pub env: &'a [(&'a str, String)],
    pub env_remove: &'a [&'a str],
    pub timeout: Option<Duration>,
    pub stdin_file: Option<&'a Path>,
    /// End the program when this process ends, even by a crash, and what it started when it fails.
    /// For what takes minutes or costs money.
    pub ends_with_us: bool,
}

/// Runs programs. Tests put their own in place of [`SystemRunner`].
pub trait CommandRunner: Send + Sync {
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput;
}

/// Programs start one at a time, and what a program could inherit is made while none starts.
///
/// macOS opens a pipe and then marks it as not to be inherited. A program that another thread starts in between keeps it
/// open for as long as it runs. Whoever reads from that pipe waits for a program it knows nothing of, and a leash does not
/// notice that its server is gone.
static STARTING: Turns = Turns::of(Duration::from_secs(2));

/// One at a time, but nobody waits for ever: whoever has had its turn for longer than the limit loses it to the next one.
///
/// A start takes milliseconds. One that hangs does so in the new program, on its way into a folder or while it is loaded.
/// Its pipes are marked by then, so the others can go on.
struct Turns {
    now: Mutex<Now>,
    is_over: Condvar,
    limit: Duration,
}

struct Now {
    /// The number of the last turn that began.
    turn: u64,
    /// When it began. `None` when it is over.
    since: Option<Instant>,
}

/// Lasts until it is dropped.
struct Turn<'a>(&'a Turns, u64);

impl Turns {
    const fn of(limit: Duration) -> Self {
        let now = Now {
            turn: 0,
            since: None,
        };
        Self {
            now: Mutex::new(now),
            is_over: Condvar::new(),
            limit,
        }
    }

    fn take(&self) -> Turn<'_> {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        while let Some(since) = now.since {
            let left = self.limit.saturating_sub(since.elapsed());
            if left.is_zero() {
                break;
            }
            let woken = self.is_over.wait_timeout(now, left);
            now = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
        now.turn += 1;
        now.since = Some(Instant::now());
        Turn(self, now.turn)
    }

    /// Starts a program, its pipes included.
    fn start(&self, cmd: &mut Command) -> std::io::Result<Child> {
        let _turn = self.take();
        cmd.spawn()
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let Self(turns, mine) = self;
        let mut now = turns.now.lock().unwrap_or_else(PoisonError::into_inner);
        // Somebody else may have it by now.
        if now.turn == *mine {
            now.since = None;
            turns.is_over.notify_one();
        }
    }
}

/// All that this process starts beside its other threads has to start here.
fn start(cmd: &mut Command) -> std::io::Result<Child> {
    STARTING.start(cmd)
}

/// Runs a real program in a session of its own and captures what it prints. A new session has no controlling terminal, so
/// nothing in it can ask a person for a password, and it is one process group.
///
/// It gets no input unless `options.stdin_file` is given, and git may never prompt. A program that cannot start gives
/// 127. One that overruns its time gives 124, after its whole group was sent `SIGTERM` and then, `KILL_GRACE` later,
/// `SIGKILL`, and still with what it printed. If only the program itself were stopped, what it had started could go on writing into a folder that is
/// being removed.
pub struct SystemRunner;

/// What comes out of a pipe, in pieces. The other end hangs up when the pipe ends.
fn read_pipe<R: Read + Send + 'static>(mut pipe: R) -> Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut piece = [0; 8192];
        loop {
            match pipe.read(&mut piece) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Ok(0) | Err(_) => return,
                Ok(n) if tx.send(piece[..n].to_vec()).is_err() => return,
                Ok(_) => {}
            }
        }
    });
    rx
}

/// Adds what comes until the pipe ends, and says whether it did before `deadline`.
fn collect(pipe: &Receiver<Vec<u8>>, into: &mut Vec<u8>, deadline: Instant) -> bool {
    loop {
        match pipe.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(piece) => into.extend(piece),
            Err(RecvTimeoutError::Disconnected) => return true,
            Err(RecvTimeoutError::Timeout) => return false,
        }
    }
}

pub fn exit_code(status: ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    status.signal().map_or(1, |signal| 128 + signal)
}

/// `printed` is what is known of the output already. Its group is gone, so what else there is waits in the pipe.
fn timed_out(limit: Duration, mut printed: Vec<u8>, pipe: &Receiver<Vec<u8>>) -> CommandOutput {
    collect(pipe, &mut printed, Instant::now() + LAST_WORDS);
    CommandOutput {
        code: TIMED_OUT,
        stdout: String::from_utf8_lossy(&printed).into(),
        stderr: format!("timed out after {} ms", limit.as_millis()),
    }
}

/// Sends a signal to every process in the group that `leader` started, and says whether any was there.
#[allow(unsafe_code)]
fn signal_group(leader: &Child, signal: libc::c_int) -> bool {
    let Ok(group) = libc::pid_t::try_from(leader.id()) else {
        return false;
    };
    // SAFETY: `kill` takes two integers and touches no memory. The system keeps a group's number from being used again
    // while the group has a member, and an empty group gives an error.
    unsafe { libc::kill(-group, signal) == 0 }
}

/// Ends the whole group: `SIGTERM` first, so that git can remove its lock files, and `SIGKILL` for what is left.
fn stop_group(leader: &mut Child, grace: Duration) {
    signal_group(leader, libc::SIGTERM);
    let kill_at = Instant::now() + grace;
    while Instant::now() < kill_at {
        let _ = leader.try_wait();
        if !signal_group(leader, 0) {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    signal_group(leader, libc::SIGKILL);
    let _ = leader.wait();
}

/// Ends a program's whole group once this process is gone.
///
/// A shell waits on a pipe that only this process holds. A line in it means that the program is
/// done. When this process ends, for whatever reason, the pipe closes without one. macOS has
/// nothing of its own for this.
///
/// It is there before the program, which says itself which group to end, before its first instruction.
/// So there is no moment at which the program runs and this process could end unnoticed.
struct Leash(Child);

impl Leash {
    /// Without a shell the program runs all the same.
    fn new(grace: Duration) -> Option<Self> {
        let script = "group=; while read -r line; do [ \"$line\" = done ] && exit; group=$line; done; \
                      [ \"$group\" ] || exit; \
                      kill -s TERM -- \"-$group\"; sleep \"$1\"; kill -s KILL -- \"-$group\"";
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", script, "sh", &grace.as_secs_f32().to_string()])
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // What ends this process's group must not end the shell first.
            .process_group(0);
        start(&mut cmd).ok().map(Self)
    }

    /// Has the program tell its group, which it leads by then. Until it is itself it holds the pipe open too, so the
    /// shell hears of the group before it hears that this process is gone.
    #[allow(unsafe_code)]
    fn hold(&self, cmd: &mut Command) {
        let Some(pipe) = self.0.stdin.as_ref().map(AsRawFd::as_raw_fd) else {
            return;
        };
        // SAFETY: between fork and exec it only asks for its id and writes from its own stack.
        unsafe {
            cmd.pre_exec(move || {
                let mut line = [b'\n'; 11];
                let mut from = line.len() - 1;
                let mut id = libc::getpid().unsigned_abs();
                while id > 0 {
                    from -= 1;
                    line[from] = b"0123456789"[(id % 10) as usize];
                    id /= 10;
                }
                let line = &line[from..];
                libc::write(pipe, line.as_ptr().cast(), line.len());
                Ok(())
            });
        }
    }
}

impl Drop for Leash {
    fn drop(&mut self) {
        if let Some(mut pipe) = self.0.stdin.take() {
            let _ = pipe.write_all(b"done\n");
        }
        let _ = self.0.wait();
    }
}

/// Without a controlling terminal, and as one process group.
#[allow(unsafe_code)]
fn in_own_session(cmd: &mut Command) {
    // SAFETY: `setsid` may be called between fork and exec, and touches no memory.
    unsafe {
        cmd.pre_exec(|| match libc::setsid() {
            -1 => Err(std::io::Error::last_os_error()),
            _ => Ok(()),
        });
    }
}

fn run_with_grace(
    program: &str,
    args: &[&str],
    options: RunOptions<'_>,
    grace: Duration,
) -> CommandOutput {
    let stdin = match options.stdin_file {
        Some(path) => match File::open(path) {
            Ok(file) => Stdio::from(file),
            Err(err) => {
                return CommandOutput {
                    code: 1,
                    stdout: String::new(),
                    stderr: err.to_string(),
                };
            }
        },
        None => Stdio::null(),
    };
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = options.cwd {
        cmd.current_dir(dir);
    }
    for k in options.env_remove {
        cmd.env_remove(k);
    }
    for (k, v) in options.env {
        cmd.env(k, v);
    }
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    in_own_session(&mut cmd);
    let leash = options.ends_with_us.then(|| Leash::new(grace)).flatten();
    if let Some(leash) = &leash {
        leash.hold(&mut cmd);
    }
    let mut child = match start(&mut cmd) {
        Ok(c) => c,
        Err(err) => {
            return CommandOutput {
                code: 127,
                stdout: String::new(),
                stderr: err.to_string(),
            };
        }
    };
    let out_rx = read_pipe(child.stdout.take().expect("piped stdout"));
    let err_rx = read_pipe(child.stderr.take().expect("piped stderr"));
    let limit = options.timeout.unwrap_or(DEFAULT_TIMEOUT);
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                // Before the reads, which would otherwise wait for what holds the output open.
                if options.ends_with_us && !st.success() {
                    stop_group(&mut child, grace);
                }
                // The same deadline bounds the reads: something the program left behind may still hold its output open.
                let (mut out, mut err) = (Vec::new(), Vec::new());
                if !collect(&out_rx, &mut out, deadline) || !collect(&err_rx, &mut err, deadline) {
                    stop_group(&mut child, grace);
                    return timed_out(limit, out, &out_rx);
                }
                return CommandOutput {
                    code: exit_code(st),
                    stdout: String::from_utf8_lossy(&out).into(),
                    stderr: String::from_utf8_lossy(&err).into(),
                };
            }
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(10).min(deadline - Instant::now()));
            }
            Ok(None) => {
                stop_group(&mut child, grace);
                return timed_out(limit, Vec::new(), &out_rx);
            }
            Err(err) => {
                return CommandOutput {
                    code: 1,
                    stdout: String::new(),
                    stderr: err.to_string(),
                };
            }
        }
    }
}

impl CommandRunner for SystemRunner {
    fn run(&self, program: &str, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        run_with_grace(program, args, options, KILL_GRACE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::Folder;
    use std::fs;

    #[test]
    fn sets_null_stdin_overrides_git_prompt_and_reports_signal_exit() {
        let env = [("GIT_TERMINAL_PROMPT", "1".into())];
        let out = SystemRunner.run(
            "/bin/sh",
            &[
                "-c",
                "stdin_ok=no; [ /dev/fd/0 -ef /dev/null ] && stdin_ok=null; printf '%s|%s' \"$GIT_TERMINAL_PROMPT\" \"$stdin_ok\"",
            ],
            RunOptions {
                env: &env,
                ..Default::default()
            },
        );
        assert_eq!(out.code, 0);
        assert_eq!(out.stdout, "0|null");
        let killed = SystemRunner.run("/bin/sh", &["-c", "kill -KILL $$"], RunOptions::default());
        assert_eq!(killed.code, 137);
    }

    #[test]
    fn timeout_sends_sigterm_before_sigkill_and_does_not_hang_on_grandchild_pipes() {
        let folder = Folder::new("run-term");
        let dir = &folder.0;
        let marker = dir.join("saw-term");
        let script = format!(
            "trap 'echo term > \"{}\"; exit 0' TERM; sleep 5 & wait $!",
            marker.display()
        );
        let start = Instant::now();
        let out = run_with_grace(
            "/bin/sh",
            &["-c", &script],
            RunOptions {
                timeout: Some(Duration::from_millis(300)),
                ..Default::default()
            },
            Duration::from_millis(500),
        );
        assert_eq!(out.code, 124);
        assert_eq!(out.stderr, "timed out after 300 ms");
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(fs::read_to_string(&marker).unwrap().trim(), "term");

        // Direct child exits immediately while a grandchild keeps stdout/stderr open.
        let start2 = Instant::now();
        let hung = run_with_grace(
            "/bin/sh",
            &["-c", "sleep 30 & exit 0"],
            RunOptions {
                timeout: Some(Duration::from_millis(150)),
                ..Default::default()
            },
            Duration::from_millis(300),
        );
        assert_eq!(hung.code, 124);
        assert_eq!(hung.stderr, "timed out after 150 ms");
        assert!(start2.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn what_was_printed_before_the_limit_is_kept() {
        let out = run_with_grace(
            "/bin/sh",
            &[
                "-c",
                "trap 'echo last; exit' TERM; echo first; while :; do sleep 0.05; done",
            ],
            RunOptions {
                timeout: Some(Duration::from_millis(300)),
                ..Default::default()
            },
            Duration::from_secs(1),
        );
        assert_eq!((out.code, out.stdout.as_str()), (124, "first\nlast\n"));
    }

    #[test]
    fn timeout_escalates_to_sigkill_and_terminates_process_ignoring_sigterm() {
        let folder = Folder::new("run-kill");
        let dir = &folder.0;
        let pid_file = dir.join("pid");
        let script = format!(
            "trap '' TERM; echo $$ > \"{}\"; while :; do sleep 0.05; done",
            pid_file.display()
        );
        let start = Instant::now();
        let out = run_with_grace(
            "/bin/sh",
            &["-c", &script],
            RunOptions {
                timeout: Some(Duration::from_millis(300)),
                ..Default::default()
            },
            Duration::from_millis(80),
        );
        assert_eq!(out.code, 124);
        assert_eq!(out.stderr, "timed out after 300 ms");
        assert!(start.elapsed() < Duration::from_secs(2));
        let pid: i32 = fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!(!is_alive(pid), "process {pid} should be dead after SIGKILL");
    }

    /// Whether the process still runs. One that ended and waits to be collected does not.
    fn is_alive(pid: i32) -> bool {
        let out = SystemRunner.run(
            "ps",
            &["-o", "stat=", "-p", &pid.to_string()],
            RunOptions::default(),
        );
        let stat = out.stdout.trim();
        !stat.is_empty() && !stat.starts_with('Z')
    }

    #[test]
    fn a_timeout_stops_what_the_program_started() {
        // The shell ends at SIGTERM. Its child ignores SIGTERM and would go on writing.
        let folder = Folder::new("run-group");
        let dir = &folder.0;
        let pid_file = dir.join("pid");
        let script = format!(
            "sh -c 'trap \"\" TERM; echo $$ > {}; while :; do sleep 0.05; done' & wait",
            pid_file.display()
        );
        let out = run_with_grace(
            "/bin/sh",
            &["-c", &script],
            RunOptions {
                timeout: Some(Duration::from_millis(300)),
                ..Default::default()
            },
            Duration::from_millis(80),
        );
        assert_eq!(out.code, 124);
        let pid: i32 = fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        // SIGKILL is sent before the run returns, and the system may take a moment to end the process.
        let deadline = Instant::now() + Duration::from_secs(2);
        while is_alive(pid) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(!is_alive(pid), "the child outlived the timeout");
    }

    #[test]
    fn a_failure_stops_what_the_program_started() {
        // One child holds the output open, which must not hold up the answer. The other has let go of it.
        for output in ["", ">/dev/null 2>&1"] {
            let folder = Folder::new("run-failure");
            let dir = &folder.0;
            let pid_file = dir.join("pid");
            let script = format!(
                "sleep 30 {output} & echo $! > {}; echo no such package >&2; exit 3",
                pid_file.display()
            );
            let start = Instant::now();
            let out = run_with_grace(
                "/bin/sh",
                &["-c", &script],
                RunOptions {
                    timeout: Some(Duration::from_secs(10)),
                    ends_with_us: true,
                    ..Default::default()
                },
                Duration::from_millis(500),
            );
            let pid: i32 = fs::read_to_string(&pid_file)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            let outlived = is_alive(pid);
            let _ = SystemRunner.run("kill", &[&pid.to_string()], RunOptions::default());
            assert_eq!((out.code, out.stderr.as_str()), (3, "no such package\n"));
            assert!(!outlived, "the child outlived the failure");
            assert!(start.elapsed() < Duration::from_secs(5));
        }
    }

    #[allow(unsafe_code)]
    fn set(descriptor: &impl AsRawFd, what: libc::c_int, flag: libc::c_int) {
        // SAFETY: this sets a flag of a descriptor that is open, and touches no memory.
        assert_eq!(
            unsafe { libc::fcntl(descriptor.as_raw_fd(), what, flag) },
            0
        );
    }

    /// Whether what `starts` leaves running holds a pipe that was made at that moment. Every new pipe on macOS can be
    /// inherited for an instant. This one can be for longer, so that a start that does not wait surely falls into it.
    fn holds_a_pipe<T>(starts: impl FnOnce() -> T) -> (bool, T) {
        let (is_open, opened) = mpsc::channel();
        thread::scope(|scope| {
            let maker = scope.spawn(move || {
                let _turn = STARTING.take();
                let (pipe, end) = std::io::pipe().unwrap();
                set(&end, libc::F_SETFD, 0);
                is_open.send(()).unwrap();
                thread::sleep(Duration::from_millis(300));
                set(&end, libc::F_SETFD, libc::FD_CLOEXEC);
                pipe
            });
            opened.recv().unwrap();
            let started = starts();
            let mut pipe = maker.join().unwrap();
            set(&pipe, libc::F_SETFL, libc::O_NONBLOCK);
            // Another test's program has a copy of everything for the moment before it is itself.
            let begun = Instant::now();
            loop {
                let is_let_go = matches!(pipe.read(&mut [0]), Ok(0));
                if is_let_go || begun.elapsed() > Duration::from_secs(5) {
                    return (!is_let_go, started);
                }
                thread::sleep(Duration::from_millis(10));
            }
        })
    }

    #[test]
    fn a_program_holds_nothing_that_was_made_while_it_started() {
        let folder = Folder::new("run-pipes");
        let dir = &folder.0;
        thread::scope(|scope| {
            // It goes on until the file is there, and for a minute at most.
            let script = "echo > runs; i=0; while [ ! -e done ] && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done";
            let (holds, ()) = holds_a_pipe(|| {
                let options = RunOptions {
                    cwd: Some(dir),
                    timeout: Some(Duration::from_secs(90)),
                    ..Default::default()
                };
                scope.spawn(|| SystemRunner.run("/bin/sh", &["-c", script], options));
                let begun = Instant::now();
                while !dir.join("runs").exists() && begun.elapsed() < Duration::from_secs(30) {
                    thread::sleep(Duration::from_millis(10));
                }
            });
            fs::write(dir.join("done"), "").unwrap();
            assert!(!holds, "the program holds the pipe");
        });
    }

    #[test]
    fn a_leash_holds_nothing_that_was_made_while_it_started() {
        let (holds, leash) = holds_a_pipe(|| Leash::new(Duration::from_millis(100)));
        let was_there = leash.is_some();
        drop(leash);
        assert!(was_there && !holds, "the leash holds the pipe");
    }

    #[test]
    #[allow(unsafe_code)]
    fn a_start_that_hangs_does_not_keep_others_from_starting() {
        let turns = Turns::of(Duration::from_millis(100));
        let exits = |code: i32| {
            let mut cmd = Command::new("/bin/sh");
            cmd.args(["-c", &format!("exit {code}")]);
            cmd
        };
        let code = |mut cmd| turns.start(&mut cmd).unwrap().wait().unwrap().code();
        let (mut hangs, says_so) = std::io::pipe().unwrap();
        let (goes_on, mut let_go) = std::io::pipe().unwrap();
        let mut held = exits(1);
        // SAFETY: between fork and exec it only writes from and reads into its own memory, by two pipes that are open.
        unsafe {
            held.pre_exec(move || {
                let mut byte = 0_u8;
                let at = (&raw mut byte).cast();
                libc::write(says_so.as_raw_fd(), at, 1);
                libc::read(goes_on.as_raw_fd(), at, 1);
                Ok(())
            });
        }
        thread::scope(|scope| {
            let held = scope.spawn(|| code(held));
            hangs.read_exact(&mut [0]).unwrap();
            let (tell, others) = mpsc::channel();
            scope.spawn(|| {
                let tell = tell;
                for n in [2, 3] {
                    tell.send(code(exits(n))).unwrap();
                }
            });
            let limit = Duration::from_secs(20);
            let came = [others.recv_timeout(limit), others.recv_timeout(limit)];
            let still_hangs = !held.is_finished();
            let_go.write_all(&[0]).unwrap();
            assert_eq!(came, [Ok(Some(2)), Ok(Some(3))]);
            assert!(still_hangs);
            assert_eq!(held.join().unwrap(), Some(1));
        });
    }

    #[test]
    fn whoever_lost_its_turn_does_not_end_the_next_ones() {
        let turns = Turns::of(Duration::from_millis(20));
        let is_free = || turns.now.lock().unwrap().since.is_none();
        let slow = turns.take();
        let next = turns.take();
        drop(slow);
        assert!(!is_free());
        drop(next);
        assert!(is_free());
    }

    #[test]
    fn many_programs_that_start_at_once_each_give_their_own_answer() {
        thread::scope(|scope| {
            for n in 0..64 {
                scope.spawn(move || {
                    let script = format!("echo {n}; echo e{n} >&2; exit {n}");
                    let options = RunOptions {
                        ends_with_us: n % 2 == 0,
                        ..Default::default()
                    };
                    let out = SystemRunner.run("/bin/sh", &["-c", &script], options);
                    let expected = CommandOutput {
                        code: n,
                        stdout: format!("{n}\n"),
                        stderr: format!("e{n}\n"),
                    };
                    assert_eq!(out, expected);
                });
            }
        });
    }

    #[test]
    #[allow(unsafe_code)]
    fn a_program_leads_a_session_without_a_terminal() {
        let folder = Folder::new("run-session");
        let dir = &folder.0;
        let pid_file = dir.join("pid");
        let script = format!(
            "echo $$ > {0}.new; mv {0}.new {0}; sleep 1",
            pid_file.display()
        );
        let run = thread::spawn(move || {
            SystemRunner.run("/bin/sh", &["-c", &script], RunOptions::default())
        });
        while !pid_file.exists() {
            thread::sleep(Duration::from_millis(5));
        }
        let pid: i32 = fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        // SAFETY: `getsid` takes an integer and touches no memory.
        assert_eq!(unsafe { libc::getsid(pid) }, pid);
        assert_eq!(run.join().unwrap().code, 0);
        let out = SystemRunner.run("/bin/sh", &["-c", ": </dev/tty"], RunOptions::default());
        assert_ne!(out.code, 0);
    }

    #[test]
    fn missing_executable_returns_127() {
        let out = SystemRunner.run("no-such-program-hopper", &[], RunOptions::default());
        assert_eq!(out.code, 127);
        assert!(!out.stderr.is_empty());
    }

    #[test]
    fn stdin_file_feeds_child_process() {
        let folder = Folder::new("run-stdin");
        let dir = &folder.0;
        let file = dir.join("in.txt");
        fs::write(&file, "from-file\n").unwrap();
        let out = SystemRunner.run(
            "cat",
            &[],
            RunOptions {
                stdin_file: Some(&file),
                ..Default::default()
            },
        );
        assert_eq!(out.code, 0);
        assert_eq!(out.stdout, "from-file\n");
    }
}
