//! Hands an agent's environment from the server to the process that holds its engine.
//!
//! Herdr's core writes what a terminal was started with to disk, and keeps it there for as long as the terminal lives. So
//! the core only gets the path of a socket. The environment, with every key the person's shell exports, goes over that
//! socket and is in no file. It goes once: whoever reads the path in the core's files later finds nothing there.

use crate::PrivateFolder;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// Names the socket, in the environment that the core gets.
pub(crate) const FROM: &str = "HOPPER_ENV_FROM";
/// How long the server may take to answer. It waits for the question already when the core starts the terminal.
const ANSWER: Duration = Duration::from_secs(30);
const LOOK_AGAIN: Duration = Duration::from_millis(5);

/// A socket that answers one time. Only this person can open the folder it is in, and both go with this.
pub(crate) struct Handover {
    listener: UnixListener,
    socket: PathBuf,
    _folder: PrivateFolder,
}

impl Handover {
    /// A server that is killed before it answered leaves the folder, with a socket that nobody listens on.
    pub(crate) fn open() -> io::Result<Self> {
        Self::open_in_one_of([&std::env::temp_dir(), Path::new("/tmp")])
    }

    /// The first may have a path that is too long for a socket.
    fn open_in_one_of([first, second]: [&Path; 2]) -> io::Result<Self> {
        Self::open_below(first).or_else(|_| Self::open_below(second))
    }

    fn open_below(parent: &Path) -> io::Result<Self> {
        let folder = PrivateFolder::below(parent, "hopper-env")?;
        // Short, because a socket's path may have 103 bytes on macOS.
        let socket = folder.path().join("s");
        Ok(Self {
            listener: UnixListener::bind(&socket)?,
            socket,
            _folder: folder,
        })
    }

    pub(crate) fn socket(&self) -> &Path {
        &self.socket
    }

    /// Waits for the question and answers it.
    pub(crate) fn give(self, env: &BTreeMap<String, String>, limit: Duration) -> io::Result<()> {
        let mut asks = self.accept(limit)?;
        asks.set_write_timeout(Some(limit))?;
        asks.write_all(&serde_json::to_vec(env)?)?;
        asks.shutdown(Shutdown::Write)
    }

    fn accept(&self, limit: Duration) -> io::Result<UnixStream> {
        self.listener.set_nonblocking(true)?;
        let end = Instant::now() + limit;
        loop {
            match self.listener.accept() {
                Ok((asks, _)) => {
                    // On macOS it has this from the listener.
                    asks.set_nonblocking(false)?;
                    return Ok(asks);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock && Instant::now() < end => {
                    thread::sleep(LOOK_AGAIN);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    return Err(io::Error::new(ErrorKind::TimedOut, "nobody asked for it"));
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
}

/// Asks at that socket. An answer that was cut off is no answer.
pub(crate) fn fetch(socket: &OsStr) -> io::Result<BTreeMap<String, String>> {
    receive(UnixStream::connect(socket)?)
}

fn receive(mut server: UnixStream) -> io::Result<BTreeMap<String, String>> {
    // macOS refuses this when the server has answered and hung up already. Then nothing is left to wait for: what it
    // said is there to read, and so is the end.
    let _ = server.set_read_timeout(Some(ANSWER));
    let mut said = Vec::new();
    server.read_to_end(&mut said)?;
    // Not serde's own words, which could repeat a part of it.
    serde_json::from_slice(&said)
        .map_err(|_| io::Error::new(ErrorKind::UnexpectedEof, "it was not handed over whole"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_secs(5);

    fn env() -> BTreeMap<String, String> {
        // More than a socket takes at once.
        let long = "x".repeat(1 << 20);
        BTreeMap::from([("A".into(), "one\ntwo=2".into()), ("LONG".into(), long)])
    }

    #[test]
    fn it_is_handed_over_once_and_leaves_nothing() {
        let handover = Handover::open().unwrap();
        let socket = handover.socket().to_owned();
        let asks = thread::spawn({
            let socket = socket.clone();
            move || fetch(socket.as_os_str())
        });
        handover.give(&env(), SOON).unwrap();
        assert_eq!(asks.join().unwrap().unwrap(), env());
        assert!(fetch(socket.as_os_str()).is_err());
        assert!(!socket.parent().unwrap().exists());
    }

    #[test]
    fn of_two_who_ask_together_one_gets_it() {
        let handover = Handover::open().unwrap();
        let socket = handover.socket().to_owned();
        let asks = [(); 2].map(|()| {
            let socket = socket.clone();
            thread::spawn(move || fetch(socket.as_os_str()))
        });
        handover.give(&env(), SOON).unwrap();
        let got = asks.map(|one| one.join().unwrap().is_ok());
        assert_eq!(got.iter().filter(|&&got| got).count(), 1, "{got:?}");
    }

    /// macOS gives each person a folder like the one here, and a socket's path may have 103 bytes there.
    #[test]
    fn it_fits_into_a_folder_for_temporary_files_as_long_as_a_real_one() {
        let real = "/var/folders/zz/zyxvpxvq6csfxvn_n0000000000000/T/";
        let mut parent = std::env::temp_dir().into_os_string().into_string().unwrap();
        // One of the test's own, so that a short `/tmp` is as long as well.
        parent.push_str("/ht-");
        while parent.len() < real.len() {
            parent.push('x');
        }
        parent.push_str(&std::process::id().to_string());
        std::fs::create_dir(&parent).unwrap();
        let opened = Handover::open_below(Path::new(&parent));
        let length = opened.map(|handover| handover.socket().as_os_str().len());
        std::fs::remove_dir(&parent).unwrap();
        let length = length.expect("a socket");
        assert!((real.len()..=103).contains(&length), "{length}");
    }

    #[test]
    fn a_folder_that_is_too_long_for_a_socket_is_passed_over() {
        let long = std::env::temp_dir().join(format!("{:x<100}", std::process::id()));
        std::fs::create_dir(&long).unwrap();
        let alone = Handover::open_below(&long).map(drop);
        let opened = Handover::open_in_one_of([&long, Path::new("/tmp")]);
        // Fails when something is left in it.
        std::fs::remove_dir(&long).unwrap();
        assert!(alone.is_err());
        assert!(opened.unwrap().socket().starts_with("/tmp"));
    }

    /// macOS then refuses to set a time limit on the socket.
    #[test]
    fn a_server_that_answered_and_hung_up_at_once_is_heard() {
        let handover = Handover::open().unwrap();
        let asks = UnixStream::connect(handover.socket()).unwrap();
        let env = BTreeMap::from([("A".to_owned(), "1".to_owned())]);
        handover.give(&env, SOON).unwrap();
        assert_eq!(receive(asks).unwrap(), env);
    }

    #[test]
    fn half_of_it_is_refused() {
        let handover = Handover::open().unwrap();
        let socket = handover.socket().to_owned();
        let asks = thread::spawn(move || fetch(socket.as_os_str()));
        let mut server = handover.accept(SOON).unwrap();
        server.write_all(br#"{"A":"one","B":"#).unwrap();
        drop(server);
        assert!(asks.join().unwrap().is_err());
    }

    #[test]
    fn a_server_that_nobody_asks_does_not_wait_for_ever() {
        let handover = Handover::open().unwrap();
        let why = handover.give(&env(), Duration::from_millis(20));
        assert_eq!(why.unwrap_err().kind(), ErrorKind::TimedOut);
    }
}
