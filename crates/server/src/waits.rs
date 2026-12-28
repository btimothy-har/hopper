//! Which agents wait in a call for the result of a check. Whoever has a result asks here whether to post it as well.

use hopper_domain::{AgentId, TokenId};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Times {
    /// An adapter that lost its connection asks again within three seconds. Until then its call counts as waiting. For
    /// as long, an answer may not have been read yet.
    pub grace: Duration,
    /// Between two looks for an answer in a conversation.
    pub look: Duration,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            grace: Duration::from_secs(5),
            look: Duration::from_millis(250),
        }
    }
}

/// An answer, by the call that it was for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Given {
    pub session: TokenId,
    /// As its conversation names it too.
    pub call: String,
}

/// What became of the last answer. That it was sent does not say that the agent read it.
#[derive(Debug, Default)]
enum Last {
    #[default]
    Read,
    /// The server has heard nothing of the agent since.
    Sent(Instant, Given),
    /// The turn was cut off right after it.
    CutOff(Given),
}

#[derive(Default)]
struct Calls {
    /// By their numbers, each with the call.
    waiting: Vec<(u64, String)>,
    /// How many there were, which numbers the next one.
    begun: u64,
    /// How many were answered with a result.
    answered: u64,
    last: Last,
    /// When one ended without an answer that may come again.
    cut_off: Option<Instant>,
}

impl Calls {
    /// For how long one that was cut off may still come again.
    fn grace(&self, most: Duration) -> Option<Duration> {
        most.checked_sub(self.cut_off?.elapsed())
    }
}

pub(crate) struct Waits {
    pub times: Times,
    of: Mutex<HashMap<AgentId, Calls>>,
    changed: Condvar,
}

/// One call that waits, for as long as this lives.
pub(crate) struct Wait {
    waits: Arc<Waits>,
    agent: AgentId,
    given: Given,
    number: u64,
}

/// What became of the answer that somebody waited for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Read,
    /// Nothing says otherwise, if its session still runs.
    Sent(Given),
    /// Only the conversation says whether the agent has it.
    CutOff(Given),
    /// There was none.
    Never,
}

/// A call that was seen waiting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Before {
    /// How many answers there had been by then.
    answered: u64,
    pub call: String,
}

impl Before {
    /// One that waited at the last server. This one has answered nothing yet.
    pub fn at_last_server(call: String) -> Self {
        Self { answered: 0, call }
    }
}

impl Waits {
    pub fn new(times: Times) -> Self {
        Self {
            times,
            of: Mutex::default(),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<AgentId, Calls>> {
        self.of.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change<T>(&self, agent: &AgentId, change: impl FnOnce(&mut Calls) -> T) -> T {
        let done = change(self.lock().entry(agent.clone()).or_default());
        self.changed.notify_all();
        done
    }

    pub fn begin(self: &Arc<Self>, agent: &AgentId, given: Given) -> Wait {
        let number = self.change(agent, |calls| {
            calls.begun += 1;
            calls.waiting.push((calls.begun, given.call.clone()));
            calls.begun
        });
        Wait {
            waits: Arc::clone(self),
            agent: agent.clone(),
            given,
            number,
        }
    }

    /// The agent's turn is over, so no call of it waits any more, whatever the connection says.
    pub fn turn_ended(&self, agent: &AgentId, is_cut_off: bool) {
        self.change(agent, |calls| {
            if let Last::Sent(at, given) = &calls.last {
                calls.last = if is_cut_off && at.elapsed() < self.times.grace {
                    Last::CutOff(given.clone())
                } else {
                    Last::Read
                };
            }
            calls.waiting.clear();
            calls.cut_off = None;
        });
    }

    /// The agent does something else, so it has read what it was answered.
    pub fn goes_on(&self, agent: &AgentId) {
        self.change(agent, |calls| {
            if let Last::Sent(..) = calls.last {
                calls.last = Last::Read;
            }
        });
    }

    /// A call may have waited at the last server, and then it comes to this one.
    pub fn may_come_again(&self, agent: &AgentId) {
        self.change(agent, |calls| calls.cut_off = Some(Instant::now()));
    }

    /// Whether a call of the agent waits. Takes a moment when one was cut off just now.
    pub fn waiting(&self, agent: &AgentId) -> Option<Before> {
        self.look(agent, |calls| {
            if let Some((_, call)) = calls.waiting.last() {
                Look::Found(Before {
                    answered: calls.answered,
                    call: call.clone(),
                })
            } else {
                calls
                    .grace(self.times.grace)
                    .map_or(Look::Nothing, Look::Again)
            }
        })
    }

    /// What a call that was seen waiting came to. Waits until that is known.
    pub fn answer(&self, agent: &AgentId, before: &Before) -> Answer {
        let found = self.look(agent, |calls| {
            if calls.answered == before.answered {
                return if calls.waiting.is_empty() {
                    calls
                        .grace(self.times.grace)
                        .map_or(Look::Nothing, Look::Again)
                } else {
                    // It says when it ends.
                    Look::Again(Duration::MAX)
                };
            }
            match &calls.last {
                Last::Read => Look::Found(Answer::Read),
                Last::CutOff(given) => Look::Found(Answer::CutOff(given.clone())),
                Last::Sent(at, given) => match self.times.grace.checked_sub(at.elapsed()) {
                    Some(left) => Look::Again(left),
                    None => Look::Found(Answer::Sent(given.clone())),
                },
            }
        });
        found.unwrap_or(Answer::Never)
    }

    fn look<T>(&self, agent: &AgentId, find: impl Fn(&Calls) -> Look<T>) -> Option<T> {
        let mut of = self.lock();
        loop {
            let most = match find(of.get(agent)?) {
                Look::Found(found) => return Some(found),
                Look::Nothing => return None,
                Look::Again(most) => most,
            };
            let woken = self.changed.wait_timeout(of, most);
            of = woken.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

enum Look<T> {
    Found(T),
    Nothing,
    /// When something changes, or after so long.
    Again(Duration),
}

impl Wait {
    /// It is answered with a result now.
    pub fn answered(self) {
        self.waits.change(&self.agent, |calls| {
            // The turn may have ended without it, and then nobody reads the answer.
            if calls.leaves(self.number) {
                calls.answered += 1;
                calls.last = Last::Sent(Instant::now(), self.given.clone());
            }
        });
    }
}

impl Calls {
    fn leaves(&mut self, number: u64) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|(one, _)| *one != number);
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
    fn an_answer_counts_only_when_its_agent_went_on_after_it() {
        let times = Times {
            grace: Duration::from_millis(200),
            ..Times::default()
        };
        let (waits, agent) = (Arc::new(Waits::new(times)), AgentId::mint(1));
        let given = Given {
            session: TokenId::mint(1),
            call: "one".to_owned(),
        };
        assert_eq!(waits.waiting(&agent), None);
        let seen = || {
            let wait = waits.begin(&agent, given.clone());
            (wait, waits.waiting(&agent).expect("it waits"))
        };

        let (wait, before) = seen();
        wait.answered();
        // It is over, so the next result has nobody who waits.
        assert_eq!(waits.waiting(&agent), None);
        waits.goes_on(&agent);
        waits.turn_ended(&agent, true);
        assert_eq!(waits.answer(&agent, &before), Answer::Read);

        let (wait, before) = seen();
        wait.answered();
        waits.turn_ended(&agent, false);
        assert_eq!(waits.answer(&agent, &before), Answer::Read);

        // The turn is stopped at the moment of the answer.
        let (wait, before) = seen();
        wait.answered();
        waits.turn_ended(&agent, true);
        let cut_off = Answer::CutOff(given.clone());
        assert_eq!(waits.answer(&agent, &before), cut_off);

        // It was over before. What the open connection is answered then, nobody reads.
        let (wait, before) = seen();
        waits.turn_ended(&agent, true);
        wait.answered();
        assert_eq!(waits.answer(&agent, &before), Answer::Never);

        // One is cut off after it was seen, and comes again in time.
        let (wait, before) = seen();
        drop(wait);
        waits.begin(&agent, given.clone()).answered();
        waits.goes_on(&agent);
        assert_eq!(waits.answer(&agent, &before), Answer::Read);

        // Nothing is heard of the agent afterwards.
        let (wait, before) = seen();
        wait.answered();
        assert_eq!(waits.answer(&agent, &before), Answer::Sent(given));
    }
}
