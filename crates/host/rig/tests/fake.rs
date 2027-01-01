//! The rig's tests with the fake engine in the server.

use std::sync::Arc;

use hopper_rig::{
    AfterStop, Binary, Rig, another_repository, dies_in, dies_while_a_copy_is_put_away,
    leaves_the_mode, off_the_disk, server_tests, two_engines,
};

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
fn a_persons_terminal_has_its_own_mode_again_after_ctrl_c_and_after_leaving() {
    if let Some((rig, ())) = rig() {
        leaves_the_mode(&rig);
    }
}

#[test]
fn agents_of_one_server_stay_on_the_engine_they_began_with() {
    if let Some((rig, ())) = rig() {
        two_engines(&rig, "fake");
    }
}

#[test]
fn a_worksite_goes_to_another_repository_once_no_job_is_open() {
    if let Some((rig, ())) = rig() {
        another_repository(&rig);
    }
}

#[test]
fn a_stop_that_its_server_did_not_live_to_finish_is_finished_by_the_next_one() {
    if let Some((rig, ())) = rig() {
        dies_in(&rig, "stop");
    }
}

#[test]
fn a_restart_that_its_server_did_not_live_to_finish_is_finished_by_the_next_one() {
    if let Some((rig, ())) = rig() {
        dies_in(&rig, "restart");
    }
}

#[test]
fn a_close_that_its_server_did_not_live_to_finish_is_finished_by_the_next_one() {
    if let Some((rig, ())) = rig() {
        dies_in(&rig, "close");
    }
}

#[test]
fn a_job_whose_server_died_while_its_copy_was_put_away_is_closed_and_never_started() {
    if let Some((rig, ())) = rig() {
        dies_while_a_copy_is_put_away(&rig);
    }
}

#[test]
fn an_upgrade_names_the_agents_that_a_restart_would_change() {
    if let Some((rig, ())) = rig() {
        hopper_rig::upgrade_names(&rig);
    }
}
