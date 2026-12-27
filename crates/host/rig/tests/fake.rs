//! The rig's tests with the fake engine in the server.

use std::sync::Arc;

use hopper_rig::{AfterStop, Binary, Rig, off_the_disk, server_tests, two_engines};

fn rig() -> Option<(Rig, ())> {
    Rig::new(Binary::WithTheFake, "fake", &[], Arc::new(())).map(|rig| (rig, ()))
}

server_tests!(rig, AfterStop::TakesPosts);

#[test]
fn an_agents_environment_is_the_shells_of_its_start_and_in_no_file_of_the_core() {
    if let Some((rig, ())) = rig() {
        off_the_disk(&rig);
    }
}

#[test]
fn agents_of_one_server_stay_on_the_engine_they_began_with() {
    if let Some((rig, ())) = rig() {
        two_engines(&rig, "fake");
    }
}
