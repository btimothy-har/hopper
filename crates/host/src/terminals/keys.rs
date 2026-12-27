//! Keeps a person's keys as they were pressed while their terminal waits for a session's.
//!
//! A terminal in its usual mode turns Enter into a line feed, and engines take that for a new line in what is being
//! typed. `herdr-core attach` leaves the terminal in the mode it found, so what is typed between two of them would lose its
//! Enter.

use std::mem::MaybeUninit;
use std::sync::OnceLock;

/// What would end this process with the terminal in the mode of [`KeysAsPressed`].
const SIGNALS: [libc::c_int; 4] = [libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM];

/// The mode that this process found. A signal handler can read it, as it takes no lock once it is set.
static FOUND: OnceLock<libc::termios> = OnceLock::new();

/// The terminal of this process hands every key on as it was pressed, apart from those that send a signal, such as Ctrl+C.
/// Dropping it, or a signal that ends the process, brings back the mode that was there.
#[derive(Debug)]
pub struct KeysAsPressed {
    /// How each signal was handled before.
    handlers: [libc::sighandler_t; SIGNALS.len()],
}

#[allow(unsafe_code)]
fn set(mode: &libc::termios) {
    // SAFETY: the mode is a live one, and a handler may call tcsetattr.
    unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, mode) };
}

#[allow(unsafe_code)]
extern "C" fn put_back_and_end(signal: libc::c_int) {
    if let Some(found) = FOUND.get() {
        set(found);
    }
    // SAFETY: a handler may make both calls, and they touch no memory. The signal comes again once this returns.
    unsafe {
        libc::signal(signal, libc::SIG_DFL);
        libc::raise(signal);
    }
}

impl KeysAsPressed {
    /// `None` when the input is no terminal.
    #[allow(unsafe_code)]
    pub fn here() -> Option<Self> {
        let mut mode = MaybeUninit::uninit();
        // SAFETY: tcgetattr fills the mode when it answers with 0, and only then is it read.
        let mut mode = unsafe {
            if libc::tcgetattr(libc::STDIN_FILENO, mode.as_mut_ptr()) != 0 {
                return None;
            }
            mode.assume_init()
        };
        let found = *FOUND.get_or_init(|| mode);
        let handlers = SIGNALS.map(|signal| {
            // SAFETY: the handler has the type that it needs and only makes calls that one may make.
            unsafe {
                let before =
                    libc::signal(signal, put_back_and_end as *const () as libc::sighandler_t);
                // Whoever started this wants it to outlive the signal.
                if before == libc::SIG_IGN {
                    libc::signal(signal, libc::SIG_IGN);
                }
                before
            }
        });
        // SAFETY: the mode is a live one.
        unsafe { libc::cfmakeraw(&raw mut mode) };
        mode.c_oflag = found.c_oflag;
        mode.c_lflag |= found.c_lflag & libc::ISIG;
        set(&mode);
        Some(Self { handlers })
    }

    /// Drops what was typed and that no session has read. It was meant for an agent, and a shell would run it.
    #[allow(unsafe_code)]
    pub fn forget(&self) {
        // SAFETY: takes two integers.
        unsafe { libc::tcflush(libc::STDIN_FILENO, libc::TCIFLUSH) };
    }
}

impl Drop for KeysAsPressed {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        if let Some(found) = FOUND.get() {
            set(found);
        }
        for (signal, before) in SIGNALS.into_iter().zip(self.handlers) {
            // SAFETY: `before` is what the same call answered with.
            unsafe { libc::signal(signal, before) };
        }
    }
}
