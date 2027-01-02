//! A terminal for an engine to run in, without the program that holds terminals in the real thing.

use hopper_engine::Command;
use std::ffi::OsString;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

pub struct Terminal {
    child: Child,
    keys: File,
    output: Arc<Mutex<Vec<u8>>>,
}

#[allow(unsafe_code)]
fn open() -> (OwnedFd, OwnedFd) {
    // On macOS, openpty keeps the terminal's name in a place that all threads share.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut ours, mut theirs) = (-1, -1);
    let mut size = libc::winsize {
        ws_row: 40,
        ws_col: 120,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: every pointer is to a live local or null, which openpty allows. On success both descriptors are open and
    // belong to nobody else.
    unsafe {
        let opened = libc::openpty(
            &mut ours,
            &mut theirs,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            // Linux asks for less than macOS does, and this fits both.
            std::ptr::from_mut(&mut size),
        );
        assert_eq!(opened, 0, "openpty: {}", std::io::Error::last_os_error());
        // The child must not keep our side open, or it would never see the terminal close.
        libc::fcntl(ours, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(theirs, libc::F_SETFD, libc::FD_CLOEXEC);
        (OwnedFd::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs))
    }
}

/// Passes keys on one by one, as programs that draw their own screen ask for.
#[allow(unsafe_code)]
pub fn make_raw(terminal: &impl AsRawFd) {
    // SAFETY: `mode` is a plain struct that tcgetattr fills before anything reads it, and the descriptor is open.
    unsafe {
        let mut mode = std::mem::zeroed::<libc::termios>();
        if libc::tcgetattr(terminal.as_raw_fd(), &mut mode) == 0 {
            libc::cfmakeraw(&mut mode);
            libc::tcsetattr(terminal.as_raw_fd(), libc::TCSANOW, &mode);
        }
    }
}

impl Terminal {
    /// Runs a command with this environment and nothing else.
    #[allow(unsafe_code)]
    pub fn run(command: &Command, cwd: &Path, env: Vec<(OsString, OsString)>) -> Self {
        let (ours, theirs) = open();
        let side = || Stdio::from(theirs.try_clone().expect("a second handle"));
        let mut program = std::process::Command::new(&command.program);
        // SAFETY: `signal`, `setsid` and this `ioctl` may be called between fork and exec, and touch no memory. A shell has
        // what it runs in the background ignore an interrupt, tests too, and nobody's terminal starts like that.
        unsafe {
            program.pre_exec(|| {
                libc::signal(libc::SIGINT, libc::SIG_DFL);
                // A run under `nohup` hands this down as ignored.
                libc::signal(libc::SIGHUP, libc::SIG_DFL);
                // A session of its own with this as its terminal, as a person's has. What runs in it then hears when the
                // terminal closes, also when the test is killed, and does not go on to start what nobody would stop.
                if libc::setsid() == -1 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = program
            .args(&command.args)
            .current_dir(cwd)
            .env_clear()
            .envs(env)
            .envs(command.env.iter().map(|(name, value)| (name, value)))
            .env("TERM", "xterm-256color")
            .stdin(side())
            .stdout(side())
            .stderr(side())
            .spawn()
            .unwrap_or_else(|error| panic!("{}: {error}", command.program));
        let keys = File::from(ours);
        let mut screen = keys.try_clone().expect("a second handle");
        let output = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&output);
        thread::spawn(move || {
            let mut buffer = [0; 4096];
            // Linux answers with an error once the other side is closed, macOS with nothing.
            while let Ok(read @ 1..) = screen.read(&mut buffer) {
                let mut seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
                seen.extend_from_slice(&buffer[..read]);
            }
        });
        Self {
            child,
            keys,
            output,
        }
    }

    pub fn press(&mut self, keys: &str) {
        self.keys
            .write_all(keys.as_bytes())
            .expect("the terminal is open");
    }

    pub fn output(&self) -> String {
        let output = self.output.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&output).into_owned()
    }

    /// Whether it hands on every key as it was pressed. In its usual mode it turns Enter into a line feed.
    #[allow(unsafe_code)]
    pub fn is_raw(&self) -> bool {
        // SAFETY: `mode` is a plain struct that tcgetattr fills before anything reads it, and the descriptor is open.
        unsafe {
            let mut mode = std::mem::zeroed::<libc::termios>();
            libc::tcgetattr(self.keys.as_raw_fd(), &mut mode) == 0
                && mode.c_iflag & libc::ICRNL == 0
                && mode.c_lflag & libc::ICANON == 0
        }
    }

    /// What Ctrl+C does in a person's terminal, also while that hands on keys as they are pressed.
    #[allow(unsafe_code)]
    pub fn interrupt(&mut self) {
        let group = libc::pid_t::try_from(self.child.id()).expect("a process id");
        assert!(self.is_running(), "nothing to interrupt");
        // SAFETY: kill touches no memory. The child leads this group and has not been waited for.
        unsafe { libc::kill(-group, libc::SIGINT) };
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// How the engine ended, if it does within this time.
    pub fn end_within(&mut self, limit: Duration) -> Option<ExitStatus> {
        let begun = Instant::now();
        loop {
            let ended = self.child.try_wait().expect("look");
            if ended.is_some() || begun.elapsed() >= limit {
                return ended;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// Ends the engine and all it started, at once.
    #[allow(unsafe_code)]
    pub fn kill(&mut self) {
        let group = libc::pid_t::try_from(self.child.id()).expect("a process id");
        // SAFETY: kill touches no memory. The child leads this group and has not been waited for, or its group is gone
        // and the call fails.
        if self.is_running() {
            unsafe { libc::kill(-group, libc::SIGKILL) };
        }
        let _ = self.child.wait();
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        self.kill();
    }
}
