//! Which agents wait in a call for the result of a check. Whoever has a result asks here whether to post it as well.

use hopper_domain::AgentId;
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// An adapter that lost its connection asks again within three seconds. Until then its call counts as waiting.
const GRACE: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Calls {
    waiting: Vec<u64>,
    /// How many there were, which numbers the next one.
    begun: u64,
    /// How many were answered with a result.
    answered: u64,
    /// When one ended without an answer that may come again.
    cut_off: Option<Instant>,
}

impl Calls {
    /// For how long one that was cut off may still come again.
    fn grace(&self) -> Option<Duration> {
        GRACE.checked_sub(self.cut_off?.elapsed())
    }
}

#[derive(Default)]
pub(crate) struct Waits {
    of: Mutex<HashMap<AgentId, Calls>>,
    changed: Condvar,
}

/// One call that waits, for as long as this lives.
pub(crate) struct Wait {
    waits: Arc<Waits>,
    agent: AgentId,
    number: u64,
}

/// How many answers there had been when somebody was seen waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Before(u64);

impl Waits {
    fn lock(&self) -> MutexGuard<'_, HashMap<AgentId, Calls>> {
        self.of.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change<T>(&self, agent: &AgentId, change: impl FnOnce(&mut Calls) -> T) -> T {
        let done = change(self.lock().entry(agent.clone()).or_default());
        self.changed.notify_all();
        done
    }

    pub fn begin(self: &Arc<Self>, agent: &AgentId) -> Wait {
        let number = self.change(agent, |calls| {
            calls.begun += 1;
            calls.waiting.push(calls.begun);
            calls.begun
        });
        Wait {
            waits: Arc::clone(self),
            agent: agent.clone(),
            number,
        }
    }

    /// The agent's turn is over, so no call of it waits any more, whatever the connection says.
    pub fn turn_ended(&self, agent: &AgentId) {
        self.change(agent, |calls| {
            calls.waiting.clear();
            calls.cut_off = None;
        });
    }

    /// A call may have waited at the last server, and then it comes to this one.
    pub fn may_come_again(&self, agent: &AgentId) {
        self.change(agent, |calls| calls.cut_off = Some(Instant::now()));
    }

    /// Whether a call of the agent waits. Takes a moment when one was cut off just now.
    pub fn waiting(&self, agent: &AgentId) -> Option<Before> {
        self.look(agent, |calls| {
            (!calls.waiting.is_empty()).then_some(Before(calls.answered))
        })
    }

    /// Whether a call that was seen waiting got its answer. Waits until it has, or until it is gone for good.
    pub fn was_answered(&self, agent: &AgentId, before: Before) -> bool {
        let answered = |calls: &Calls| (calls.answered > before.0).then_some(());
        self.look(agent, answered).is_some()
    }

    /// `None` once there is nothing and no call waits or may come again.
    fn look<T>(&self, agent: &AgentId, find: impl Fn(&Calls) -> Option<T>) -> Option<T> {
        let mut of = self.lock();
        loop {
            let calls = of.get(agent)?;
            if let Some(found) = find(calls) {
                return Some(found);
            }
            // One that waits says when it ends, and one that was cut off may come again only so long.
            let most = if calls.waiting.is_empty() {
                calls.grace()?
            } else {
                Duration::MAX
            };
            let woken = self.changed.wait_timeout(of, most);
            of = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

impl Wait {
    /// It is answered with a result now.
    pub fn answered(self) {
        self.waits.change(&self.agent, |calls| {
            // The turn may have ended without it, and then nobody reads the answer.
            if calls.leaves(self.number) {
                calls.answered += 1;
            }
        });
    }
}

impl Calls {
    fn leaves(&mut self, number: u64) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|one| *one != number);
        self.waiting.len() < before
    }
}

impl Drop for Wait {
    fn drop(&mut self) {
        self.waits.change(&self.agent, |calls| {
            if calls.leaves(self.number) {
                calls.cut_off = Some(Instant::now());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_that_went_away_without_its_answer_does_not_count_as_answered() {
        let (waits, agent) = (Arc::new(Waits::default()), AgentId::mint(1));
        assert_eq!(waits.waiting(&agent), None);

        let wait = waits.begin(&agent);
        let before = waits.waiting(&agent).expect("it waits");
        wait.answered();
        assert!(waits.was_answered(&agent, before));
        // It is over, so the next result has nobody who waits.
        assert_eq!(waits.waiting(&agent), None);

        // The turn ends after somebody was seen waiting. What the open connection is answered then, nobody reads.
        let wait = waits.begin(&agent);
        let before = waits.waiting(&agent).expect("it waits");
        waits.turn_ended(&agent);
        wait.answered();
        assert!(!waits.was_answered(&agent, before));

        // One that is cut off after it was seen, and comes again in time.
        let wait = waits.begin(&agent);
        let before = waits.waiting(&agent).expect("it waits");
        drop(wait);
        waits.begin(&agent).answered();
        assert!(waits.was_answered(&agent, before));
    }
}
