//! The rig's tests with the fake engine in the server.

use std::sync::Arc;

use hopper_rig::{AfterStop, Binary, Rig, server_tests, two_engines};

fn rig() -> Option<(Rig, ())> {
    Rig::new(Binary::WithTheFake, "fake", &[], Arc::new(())).map(|rig| (rig, ()))
}

server_tests!(rig, AfterStop::TakesPosts);

#[test]
fn agents_of_one_server_stay_on_the_engine_they_began_with() {
    if let Some((rig, ())) = rig() {
        two_engines(&rig, "fake");
    }
}
