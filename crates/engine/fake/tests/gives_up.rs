//! The stand-in engine has no controlling terminal under `hopper hold`, so the end of its input is all that tells it
//! that its terminal went. It ends then, however long the server has been out of reach.

#[path = "../../../host/rig/src/apart.rs"]
#[allow(dead_code, reason = "this test takes only the way to start a program")]
mod apart;

use apart::Apart;
use hopper_engine::wire::{self, KEY_VARIABLE, SERVER_VARIABLE};
use hopper_fake_engine::stand_in::{Heard, StandIn};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);

/// An engine and its folder. Both go with this, also when the test fails.
struct Engine(Child, PathBuf);

impl Engine {
    fn start(test: &str, server: &StandIn) -> Self {
        let folder =
            std::env::temp_dir().join(format!("hopper-gone-{}-{test}", std::process::id()));
        let home = folder.join("home");
        std::fs::create_dir_all(home.join("config")).expect("a folder");
        std::fs::write(home.join("config/settings.json"), r#"{"port": 0}"#).expect("settings");
        let key = server.key();
        let vars = [
            (SERVER_VARIABLE.to_owned(), server.address()),
            (KEY_VARIABLE.to_owned(), key.reveal().to_owned()),
        ];
        let child = Apart::new(&[&folder], &home, &vars)
            .command(env!("CARGO_BIN_EXE_hopper-fake-engine"))
            .arg(folder.join("talks"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .expect("start the engine");
        Self(child, folder)
    }

    /// Takes its input away, and says whether it ended.
    fn ends_without_input(&mut self) -> bool {
        assert!(self.0.try_wait().expect("look").is_none(), "it ended early");
        drop(self.0.stdin.take());
        let end = Instant::now() + PATIENCE;
        while Instant::now() < end {
            if self.0.try_wait().expect("look").is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

#[test]
fn it_ends_with_its_input_while_its_session_is_not_answered() {
    let server = StandIn::start();
    server.set_down(true);
    let mut engine = Engine::start("opening", &server);
    assert!(server.until_missed(wire::SESSION, PATIENCE));
    assert!(engine.ends_without_input());
}

#[test]
fn it_ends_with_its_input_while_it_waits_for_a_server_that_went_down() {
    let server = StandIn::start();
    let mut engine = Engine::start("waiting", &server);
    let opened = |heard: &[Heard]| {
        heard
            .iter()
            .any(|one| matches!(one, Heard::Opened(_)))
            .then_some(())
    };
    server.until(PATIENCE, opened).expect("a session");
    server.set_down(true);
    assert!(server.until_missed(wire::NEXT, PATIENCE));
    assert!(engine.ends_without_input());
}
