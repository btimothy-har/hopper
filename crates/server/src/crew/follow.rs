//! Follows the sessions: hears how they are, says who stopped, and keeps the Foremen's checkouts current.
//!
//! How an agent is comes from what holds the terminals. No clock here ends an agent or says that it failed.

use super::{Crew, Sight, lock, session_of, since, why_it_ended};
use crate::machine::Watching;
use crate::now;
use hopper_domain::blueprints::Stage;
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::fleet::{Looked, Standing, Trouble, has_lasted, look_due, waits_for_person};
use hopper_domain::reminders::Waiting;
use hopper_domain::tickets::TicketState;
use hopper_domain::{AgentId, Caller, FloorId, JobId, SessionId, printable_line};
use hopper_host::terminals::{End, News, Session, State};
use hopper_protocol::{JobRef, Person};
use hopper_store::{AgentRecord, Run, StoreError, TicketFilter};
use std::collections::HashMap;
use std::sync::{Arc, TryLockError};
use std::time::{Duration, Instant};
use tokio::sync::watch;

/// How often stopped operators and old checkouts are looked for.
const LOOK_AROUND: Duration = Duration::from_secs(5);
/// How often what holds the terminals is started again while it does not run.
const WAKE_AGAIN: Duration = Duration::from_secs(5);
/// What holds the terminals calls them lost while it is still stopping, which takes about a second.
pub(super) const STOPPING: Duration = if cfg!(test) {
    Duration::from_millis(200)
} else {
    Duration::from_secs(3)
};

impl Crew {
    /// Follows the sessions until `stopping`.
    pub fn follow(self: &Arc<Self>, stopping: &watch::Receiver<bool>) {
        let mut watching: Watching = self.machine.watch();
        let mut checked = Instant::now();
        // When the terminals' holder was last started, for as long as it is lost.
        let mut woken: Option<Instant> = None;
        let mut is_lost = false;
        while !*stopping.borrow() {
            if let Some(news) = watching(Duration::from_millis(500)) {
                match news {
                    News::Lost => (is_lost, woken) = (true, None),
                    News::All(_) => is_lost = false,
                    News::One(_) => {}
                }
                // A store that fails now is asked again with the next news.
                let _ = self.hear(news);
            }
            if is_lost && woken.is_none_or(|at| at.elapsed() >= WAKE_AGAIN) {
                woken = Some(Instant::now());
                self.wake_soon();
            }
            if checked.elapsed() >= LOOK_AROUND {
                checked = Instant::now();
                self.finish_asked();
                self.stop_inactive();
                let _ = self.note_foremen();
                let _ = self.bring_back(now());
                let _ = self.tell_of_stopped(now());
                let _ = self.remind_foremen(now());
                let _ = self.refresh_floors(now());
                let _ = self.run_routines(now());
            }
        }
    }

    /// Starts what holds the terminals for the agents that should run. Without such an agent it is left as it is: a
    /// person may have stopped it on purpose.
    fn wake_soon(self: &Arc<Self>) {
        let crew = Arc::clone(self);
        // On a thread of its own, since the person's shell and the start itself can take a while.
        std::thread::spawn(move || {
            let _held = match crew.waking.try_lock() {
                Ok(held) => held,
                Err(TryLockError::Poisoned(held)) => held.into_inner(),
                Err(TryLockError::WouldBlock) => return,
            };
            let records = crew.store.agents(None, false).unwrap_or_default();
            let needs =
                |record: &AgentRecord| session_of(record).is_some() || record.asked.is_some();
            if !records.iter().any(needs) {
                return;
            }
            let why = crew.machine.wake().err().map(|why| printable_line(&why));
            {
                let mut sight = lock(&crew.sight);
                match &mut *sight {
                    Sight::Lost(known) if *known != why => *known = why,
                    _ => return,
                }
            }
            let _ = crew.announce_all();
        });
    }

    /// Agents that were being started when the last server stopped.
    pub(super) fn settle_starts(&self) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            if record.run == Run::Preparing && record.asked.is_none() {
                let comes_back = record.comeback.is_some_and(|it| it.is_away);
                let why = match comes_back {
                    true => "The server stopped while it was being started",
                    false => "The server stopped while it was being started. Restart it",
                };
                let at = now();
                self.store
                    .agent_ended(&record.id, why, (ProgramEnd::NotStarted, at), at)?;
            }
        }
        Ok(())
    }

    pub(super) fn hear(self: &Arc<Self>, news: News) -> Result<(), StoreError> {
        match news {
            News::Lost => {
                *lock(&self.sight) = Sight::Lost(None);
                self.announce_all()
            }
            News::One(session) => {
                if let Sight::Clear(live) = &mut *lock(&self.sight) {
                    live.insert(session.id.clone(), session.clone());
                }
                let records = self.store.agents(None, false)?;
                let of_it = records.iter().find(|r| session_of(r) == Some(&session.id));
                match (of_it, &session.state) {
                    (Some(record), State::Gone(end)) => {
                        // Acting at once would start the agent in what is just stopping, and fail. If that is gone by
                        // then, the agent goes on with the next `All`.
                        let pause = if *end == End::Lost {
                            STOPPING
                        } else {
                            Duration::ZERO
                        };
                        self.look_after_soon(&record.id, session.id, pause);
                    }
                    (Some(record), state) => {
                        if *state == State::Working {
                            self.store.agent_works(&record.id)?;
                        }
                        self.store.agent_changed(&record.id, now())?;
                    }
                    (None, _) => {}
                }
                Ok(())
            }
            News::All(sessions) => {
                let live: HashMap<_, _> = sessions.into_iter().map(|s| (s.id.clone(), s)).collect();
                *lock(&self.sight) = Sight::Clear(live.clone());
                let records = self.store.agents(None, false)?;
                for record in &records {
                    if let Some(session) = session_of(record)
                        && live
                            .get(session)
                            .is_none_or(|s| matches!(s.state, State::Gone(_)))
                    {
                        self.look_after_soon(&record.id, session.clone(), Duration::ZERO);
                    }
                }
                self.end_strangers(&live, &records);
                self.finish_asked();
                self.stop_inactive();
                self.announce_all()
            }
        }
    }

    fn announce_all(&self) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            if session_of(&record).is_some() {
                self.store.agent_changed(&record.id, now())?;
            }
        }
        Ok(())
    }

    /// Ends programs that still run although the store ended their session, because the server stopped in between.
    fn end_strangers(&self, live: &HashMap<SessionId, Session>, records: &[AgentRecord]) {
        for session in live.values() {
            let wanted = records.iter().any(|r| session_of(r) == Some(&session.id));
            if !wanted
                && !matches!(session.state, State::Gone(_))
                && matches!(self.store.is_session_open(&session.id), Ok(false))
            {
                let _ = self.machine.end(&session.id);
            }
        }
    }

    fn look_after_soon(self: &Arc<Self>, agent: &AgentId, session: SessionId, pause: Duration) {
        let (crew, agent) = (Arc::clone(self), agent.clone());
        std::thread::spawn(move || {
            std::thread::sleep(pause);
            let mine = crew.locks_of(&agent);
            let _looking = mine.look.take();
            crew.look_after(&agent, &session);
        });
    }

    /// Deals with a session that seems to be gone. The caller holds the agent's `look`, and what was heard may be older
    /// than what the last one who held it did, so both sides are asked again.
    fn look_after(self: &Arc<Self>, agent: &AgentId, session: &SessionId) {
        let Ok(record) = self.store.agent(agent) else {
            return;
        };
        // One that is being stopped, restarted or closed is gone because of that, whoever finishes it.
        if session_of(&record) != Some(session) || record.asked.is_some() {
            return;
        }
        let Ok(there) = self.machine.list() else {
            return;
        };
        let seen = there.into_iter().find(|s| s.id == *session);
        let end = match seen.as_ref().map(|seen| &seen.state) {
            Some(State::Gone(end)) => *end,
            None => End::Lost,
            Some(_) => return,
        };
        let ending = match end {
            End::Exited(code) => ProgramEnd::Exited(code),
            End::Killed => ProgramEnd::Killed,
            End::Lost => ProgramEnd::Lost,
        };
        if end == End::Lost {
            // An engine can outlive what started it for a while, and two would go on in one conversation.
            let noted = lock(&self.runs_of).remove(session);
            let _ = match noted {
                Some(noted) => self.machine.end_noted(session, &noted),
                None => self.machine.end(session),
            };
            // The machine or what holds the terminals was restarted. The agent did nothing wrong, so it goes on. So does
            // a foreman, below: a signal can have hit what started its engine, and it is told.
            if matches!(record.person, Person::Operator { .. }) {
                if self.store.run_again(&Caller::Human, agent, now()).is_ok() {
                    self.launch_soon(agent);
                }
                return;
            }
        }
        // An engine that gives up says why there and nowhere else.
        let last = match end {
            End::Exited(0) | End::Lost => String::new(),
            End::Exited(_) | End::Killed => self.last_line(session),
        };
        let why = printable_line(&format!("{}{last}", why_it_ended(end)));
        let at = seen.as_ref().and_then(since).unwrap_or_else(now);
        // Also when the store fails now: the next news of all sessions has it looked after again.
        let _ = self.store.agent_ended(agent, &why, (ending, at), now());
        // The first try is due at once.
        let _ = self.try_again(agent, now());
    }

    /// Notes once what runs of each foreman, for when its terminal is lost.
    pub(super) fn note_foremen(&self) -> Result<(), StoreError> {
        let mut running = Vec::new();
        for record in self.store.agents(None, false)? {
            // Its engine is there once it has called.
            if let (
                Person::Foreman { .. },
                Run::Running {
                    session,
                    opened: true,
                    ..
                },
            ) = (&record.person, record.run)
            {
                running.push(session);
            }
        }
        lock(&self.runs_of).retain(|session, _| running.contains(session));
        for session in running {
            let is_new = !lock(&self.runs_of).contains_key(&session);
            // One that cannot be looked at now is looked at the next time.
            if is_new && let Ok(noted) = self.machine.note(&session) {
                lock(&self.runs_of).insert(session, noted);
            }
        }
        Ok(())
    }

    /// Starts each foreman again whose next try is due.
    pub(super) fn bring_back(self: &Arc<Self>, at: i64) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            let due = record.comeback.and_then(|it| it.due_at);
            if due.is_some_and(|due| due <= at) {
                self.try_again(&record.id, at)?;
            }
        }
        Ok(())
    }

    fn try_again(self: &Arc<Self>, agent: &AgentId, at: i64) -> Result<(), StoreError> {
        if self.store.try_again(agent, at)? {
            self.launch_soon(agent);
        }
        Ok(())
    }

    /// Tells each foreman of its operators that do not go on. One that ended was told of when it did.
    pub(super) fn tell_of_stopped(&self, at: i64) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            let Some(state) = self.lasting(&record, at) else {
                continue;
            };
            if state == State::Working {
                self.store.agent_works(&record.id)?;
            } else if let Some((trouble, line)) = self.trouble(&record, state)? {
                self.store
                    .operator_stopped(&record.id, trouble, &printable_line(&line), at)?;
            }
        }
        Ok(())
    }

    /// The state that a running operator has been in for long enough to say something about it.
    fn lasting(&self, record: &AgentRecord, at: i64) -> Option<State> {
        if record.asked.is_some() {
            return None;
        }
        let seen = lock(&self.sight).of(session_of(record)?).cloned()?;
        let is_operator = matches!(record.person, Person::Operator { .. });
        (is_operator && has_lasted(since(&seen), at)).then_some(seen.state)
    }

    /// What keeps a running operator from going on, with what its terminal says.
    fn trouble(
        &self,
        record: &AgentRecord,
        state: State,
    ) -> Result<Option<(Trouble, String)>, StoreError> {
        Ok(match state {
            State::Unknown | State::Gone(_) | State::Working => None,
            State::Blocked { line, .. } => Some((Trouble::Waits, line)),
            State::Error { line } => Some((Trouble::Failed, line)),
            State::Idle | State::Done => self
                .sits_idle(record)?
                .then(|| (Trouble::Idle, String::new())),
        })
    }

    /// Tells each foreman at rest again of what has waited for it for a while. It heard of each thing when that began.
    pub(super) fn remind_foremen(&self, at: i64) -> Result<(), StoreError> {
        let records = self.store.agents(None, false)?;
        lock(&self.reminders).retain(|agent, _| records.iter().any(|r| r.id == *agent));
        for foreman in &records {
            let (Person::Foreman { .. }, Some(session)) = (&foreman.person, session_of(foreman))
            else {
                continue;
            };
            let waiting = self.waits_for(foreman, &records, at)?;
            let said = {
                let mut reminders = lock(&self.reminders);
                let mine = reminders.entry(foreman.id.clone()).or_default();
                mine.update(waiting, at);
                // One in a turn may be about to deal with it.
                self.rests(session).and_then(|_| mine.due(at))
            };
            if let Some(said) = said {
                self.store.remind(&foreman.id, &said, at)?;
            }
        }
        Ok(())
    }

    /// What goes on only when this foreman does something.
    fn waits_for(
        &self,
        foreman: &AgentRecord,
        records: &[AgentRecord],
        at: i64,
    ) -> Result<Vec<Waiting>, StoreError> {
        let worksite = &foreman.worksite;
        // What the person stopped waits for them alone.
        let is_stopped = |of: &AgentId| {
            let mut stopped = records
                .iter()
                .filter(|r| matches!(r.run, Run::Stopped { .. }));
            stopped.any(|record| record.id == *of)
        };
        let mut found = Vec::new();
        for blueprint in self.store.blueprints(Some(worksite), None, false)? {
            if let (Stage::Held { hold, .. }, Person::Operator { agent_id, job, .. }) =
                (&blueprint.blueprint.stage, &blueprint.operator)
                && !is_stopped(agent_id)
            {
                found.push(Waiting::Held {
                    job: job.name.clone(),
                    hold: *hold,
                });
            }
        }
        for record in records.iter().filter(|record| record.worksite == *worksite) {
            let Person::Operator { job, .. } = &record.person else {
                continue;
            };
            let trouble = if record.asked.is_some() {
                None
            } else if matches!(record.run, Run::Ended { .. }) {
                self.has_work(record, &job.id)?.then_some(Trouble::Ended)
            } else if let Some(state) = self.lasting(record, at) {
                self.trouble(record, state)?.map(|(trouble, _)| trouble)
            } else {
                None
            };
            found.extend(trouble.map(|trouble| Waiting::Stopped {
                job: job.name.clone(),
                trouble,
            }));
        }
        Ok(found)
    }

    /// Whether an operator holds a ticket, or was given one that it has not claimed.
    fn has_work(&self, record: &AgentRecord, job: &JobId) -> Result<bool, StoreError> {
        if !record.holds.is_empty() {
            return Ok(true);
        }
        let filter = TicketFilter {
            worksite: Some(record.worksite.clone()),
            ..TicketFilter::default()
        };
        let open = self.store.tickets(&Caller::Human, &filter)?.tickets;
        let is_its = |to: &JobRef| to.id == *job;
        Ok(open
            .iter()
            .any(|ticket| ticket.assigned_to.as_ref().is_some_and(is_its)))
    }

    /// Since when an agent has been at rest. An engine is not while a subagent of its own runs.
    fn rests(&self, session: &SessionId) -> Option<Option<i64>> {
        let sight = lock(&self.sight);
        let seen = sight.of(session)?;
        matches!(seen.state, State::Idle | State::Done).then_some(since(seen))
    }

    /// Brings the checkouts of foremen up to date between their turns.
    pub(super) fn refresh_floors(self: &Arc<Self>, at: i64) -> Result<(), StoreError> {
        for record in self.store.agents(None, false)? {
            let (Person::Foreman { floor_id, .. }, Some(session)) =
                (&record.person, session_of(&record))
            else {
                continue;
            };
            if record.asked.is_some() {
                continue;
            }
            let Some(rests_since) = self.rests(session) else {
                continue;
            };
            {
                let mut looked = lock(&self.looked);
                let last = looked.get(&record.id).copied();
                if !look_due(last.map(|(last, _)| last), rests_since, at) {
                    continue;
                }
                let told = last.is_some_and(|(_, told)| told);
                looked.insert(record.id.clone(), (Looked { at, rests_since }, told));
            }
            let (crew, session, floor) = (Arc::clone(self), session.clone(), floor_id.clone());
            // On a thread of its own, since the remote may take its time.
            std::thread::spawn(move || {
                let still_rests = || crew.rests(&session) == Some(rests_since);
                // A remote that cannot be reached now is asked again the next time.
                let _ = crew.refresh_checkout(&record, &floor, &still_rests);
            });
        }
        Ok(())
    }

    /// Brings a foreman's checkout up to date and tells it, once, when it stays behind. One at a time for each foreman,
    /// since git would take what another one is half way through for a change of the foreman's.
    pub(super) fn refresh_checkout(
        &self,
        foreman: &AgentRecord,
        floor: &FloorId,
        may_move: &dyn Fn() -> bool,
    ) -> Result<(), String> {
        let mine = self.locks_of(&foreman.id);
        let _checkout = lock(&mine.checkout);
        let left = self
            .machine
            .refresh_floor_folder(&foreman.worksite, floor, may_move)?;
        let told = {
            let mut looked = lock(&self.looked);
            let never = Looked {
                at: 0,
                rests_since: None,
            };
            let (_, told) = looked.entry(foreman.id.clone()).or_insert((never, false));
            std::mem::replace(told, left.is_some())
        };
        if let Some(left) = left.filter(|_| !told) {
            let _ = self.store.folder_left_behind(&foreman.id, left, now());
        }
        Ok(())
    }

    /// Whether an operator at rest still has a ticket to work on, and waits for nothing that comes by itself.
    fn sits_idle(&self, record: &AgentRecord) -> Result<bool, StoreError> {
        let mut holds = record.holds.iter();
        let works = holds.any(|ticket| ticket.state == TicketState::Claimed);
        if !works || !matches!(record.run, Run::Running { opened: true, .. }) {
            return Ok(false);
        }
        let blueprints = self.store.blueprints(None, Some(&record.id), false)?;
        let waits = blueprints
            .iter()
            .any(|blueprint| blueprint.blueprint.stage != Stage::Working);
        Ok(waits_for_person(Standing::AtRest, works, waits))
    }

    /// The end of a sentence about why something ended.
    fn last_line(&self, session: &SessionId) -> String {
        let screen = self.machine.screen(session).unwrap_or_default();
        let last = screen.lines().rev().find(|line| !line.trim().is_empty());
        last.map_or(String::new(), |line| {
            let line: String = line.trim().chars().take(200).collect();
            format!(". The last line it showed: {line}")
        })
    }
}
