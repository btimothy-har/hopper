//! What a person's terminal is like once the program that kept their keys has ended, however it did.

#![allow(unsafe_code)]

use std::io::{BufRead, BufReader};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

fn terminal() -> (OwnedFd, OwnedFd) {
    let (mut ours, mut theirs) = (-1, -1);
    // SAFETY: both descriptors are live locals, the rest may be null, and nobody else owns what is opened.
    unsafe {
        let opened = libc::openpty(
            &raw mut ours,
            &raw mut theirs,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        assert_eq!(opened, 0, "{}", std::io::Error::last_os_error());
        (OwnedFd::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs))
    }
}

/// The flags for input, output, control and everything else.
fn mode(terminal: &OwnedFd) -> [libc::tcflag_t; 4] {
    // SAFETY: `mode` is a plain struct that tcgetattr fills before anything reads it, and the descriptor is open.
    let mode = unsafe {
        let mut mode = std::mem::zeroed::<libc::termios>();
        assert_eq!(libc::tcgetattr(terminal.as_raw_fd(), &raw mut mode), 0);
        mode
    };
    // macOS notes there by itself that it has to look at the input again.
    #[cfg(target_os = "macos")]
    let own = libc::PENDIN;
    #[cfg(not(target_os = "macos"))]
    let own = 0;
    [
        mode.c_iflag,
        mode.c_oflag,
        mode.c_cflag,
        mode.c_lflag & !own,
    ]
}

#[test]
fn the_terminal_has_its_own_mode_again_however_the_program_ends() {
    for how in ["return", "panic", "HUP", "INT", "QUIT", "TERM"] {
        let (_ours, theirs) = terminal();
        let before = mode(&theirs);
        let mut program = Command::new(env!("CARGO_BIN_EXE_hopper-keys"));
        // SAFETY: `signal` may be called between fork and exec, and touches no memory. A test may run with some
        // of these ignored, in the background of a shell or under nohup, and hands that on.
        unsafe {
            program.pre_exec(|| {
                for signal in [libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM] {
                    libc::signal(signal, libc::SIG_DFL);
                }
                Ok(())
            });
        }
        let mut program = program
            .arg(how)
            .stdin(theirs.try_clone().unwrap())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut said = String::new();
        let mut output = BufReader::new(program.stdout.take().unwrap());
        output.read_line(&mut said).unwrap();
        assert_eq!(said, "ready\n", "{how}");
        if !["return", "panic"].contains(&how) {
            let during = mode(&theirs);
            assert_ne!(during, before, "{how}: keys would not stay as pressed");
            let sent = Command::new("kill")
                .args([format!("-{how}"), program.id().to_string()])
                .status();
            assert!(sent.unwrap().success());
        }
        let ended = program.wait().unwrap();
        assert_eq!(ended.success(), how == "return", "{how}: {ended}");
        assert_eq!(mode(&theirs), before, "{how}");
    }
}
