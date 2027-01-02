//! Stop, Restart and Close: what somebody asks to be done with an agent that is there.
//!
//! All three go one way. The store hears what is asked for and what runs of the agent, all of that is ended, and then
//! comes the last word: it is stopped, is to be started again, or is closed. A server that dies on that way leaves the
//! rest to the next one, which goes on from what the store has.

use super::{Crew, lock};
use crate::answer::ApiError;
use crate::now;
use hopper_domain::asked::{Door, Wish, check_door};
use hopper_domain::{AgentId, Caller, Refusal, SessionId, printable_line};
use hopper_host::terminals::State;
use hopper_protocol::{Agent, Person};
use hopper_store::{AgentRecord, Asked, Run};
use std::sync::Arc;
use std::thread;

impl Crew {
    /// Ends an agent's program with all that it started, and leaves it so until somebody starts it again. It keeps its
    /// conversation, its tickets and its working copy.
    pub fn stop(self: &Arc<Self>, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        self.do_alone(who, agent, Wish::Stop)
    }

    pub fn restart(self: &Arc<Self>, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        self.do_alone(who, agent, Wish::Restart)
    }

    pub fn close(self: &Arc<Self>, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        self.do_alone(who, agent, Wish::Close)
    }

    /// Starts an agent again whose program ended. One that still runs is reached with a post, and keeps its turn.
    pub fn reopen(self: &Arc<Self>, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        let record = self.alone(agent, || {
            let record = self.store.agent(agent)?;
            check_door(record.asked.as_ref().map(Asked::under_way), Door::Reopen)?;
            if matches!(record.run, Run::Preparing | Run::Running { .. }) {
                return Err(Refusal::conflict(
                    "that Operator still runs: write to it in its ticket. If it hangs, close the Job and assign the \
                     ticket to another one",
                )
                .into());
            }
            self.ask(who, record, Wish::Restart)
        })?;
        Ok(self.view(record))
    }

    fn do_alone(
        self: &Arc<Self>,
        who: &Caller,
        agent: &AgentId,
        wish: Wish,
    ) -> Result<Agent, ApiError> {
        let record = self.alone(agent, || self.ask(who, self.store.agent(agent)?, wish))?;
        Ok(self.view(record))
    }

    /// The caller has the agent to itself.
    fn ask(
        self: &Arc<Self>,
        who: &Caller,
        before: AgentRecord,
        wish: Wish,
    ) -> Result<AgentRecord, ApiError> {
        let agent = &before.id;
        if wish == Wish::Close && matches!(before.run, Run::Closed { .. }) {
            return Ok(before);
        }
        self.store.check_may_ask(who, agent, wish)?;
        // It waits for Hopper's next try, and nothing of it runs. What holds the terminals may be why it does not start.
        if wish == Wish::Stop && before.asked.is_none() && matches!(before.run, Run::Ended { .. }) {
            self.store.stop_agent(who, agent, now())?;
            return Ok(self.store.agent(agent)?);
        }
        let last = self.store.last_session(agent)?;
        // What an earlier wish noted is what has to end, also when nothing leads to it any more.
        let is_new = before.asked.is_none();
        let runs = match &last {
            Some(session) if is_new => {
                self.machine.wake().map_err(ApiError::unavailable)?;
                Some(self.machine.note(session)?)
            }
            _ => None,
        };
        self.store.ask(who, agent, wish, runs.as_deref(), now())?;
        let done = self.carry_out(agent);
        let after = self.store.agent(agent)?;
        let Err(why) = done else {
            self.note_outcome(agent, Ok(()))?;
            return Ok(after);
        };
        // Once all has ended, a folder may be gone, and there is no way back.
        let is_open = after.asked.is_some_and(|asked| asked.runs.is_some());
        if is_new && is_open && last.is_some_and(|session| self.is_seen_running(&session)) {
            self.store.take_back(agent, now())?;
            return Err(why);
        }
        // It goes on, so this must not read as a refusal.
        let line = wish.unfinished(why.told().0);
        self.note_outcome(agent, Err(&why))?;
        Err(why.saying(line))
    }

    /// Has what did not succeed tried again, by this server or the next one, and says why it did not.
    fn note_outcome(&self, agent: &AgentId, done: Result<(), &ApiError>) -> Result<(), ApiError> {
        let Err(why) = done else {
            lock(&self.unfinished).remove(agent);
            return Ok(());
        };
        let (line, reason) = why.told();
        let line = printable_line(line);
        let before = lock(&self.unfinished).insert(agent.clone(), Some(line.clone()));
        if before != Some(Some(line)) {
            if let Some(reason) = reason {
                eprintln!("hopper: what was asked of an agent is not finished: {reason}");
            }
            self.store.agent_changed(agent, now())?;
        }
        Ok(())
    }

    /// Goes on with what is asked of an agent, up to the last word. The caller has the agent to itself.
    fn carry_out(self: &Arc<Self>, agent: &AgentId) -> Result<(), ApiError> {
        let record = self.store.agent(agent)?;
        // Without anything asked, somebody was quicker.
        let Some(Asked { wish, runs }) = &record.asked else {
            return Ok(());
        };
        if let (Some(runs), Some(session)) = (runs, self.store.last_session(agent)?) {
            self.machine.wake().map_err(ApiError::unavailable)?;
            self.machine.end_noted(&session, runs)?;
        }
        // Whether this may be was asked with the wish.
        let who = &Caller::Human;
        match wish {
            Wish::Stop => self.store.stop_agent(who, agent, now())?,
            Wish::Restart => {
                self.store.run_again(who, agent, now())?;
                self.launch_soon(agent);
            }
            Wish::Close => {
                self.store.all_ended(agent, now())?;
                let note = self.put_away(&record);
                let note = note.as_deref();
                self.store.close_agent(who, agent, note, now())?;
            }
        }
        Ok(())
    }

    /// Takes away the folder of an agent that is being closed, and says what became of it.
    fn put_away(&self, record: &AgentRecord) -> Option<String> {
        match (&record.person, &record.copy) {
            (Person::Foreman { floor_id, .. }, _) => {
                self.close_floor_folder(&record.worksite, floor_id)
            }
            (Person::Operator { job, .. }, Some(copy)) => {
                Some(self.close_copy(&record.worksite, &job.id, copy))
            }
            _ => None,
        }
    }

    /// Whether the list of terminals answers and shows a session's program running. When nobody can tell, what was
    /// asked for holds.
    fn is_seen_running(&self, session: &SessionId) -> bool {
        self.machine.list().is_ok_and(|all| {
            all.iter()
                .any(|one| one.id == *session && !matches!(one.state, State::Gone(_)))
        })
    }

    /// Goes on with all that was asked for and is not done.
    pub(super) fn finish_asked(self: &Arc<Self>) {
        let left: Vec<_> = lock(&self.unfinished).keys().cloned().collect();
        for agent in left {
            let crew = Arc::clone(self);
            // On a thread of its own, since it can take seconds.
            thread::spawn(move || {
                // Refused while something else happens to the agent. Then the next look sees what came of that.
                let _ = crew.alone_as(&agent, true, || {
                    crew.note_outcome(&agent, crew.carry_out(&agent).as_ref().copied())
                });
            });
        }
    }
}
