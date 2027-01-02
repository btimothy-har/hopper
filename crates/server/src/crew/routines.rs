//! Hands the foremen the routines whose time has come. What is done with each is a rule in `hopper-domain`.

use super::{Crew, lock, session_of};
use hopper_domain::fleet::ask_again_after;
use hopper_domain::routines::{DueNow, ForemanIs, due_now};
use hopper_domain::{Caller, WorksiteKey};
use hopper_host::terminals::State;
use hopper_protocol::Person;
use hopper_store::{AgentRecord, Run, StoreError};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Instant;

/// Where a refresh that a routine waits for stands. Once it is given up, it moves nothing.
const FETCHING: u8 = 0;
const MOVING: u8 = 1;
const GIVEN_UP: u8 = 2;

impl Crew {
    /// Deals with every routine that is due at `at`, and answers with the first error. One that waits is due again the
    /// next time.
    pub(super) fn run_routines(self: &Arc<Self>, at: i64) -> Result<(), StoreError> {
        let due = self.store.due_routines(at)?;
        if due.is_empty() {
            return Ok(());
        }
        let records = self.store.agents(None, false)?;
        // One that fails holds up no other: it stays due, and would come first again at the next look.
        let mut answer = Ok(());
        for routine in due {
            let foreman = foreman_of(&records, &routine.worksite);
            let is = foreman.map_or(ForemanIs::Absent, |foreman| self.foreman_is(foreman));
            match (due_now(routine.is_archived, is), foreman) {
                (DueNow::Wait, _) => {}
                (DueNow::HandOver | DueNow::StartAndHandOver, Some(foreman)) => {
                    self.bring_and_hand_over(foreman.clone(), at);
                }
                (DueNow::Pass, _) | (_, None) => {
                    let passed = self.store.pass_routine(&routine, self.machine.zones(), at);
                    answer = answer.and(passed);
                }
            }
        }
        answer
    }

    /// Has the foreman's checkout brought up to date, and then hands over what is due for it. Nothing is noted before
    /// that, so a server that dies in between leaves the routines due.
    fn bring_and_hand_over(self: &Arc<Self>, foreman: AgentRecord, at: i64) {
        if !lock(&self.bringing).insert(foreman.id.clone()) {
            return;
        }
        let crew = Arc::clone(self);
        // On a thread of its own, since the remote and a start can take a while.
        thread::spawn(move || {
            crew.bring_up_to_date(&foreman);
            // What fails stays due for the next look.
            let _ = crew.hand_due(&foreman.worksite, at);
            lock(&crew.bringing).remove(&foreman.id);
        });
    }

    /// Returns once the checkout is current, or cannot be made so, or the remote has had its time. A checkout that is
    /// being moved then is waited for, and none is moved later.
    fn bring_up_to_date(self: &Arc<Self>, foreman: &AgentRecord) {
        let Person::Foreman { floor_id, .. } = &foreman.person else {
            return;
        };
        let (crew, record, floor) = (Arc::clone(self), foreman.clone(), floor_id.clone());
        let stage = Arc::new(AtomicU8::new(FETCHING));
        let theirs = Arc::clone(&stage);
        let (done, heard) = channel::<()>();
        thread::spawn(move || {
            // Dropped at the end, which is what the other side waits for.
            let _done = done;
            let may_move = || {
                let is = crew
                    .store
                    .agent(&record.id)
                    .map(|now| crew.foreman_is(&now));
                matches!(is, Ok(ForemanIs::Free | ForemanIs::Ended))
                    && theirs
                        .compare_exchange(FETCHING, MOVING, SeqCst, SeqCst)
                        .is_ok()
            };
            let first = Instant::now();
            for tries in 1.. {
                let refreshed = crew.refresh_checkout(&record, &floor, &may_move);
                if refreshed.is_ok() || theirs.load(SeqCst) != FETCHING {
                    break;
                }
                // The network may not be back yet after a sleep.
                let Some(pause) = ask_again_after(tries, first.elapsed()) else {
                    break;
                };
                thread::sleep(pause);
            }
        });
        let in_time = heard.recv_timeout(self.machine.refresh_limit());
        if in_time == Err(RecvTimeoutError::Timeout)
            && stage
                .compare_exchange(FETCHING, GIVEN_UP, SeqCst, SeqCst)
                .is_err()
        {
            let _ = heard.recv();
        }
    }

    /// Hands a worksite's foreman what is due for it, as it is by now, and starts it first where it has ended.
    fn hand_due(self: &Arc<Self>, worksite: &WorksiteKey, at: i64) -> Result<(), StoreError> {
        let records = self.store.agents(None, false)?;
        let Some(foreman) = foreman_of(&records, worksite) else {
            return Ok(());
        };
        let is = self.foreman_is(foreman);
        let mut due = self.store.due_routines(at)?;
        // What is to pass or to wait is left to the next look.
        due.retain(|routine| {
            let now = due_now(routine.is_archived, is);
            routine.worksite == *worksite
                && matches!(now, DueNow::HandOver | DueNow::StartAndHandOver)
        });
        // The messages go out once the start is under way and wait for the agent, so a start that fails is tried once
        // for each due time and not for ever. One is refused while something else happens to it. Then the next look
        // sees what came of that.
        if due.is_empty()
            || is == ForemanIs::Ended && self.reopen(&Caller::Human, &foreman.id).is_err()
        {
            return Ok(());
        }
        let mut answer = Ok(());
        for routine in due {
            let zones = self.machine.zones();
            let handed = self
                .store
                .hand_over_routine(&routine, &foreman.id, zones, at);
            answer = answer.and(handed.map(drop));
        }
        answer
    }

    fn foreman_is(&self, foreman: &AgentRecord) -> ForemanIs {
        if foreman.asked.is_some() {
            return ForemanIs::Busy;
        }
        match &foreman.run {
            Run::Closed { .. } => ForemanIs::Absent,
            Run::Stopped { .. } => ForemanIs::Stopped,
            // Hopper starts it by itself, and the routine waits for that. Started here, it would fall over more often.
            Run::Ended { .. } if foreman.comeback.is_some_and(|it| it.due_at.is_some()) => {
                ForemanIs::Busy
            }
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
}

fn foreman_of<'a>(records: &'a [AgentRecord], worksite: &WorksiteKey) -> Option<&'a AgentRecord> {
    records.iter().find(|record| {
        record.worksite == *worksite && matches!(record.person, Person::Foreman { .. })
    })
}
