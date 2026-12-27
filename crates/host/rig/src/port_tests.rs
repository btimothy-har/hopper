use crate::port::Port;
use crate::{Binary, Rig};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::{Arc, Barrier};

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
    drop(listen(number).expect("the port is free for the server"));
    assert!(listen(number + 1).is_err(), "the claim is held");
}

#[test]
fn a_number_that_another_holds_is_passed_over() {
    // As the other rig holds its claim, and as a program that asked for the very number holds it.
    for held in [1, 0] {
        let first = Port::claim().number();
        let _other = listen(first + held).expect("free again");
        assert_ne!(Port::claim_from(first).number(), first);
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
