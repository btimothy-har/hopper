//! The small process between a terminal and an engine.
//!
//! It starts the engine in a session of its own, so that the engine and everything it starts have no controlling
//! terminal. Nothing below it can then ask a person for a password or a yes: opening `/dev/tty` fails at once. Without
//! this, `ssh` or `sudo` waits at a terminal nobody looks at while the engine reports that it is working.
//!
//! It also fetches the environment that Hopper has for the engine, which gets no other, and passes signals and the exit
//! code on. Without that environment it starts no engine.

use crate::handover::{self, FROM};
use std::ffi::{OsStr, OsString};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicI32, Ordering};

/// How 0.1.0 names the variables that it set, separated by commas: it gives them to the core. Such a server may still run
/// when the program it calls is a newer one already. This can go once nobody upgrades from 0.1.0 any more.
const KEEP: &str = "HOPPER_ENV";

/// Starts the argument before the program that says what the session was started with. Only its readers care.
pub(crate) const MARK: &str = "--carries=";

const SIGNALS: [libc::c_int; 5] = [
    libc::SIGHUP,
    libc::SIGINT,
    libc::SIGQUIT,
    libc::SIGTERM,
    libc::SIGWINCH,
];

static ENGINE: AtomicI32 = AtomicI32::new(0);
/// The last signal that wanted the engine to end before it had started.
static EARLY: AtomicI32 = AtomicI32::new(0);

#[allow(unsafe_code)]
extern "C" fn pass_on(signal: libc::c_int) {
    let engine = ENGINE.load(Ordering::SeqCst);
    if engine > 0 {
        // SAFETY: `kill` may be called from a signal handler, takes two integers and touches no memory. The engine is
        // our child, and `hold` clears `ENGINE` as soon as it has been waited for.
        unsafe { libc::kill(engine, signal) };
    } else if signal != libc::SIGWINCH {
        EARLY.store(signal, Ordering::SeqCst);
    }
}

/// Whether the terminal itself set this variable, for the program that runs in it.
fn from_the_terminal(name: &str) -> bool {
    name.starts_with("HC_")
        || matches!(
            name,
            "TERM" | "COLORTERM" | "TERM_PROGRAM" | "TERM_PROGRAM_VERSION"
        )
}

fn kept(name: &OsStr, keep: &str) -> bool {
    name.to_str()
        .is_some_and(|name| from_the_terminal(name) || keep.split(',').any(|k| k == name))
}

/// Gives the engine its own environment, and takes away what came from whatever started the core.
fn dress(command: &mut Command) -> std::io::Result<()> {
    let (given, keep) = match std::env::var_os(FROM) {
        Some(socket) => (handover::fetch(&socket)?, Some(String::new())),
        None => (Default::default(), std::env::var(KEEP).ok()),
    };
    if let Some(keep) = keep {
        for (name, _) in std::env::vars_os() {
            if !kept(&name, &keep) {
                command.env_remove(name);
            }
        }
    }
    command.envs(given);
    Ok(())
}

/// Runs `args` as described above and answers with its exit code, or 128 and the signal that ended it.
#[allow(unsafe_code)]
pub fn hold(args: &[OsString]) -> ExitCode {
    let marked = |first: &OsString| first.to_str().is_some_and(|arg| arg.starts_with(MARK));
    let args = &args[usize::from(args.first().is_some_and(marked))..];
    let Some((program, rest)) = args.split_first() else {
        eprintln!("hopper: name the program to run");
        return ExitCode::from(2);
    };
    let mut command = Command::new(program);
    command.args(rest);
    if let Err(why) = dress(&mut command) {
        eprintln!(
            "hopper: the engine was not started, because its environment could not be fetched: {why}\n\
             Hopper hands it over once, when it starts an agent. Restart this agent in the web app."
        );
        return ExitCode::from(1);
    }
    // SAFETY: `setsid` may be called between fork and exec, and touches no memory.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    for signal in SIGNALS {
        // SAFETY: `pass_on` has the type a handler needs and only makes calls that a handler may make. A handler, as
        // against `SIG_IGN`, goes back to the default when the engine is started.
        unsafe { libc::signal(signal, pass_on as *const () as libc::sighandler_t) };
    }
    let mut engine = match command.spawn() {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("hopper: cannot start {}: {error}", program.display());
            return ExitCode::from(127);
        }
    };
    let pid = libc::pid_t::try_from(engine.id()).unwrap_or(0);
    ENGINE.store(pid, Ordering::SeqCst);
    let early = EARLY.swap(0, Ordering::SeqCst);
    if early != 0 {
        pass_on(early);
    }
    let status = engine.wait();
    ENGINE.store(0, Ordering::SeqCst);
    // SAFETY: takes two integers. What the engine left in its own group would go on writing in the working copy.
    if pid > 0 {
        unsafe { libc::kill(-pid, libc::SIGTERM) };
    }
    match status {
        Ok(status) => {
            let code = status
                .code()
                .unwrap_or_else(|| 128 + status.signal().unwrap_or(1));
            ExitCode::from(u8::try_from(code).unwrap_or(1))
        }
        Err(error) => {
            eprintln!("hopper: lost sight of the engine: {error}");
            ExitCode::from(1)
        }
    }
}
