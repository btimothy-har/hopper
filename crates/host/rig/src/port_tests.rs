use crate::port::Port;
use crate::{Binary, Rig, until};
use std::net::{Ipv4Addr, TcpListener};
use std::os::fd::OwnedFd;
use std::process::Command;
use std::sync::{Arc, Barrier};
use std::time::Duration;

/// Below this are all the ports of the rigs, and their claims.
const END: u16 = 30_000;

/// Some of what this system hands out to whoever asks for any. They are held, so that no two are the same.
fn handed_out() -> Vec<u16> {
    let held: Vec<_> = (0..100).map(|_| listen(0).expect("any port")).collect();
    let number = |one: &TcpListener| one.local_addr().expect("its address").port();
    held.iter().map(number).collect()
}

fn listen(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port))
}

/// Listens on a port that was just let go. A program that another test starts has a copy of this process's sockets until
/// it runs its own file, so the port may be held a moment longer.
fn take(address: Ipv4Addr, port: u16) -> TcpListener {
    until("a port that was let go", || {
        TcpListener::bind((address, port)).ok()
    })
}

#[test]
fn claims_at_the_same_time_never_share_a_port() {
    const AT_ONCE: usize = 8;
    let start = Barrier::new(AT_ONCE);
    let claims: Vec<Port> = std::thread::scope(|scope| {
        let claim = || {
            start.wait();
            Port::claim_from(24_000)
        };
        let all: Vec<_> = (0..AT_ONCE).map(|_| scope.spawn(claim)).collect();
        all.into_iter()
            .map(|one| one.join().expect("a claim"))
            .collect()
    });
    let mut numbers: Vec<_> = claims.iter().map(Port::number).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), AT_ONCE);
}

#[test]
fn a_claimed_port_can_be_bound_and_no_system_hands_it_out() {
    let claim = Port::claim();
    let number = claim.number();
    assert!(number + 1 < END, "{number}");
    assert!(handed_out().into_iter().all(|other| other >= END));
    drop(take(Ipv4Addr::LOCALHOST, number));
    assert!(listen(number + 1).is_err(), "the claim is held");
}

#[test]
fn a_number_that_another_holds_is_passed_over() {
    // As the other rig holds its claim, and as a program that asked for the very number holds it.
    for held in [1, 0] {
        let first = Port::claim().number();
        let _other = take(Ipv4Addr::LOCALHOST, first + held);
        assert_ne!(Port::claim_from(first).number(), first);
    }
}

#[test]
fn a_number_that_a_program_holds_on_all_addresses_is_passed_over() {
    // Such a listener is open to the network, and a person's firewall asks them about it.
    if std::env::var_os("CI").is_none() {
        eprintln!("skipped: this listens on all addresses, which only a run in CI does");
        return;
    }
    // macOS lets 127.0.0.1 be bound beside such a listener, which would then lose the connections made to it.
    for held in [1, 0] {
        let first = Port::claim().number();
        let _other = take(Ipv4Addr::UNSPECIFIED, first + held);
        assert_ne!(Port::claim_from(first).number(), first);
    }
}

/// As when another thread starts a program at the very moment a claim listens, which macOS then hands a copy. Here the
/// program is given one, at each of the times that the claim listens on the port for the server.
#[test]
fn a_port_that_a_program_got_a_copy_of_is_not_handed_out() {
    for nth in 1..=2 {
        let start = Port::claim().number();
        let mut listened = 0;
        let mut program = None;
        let claim = Port::claim_seen(start, &mut |listener| {
            if listener.local_addr().expect("its address").port() != start {
                return;
            }
            listened += 1;
            if listened == nth {
                let copy = OwnedFd::from(listener.try_clone().expect("a copy"));
                let mut holds = Command::new("sleep");
                program = Some(holds.arg("60").stdin(copy).spawn().expect("start sleep"));
            }
        });
        // Looked at before the program is ended, which lets the copy go.
        let is_free = (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            listen(claim.number()).is_ok()
        });
        if let Some(mut program) = program {
            program.kill().expect("kill");
            program.wait().expect("wait");
        }
        assert!(
            is_free,
            "a program that got a copy the {nth}. time holds {}",
            claim.number()
        );
    }
}

#[test]
fn a_rigs_port_is_its_own_before_a_server_and_between_two() {
    let Some(rig) = Rig::new(Binary::WithTheFake, "fake", &[], Arc::new(())) else {
        return;
    };
    let settings =
        std::fs::read_to_string(rig.home.join("config/settings.json")).expect("settings");
    let settings: serde_json::Value = serde_json::from_str(&settings).expect("JSON");
    let number = u16::try_from(settings["port"].as_u64().expect("a port")).expect("a port");
    let is_its_own = || {
        assert!(number + 1 < END, "{number} can be handed to anybody");
        assert_ne!(Port::claim_from(number).number(), number);
    };
    is_its_own();
    drop(rig.serve());
    is_its_own();
}
