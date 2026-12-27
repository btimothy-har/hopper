//! The port of a rig's server. It is written into the settings before a server listens on it, and each server of a
//! test listens on it anew, so that in between nothing holds it.
//!
//! No system hands out a port below 32768 by itself (Linux starts there, macOS at 49152), so only a program that asks
//! for that very number can take one of those. What keeps two rigs apart is a listener on the port above, held for as
//! long as the rig lasts: the system frees it when the test is killed. The web's real tests claim the same way, in
//! `web/tests/real/port.ts`, so the two have to agree on the numbers.

use std::hash::{BuildHasher, RandomState};
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

/// The server's ports are the even numbers from here, and each claim is the odd one above its port.
const FIRST: u16 = 20_000;
const PAIRS: u16 = 5_000;

pub struct Port {
    number: u16,
    _claim: TcpListener,
}

impl Port {
    pub fn claim() -> Self {
        // Anywhere, so that the next run does not get the port that a client of the last one may still ask.
        let any = RandomState::new().hash_one(std::process::id()) % u64::from(PAIRS);
        Self::claim_from(FIRST + 2 * u16::try_from(any).expect("below the number of pairs"))
    }

    /// The first pair from `start` on that nobody holds, going on at the lowest after the highest.
    pub fn claim_from(start: u16) -> Self {
        Self::claim_seen(start, &mut |_| {})
    }

    /// The same, showing each listener that it makes while it has it, so that a test can have a program keep a copy.
    pub(crate) fn claim_seen(start: u16, seen: &mut dyn FnMut(&TcpListener)) -> Self {
        let at = (start - FIRST) / 2;
        let mut pairs = (0..PAIRS).map(|step| FIRST + 2 * ((at + step) % PAIRS));
        let found = pairs.find_map(|number| {
            let claim = is_free(number + 1, seen).then(|| bind(number + 1, seen))??;
            // For the server, which is to listen on it, so nothing here does after it was asked about.
            if !is_free(number, seen) {
                return None;
            }
            Some(Self {
                number,
                _claim: claim,
            })
        });
        found.expect("no port is free from 20000 to 29999: end the programs that listen there")
    }

    pub fn number(&self) -> u16 {
        self.number
    }
}

/// Whether nobody listens on this port. It listens there itself for a moment, and asks only afterwards: macOS marks a
/// socket to be closed on exec only after it is made, so a program that another thread starts in between keeps a copy,
/// and listens there for as long as it lives.
fn is_free(port: u16, seen: &mut dyn FnMut(&TcpListener)) -> bool {
    // Held on this address by another, such as a rig's claim, which is not to be asked: nobody there takes a call.
    let Some(listener) = bind(port, seen) else {
        return false;
    };
    drop(listener);
    // macOS binds this address beside a program that listens on all of them, so ask whether anybody answers.
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    matches!(
        TcpStream::connect_timeout(&address, Duration::from_secs(1)),
        Err(why) if why.kind() == ErrorKind::ConnectionRefused
    )
}

/// `None` where somebody else listens.
fn bind(port: u16, seen: &mut dyn FnMut(&TcpListener)) -> Option<TcpListener> {
    match TcpListener::bind((Ipv4Addr::LOCALHOST, port)) {
        Ok(listener) => {
            seen(&listener);
            Some(listener)
        }
        Err(why) if why.kind() == ErrorKind::AddrInUse => None,
        Err(why) => panic!("listen on port {port}: {why}"),
    }
}
