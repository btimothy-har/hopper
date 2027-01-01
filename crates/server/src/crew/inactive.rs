//! Making a worksite inactive, and active again. The store refuses what an inactive one does not take; what is left for
//! the server is to stop the agents that have a program.

use super::Crew;
use crate::answer::ApiError;
use crate::now;
use hopper_domain::asked::Wish;
use hopper_domain::{AgentId, Caller, WorksiteKey};
use hopper_protocol::WorksiteAction;
use hopper_store::{Run, StoreError};
use std::collections::HashSet;
use std::sync::Arc;
use std::thread;

impl Crew {
    pub fn act_on_worksite(
        self: &Arc<Self>,
        who: &Caller,
        worksite: &WorksiteKey,
        action: WorksiteAction,
    ) -> Result<(), ApiError> {
        let active = action == WorksiteAction::MakeActive;
        self.store
            .set_worksite_active(who, worksite, active, now())?;
        if active {
            self.run_waiting_checks()?;
            return Ok(());
        }
        // Stopped side by side, since each can take seconds.
        let failed = thread::scope(|scope| {
            let running = self
                .to_stop()?
                .into_iter()
                .map(|agent| scope.spawn(move || self.stop(&Caller::Human, &agent).err()));
            let running: Vec<_> = running.collect();
            let mut failed = running
                .into_iter()
                .filter_map(|one| one.join().ok().flatten());
            Ok::<_, StoreError>(failed.next())
        })?;
        match failed {
            None => Ok(()),
            Some(why) => {
                let line = format!(
                    "The worksite is inactive, but not all of it has stopped yet: {}. Hopper goes on trying",
                    why.told().0
                );
                Err(why.saying(line))
            }
        }
    }

    /// The agents of inactive worksites that still have a program.
    fn to_stop(&self) -> Result<Vec<AgentId>, StoreError> {
        let inactive = self.inactive()?;
        let mut all = self.store.agents(None, false)?;
        all.retain(|record| {
            let is_closing = record
                .asked
                .as_ref()
                .is_some_and(|asked| asked.wish == Wish::Close);
            inactive.contains(&record.worksite)
                && matches!(record.run, Run::Running { .. })
                && !is_closing
        });
        Ok(all.into_iter().map(|record| record.id).collect())
    }

    pub(super) fn inactive(&self) -> Result<HashSet<WorksiteKey>, StoreError> {
        let all = self.store.inactive_worksites()?;
        Ok(all.into_iter().map(|worksite| worksite.key).collect())
    }

    /// Stops what still runs in an inactive worksite: a server can die between marking it and stopping its agents, and
    /// a try can fail.
    pub(super) fn stop_inactive(self: &Arc<Self>) {
        // A store that fails now is asked again at the next look.
        for agent in self.to_stop().unwrap_or_default() {
            let crew = Arc::clone(self);
            // Refused while something else happens to the agent. Then the next look sees what came of that.
            thread::spawn(move || drop(crew.stop(&Caller::Human, &agent)));
        }
    }
}
