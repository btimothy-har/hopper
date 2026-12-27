//! TRY75: which agents wait in a call for a check. An experiment, not to be merged.

use hopper_domain::AgentId;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

macro_rules! say {
    ($($part:tt)*) => { eprintln!("TRY75 {} server: {}", crate::now(), format!($($part)*)) };
}
pub(crate) use say;

/// With `TRY75_DIE`, the first answer to an `end_step` is lost with the server that was about to give it.
pub(crate) fn dies_here() {
    let Ok(file) = std::env::var("TRY75_DIE") else {
        return;
    };
    if std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .is_ok()
    {
        say!("dies with its answer");
        std::process::exit(9);
    }
}

/// `wait`: the design that is tried. `memory`: `end_step` waits inside of `Calls::once` and nothing else changes.
/// Anything else is as it was.
pub(crate) fn mode() -> &'static str {
    match std::env::var("TRY75").as_deref() {
        Ok("memory") => "memory",
        Ok(_) => "wait",
        Err(_) => "today",
    }
}

/// Whether a call is known again by its id in the store.
pub(crate) fn keeps_ids() -> bool {
    std::env::var("TRY75").is_ok_and(|how| how.contains("ids"))
}

/// Whether the end of a turn ends the waits of its agent.
pub(crate) fn ends_with_turn() -> bool {
    std::env::var("TRY75").is_ok_and(|how| !how.contains("connection-only"))
}

/// Longer than an adapter lets pass before it asks again.
const GRACE: Duration = Duration::from_secs(4);

#[derive(Default)]
pub(crate) struct Waits(
    Mutex<HashMap<AgentId, Vec<u64>>>,
    /// When a call was last cut off that the end of its turn did not end.
    Mutex<HashMap<AgentId, Instant>>,
);

pub(crate) struct Wait<'a> {
    waits: &'a Waits,
    agent: AgentId,
    id: u64,
    call: String,
}

impl Waits {
    fn lock(&self) -> MutexGuard<'_, HashMap<AgentId, Vec<u64>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn enter(&self, agent: &AgentId, call: &str) -> Wait<'_> {
        let id = crate::random();
        self.lock().entry(agent.clone()).or_default().push(id);
        crate::waits::say!("{call} waits");
        Wait {
            waits: self,
            agent: agent.clone(),
            id,
            call: call.to_owned(),
        }
    }

    pub fn has(&self, agent: &AgentId) -> bool {
        self.lock().get(agent).is_some_and(|all| !all.is_empty())
    }

    /// The same, once a call that was cut off a moment ago had the time to come again.
    pub fn has_soon(&self, agent: &AgentId) -> bool {
        let gives_time = std::env::var("TRY75").is_ok_and(|how| how.contains("grace"));
        while gives_time && !self.has(agent) {
            let left = self.1.lock().unwrap_or_else(PoisonError::into_inner);
            if left.get(agent).is_none_or(|at| at.elapsed() > GRACE) {
                break;
            }
            drop(left);
            std::thread::sleep(Duration::from_millis(50));
        }
        self.has(agent)
    }

    pub fn leave(&self, agent: &AgentId) {
        self.1
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(agent);
        if self.lock().remove(agent).is_some_and(|all| !all.is_empty()) {
            crate::waits::say!("the turn ended with a call that waited");
        }
    }
}

impl Drop for Wait<'_> {
    fn drop(&mut self) {
        if let Some(all) = self.waits.lock().get_mut(&self.agent) {
            all.retain(|id| *id != self.id);
        }
        let mut left = self.waits.1.lock().unwrap_or_else(PoisonError::into_inner);
        left.insert(self.agent.clone(), Instant::now());
        crate::waits::say!("{} waits no longer", self.call);
    }
}
