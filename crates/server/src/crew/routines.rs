//! Hands the foremen the routines whose time has come. What is done with each is a rule in `hopper-domain`.

use super::{Crew, lock, session_of};
use hopper_domain::Caller;
use hopper_domain::routines::{DueNow, ForemanIs, due_now};
use hopper_host::terminals::State;
use hopper_protocol::Person;
use hopper_store::{AgentRecord, DueRoutine, Run, StoreError};
use std::sync::Arc;
use std::thread;

impl Crew {
    /// Deals with every routine that is due at `at`. One that waits is due again the next time.
    pub(super) fn run_routines(self: &Arc<Self>, at: i64) -> Result<(), StoreError> {
        let due = self.store.due_routines(at)?;
        if due.is_empty() {
            return Ok(());
        }
        let records = self.store.agents(None, false)?;
        for routine in due {
            let foreman = records.iter().find(|record| {
                record.worksite == routine.worksite
                    && matches!(record.person, Person::Foreman { .. })
            });
            let is = foreman.map_or(ForemanIs::Absent, |foreman| self.foreman_is(foreman));
            match (due_now(routine.is_archived, is), foreman) {
                (DueNow::Wait, _) => {}
                (DueNow::HandOver, Some(foreman)) => self.hand_over(&routine, foreman, at)?,
                (DueNow::StartAndHandOver, Some(foreman)) => {
                    self.start_and_hand_over(routine, foreman.clone(), at);
                }
                (DueNow::Pass, _) | (_, None) => {
                    self.store
                        .pass_routine(&routine, self.machine.zones(), at)?;
                }
            }
        }
        Ok(())
    }

    fn foreman_is(&self, foreman: &AgentRecord) -> ForemanIs {
        if foreman.asked.is_some() {
            return ForemanIs::Busy;
        }
        match &foreman.run {
            Run::Closed { .. } => ForemanIs::Absent,
            Run::Stopped { .. } => ForemanIs::Stopped,
            Run::Ended { .. } => ForemanIs::Ended,
            Run::Preparing => ForemanIs::Busy,
            Run::Running { .. } => {
                let sight = lock(&self.sight);
                let seen = session_of(foreman).and_then(|session| sight.of(session));
                match seen.map(|seen| &seen.state) {
                    // The next turn may do better than one that failed.
                    Some(State::Idle | State::Done | State::Error { .. }) => ForemanIs::Free,
                    _ => ForemanIs::Busy,
                }
            }
        }
    }

    fn hand_over(
        &self,
        routine: &DueRoutine,
        foreman: &AgentRecord,
        at: i64,
    ) -> Result<(), StoreError> {
        let zones = self.machine.zones();
        self.store
            .hand_over_routine(routine, &foreman.id, zones, at)
            .map(drop)
    }

    /// The message goes out once the start is under way and waits for the agent, so a start that fails is tried once for
    /// each due time and not for ever. A server that dies in between leaves the routine due.
    fn start_and_hand_over(self: &Arc<Self>, routine: DueRoutine, foreman: AgentRecord, at: i64) {
        let crew = Arc::clone(self);
        // On a thread of its own, since it can take seconds.
        thread::spawn(move || {
            // Refused while something else happens to it, also when another routine has just started it. Then the next
            // look sees what came of that.
            if crew.reopen(&Caller::Human, &foreman.id).is_ok() {
                let _ = crew.hand_over(&routine, &foreman, at);
            }
        });
    }
}
