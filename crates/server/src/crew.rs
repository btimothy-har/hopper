//! Runs the agents: starts, stops, restarts and closes them. `launch` starts one, `follow` hears how they are, `shown`
//! says it, and `transcript` reads what was said.
//!
//! The store says which agents there should be, the machine says which there are, and this brings the two together. One
//! thing at a time happens to an agent: whoever starts, ends or closes it holds its locks.

mod follow;
mod launch;
mod shown;
mod transcript;

use crate::answer::ApiError;
use crate::engines::Runs;
use crate::machine::Machine;
use crate::records::Records;
use crate::waits::Waits;
use crate::{now, random};
use hopper_domain::fleet::{JobLevel, Looked};
use hopper_domain::reminders::Reminders;
use hopper_domain::tickets::HandIn;
use hopper_domain::{
    AgentId, Caller, FloorId, JobId, Refusal, SessionId, WorksiteKey, printable_line,
};
use hopper_engine::{Engine, Models};
use hopper_host::terminals::{End, Key, Session, State, TerminalError};
use hopper_protocol::{Agent, AgentTerminal, EngineState, ModelsOffered, OpenJob, Person};
use hopper_store::{AgentRecord, Run, Store, StoreError};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::Duration;

/// How the sessions are, as the machine told it last.
enum Sight {
    Clear(HashMap<SessionId, Session>),
    /// Nobody can tell. The words say why, once that is known.
    Lost(Option<String>),
}

impl Sight {
    fn of(&self, session: &SessionId) -> Option<&Session> {
        match self {
            Self::Clear(live) => live.get(session),
            Self::Lost(_) => None,
        }
    }
}

/// The locks of one agent. Whoever starts or closes it holds both, `work` first. Whoever only looks whether its session
/// is gone holds `look`: others wait for that, and are told that it is being started or closed only while there is work.
#[derive(Default)]
struct Locks {
    work: Mutex<()>,
    look: Look,
}

/// A lock that can be waited for with a limit.
#[derive(Default)]
struct Look {
    is_taken: Mutex<bool>,
    freed: Condvar,
}

/// Held by whoever looks. Dropping it lets the next one in.
struct Looking<'a>(&'a Look);

/// Held by whoever starts or closes an agent.
struct Held<'a> {
    _look: Looking<'a>,
    _work: MutexGuard<'a, ()>,
}

impl Look {
    fn take(&self) -> Looking<'_> {
        let is_taken = lock(&self.is_taken);
        let free = self.freed.wait_while(is_taken, |is_taken| *is_taken);
        *free.unwrap_or_else(PoisonError::into_inner) = true;
        Looking(self)
    }

    /// Nothing when it is still taken after `limit`.
    fn take_within(&self, limit: Duration) -> Option<Looking<'_>> {
        let is_taken = lock(&self.is_taken);
        let waited = self
            .freed
            .wait_timeout_while(is_taken, limit, |is_taken| *is_taken);
        let (mut is_taken, _) = waited.unwrap_or_else(PoisonError::into_inner);
        if *is_taken {
            return None;
        }
        *is_taken = true;
        Some(Looking(self))
    }
}

impl Drop for Looking<'_> {
    fn drop(&mut self) {
        *lock(&self.0.is_taken) = false;
        self.0.freed.notify_all();
    }
}

impl Locks {
    /// Waits until nothing else happens to the agent.
    fn hold(&self) -> Held<'_> {
        let work = lock(&self.work);
        Held {
            _look: self.look.take(),
            _work: work,
        }
    }
}

pub(crate) struct Crew {
    pub(crate) store: Arc<Store>,
    pub(crate) machine: Arc<dyn Machine>,
    /// What the checkers did.
    pub(crate) records: Arc<Records>,
    /// Where the sessions reach this server.
    address: String,
    sight: Mutex<Sight>,
    /// Held by whoever starts what holds the terminals, so that it is tried once at a time.
    waking: Mutex<()>,
    busy: Mutex<HashMap<AgentId, Arc<Locks>>>,
    /// The agents whose start waits for a set-up command right now. Nothing of a command outlasts the server.
    setting_up: Mutex<HashSet<AgentId>>,
    /// What each foreman was told that a job leaves behind, so that it hears of that once.
    left_open: Mutex<HashMap<AgentId, String>>,
    /// When each foreman's checkout was last looked at, and whether it was told that it stays behind.
    looked: Mutex<HashMap<AgentId, (Looked, bool)>>,
    /// What waits for each foreman. A server that starts again counts from its start.
    reminders: Mutex<HashMap<AgentId, Reminders>>,
    pub waits: Arc<Waits>,
    /// The agents whose Stop the last server did not finish, with why the last try to do so failed.
    unfinished: Mutex<HashMap<AgentId, Option<String>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn session_of(record: &AgentRecord) -> Option<&SessionId> {
    match &record.run {
        Run::Running { session, .. } => Some(session),
        Run::Preparing | Run::Ended { .. } | Run::Stopped { .. } | Run::Closed { .. } => None,
    }
}

/// The session that the person asked to stop, with what was noted of it, when that is not finished.
fn stopping(record: &AgentRecord) -> Option<(&SessionId, &str)> {
    match &record.run {
        Run::Running {
            session,
            stopping: Some(noted),
            ..
        } => Some((session, noted)),
        _ => None,
    }
}

/// Since when a session has been in its state, where that is known.
fn since(seen: &Session) -> Option<i64> {
    seen.since_ms.and_then(|ms| i64::try_from(ms).ok())
}

fn words(error: &StoreError) -> String {
    match error {
        StoreError::Refused(refusal) => refusal.message.clone(),
        StoreError::Broken(_) => "Hopper's store failed".to_owned(),
    }
}

impl From<TerminalError> for ApiError {
    fn from(error: TerminalError) -> Self {
        let message = error.to_string();
        match error {
            TerminalError::NoSuchSession
            | TerminalError::AlreadyStarted
            | TerminalError::HasEnded
            | TerminalError::CannotStart(_) => Refusal::conflict(message).into(),
            TerminalError::NoCore
            | TerminalError::CoreUnreachable(_)
            | TerminalError::NoAnswer
            | TerminalError::NoProgram
            | TerminalError::Refused(_)
            | TerminalError::NotSeenToTheEnd(_)
            | TerminalError::Unintelligible(_) => Self::unavailable(message),
        }
    }
}

fn why_it_ended(end: End) -> String {
    match end {
        End::Exited(0) => "Its program ended by itself".to_owned(),
        End::Exited(code) => format!("Its program ended by itself with exit code {code}"),
        End::Killed => "Its program was ended by something other than Hopper".to_owned(),
        End::Lost => "Its terminal was lost".to_owned(),
    }
}

impl Crew {
    /// Starts that the last server did not finish are settled here, before anyone can ask for a new one. So are checks.
    /// A store that fails now ends the start: nobody would run those checks later.
    pub fn new(
        store: Arc<Store>,
        machine: Arc<dyn Machine>,
        address: String,
        records: Records,
    ) -> Result<Arc<Self>, StoreError> {
        let waits = Arc::new(Waits::new(machine.answer_times()));
        let crew = Self {
            store,
            machine,
            records: Arc::new(records),
            address,
            sight: Mutex::new(Sight::Lost(None)),
            waking: Mutex::new(()),
            busy: Mutex::new(HashMap::new()),
            setting_up: Mutex::new(HashSet::new()),
            left_open: Mutex::new(HashMap::new()),
            looked: Mutex::new(HashMap::new()),
            reminders: Mutex::new(HashMap::new()),
            waits,
            unfinished: Mutex::new(HashMap::new()),
        };
        // The first engine is the one there was before a session had a name for it.
        crew.store.name_engine(&crew.machine.first_engine())?;
        crew.settle_starts()?;
        let mut left = crew.store.agents(None, false)?;
        left.retain(|record| stopping(record).is_some());
        *lock(&crew.unfinished) = left.into_iter().map(|record| (record.id, None)).collect();
        let crew = Arc::new(crew);
        crew.resume_checks()?;
        Ok(crew)
    }

    /// Whether each engine can work now, asked of all of them at once.
    pub fn engines(&self) -> Vec<EngineState> {
        let look = |name: String| {
            let ready = self.machine.engine(&name);
            let installed = match &ready {
                Ok(ready) => ready.engine.installed().map_err(|e| e.to_string()),
                Err(why) => Err(why.clone()),
            };
            let offers = ready.ok().map(|ready| {
                let can = ready.engine.can();
                // One that cannot work has said why already.
                let models = match installed {
                    Ok(_) => ready.engine.models().map_err(|why| why.to_string()),
                    Err(_) => Ok(Vec::new()),
                };
                ModelsOffered {
                    models_problem: models.as_ref().err().cloned(),
                    models: models.unwrap_or_default(),
                    efforts: can.efforts.iter().map(|&word| word.to_owned()).collect(),
                    subagent_model: can.subagent_model,
                    subagent_effort: can.subagent_effort,
                }
            });
            EngineState {
                name,
                version: installed.clone().ok(),
                problem: installed.err(),
                offers,
            }
        };
        thread::scope(|scope| {
            let asked = self.machine.engines().into_iter();
            let asked: Vec<_> = asked.map(|name| scope.spawn(move || look(name))).collect();
            let answers = asked.into_iter().map(|one| one.join().expect("no panic"));
            answers.collect()
        })
    }

    /// What an agent and its subagents are to work with. The error is for the person, who may have written the file.
    pub(crate) fn models(
        &self,
        worksite: &WorksiteKey,
        (name, engine): (&str, &dyn Engine),
        runs: Runs,
    ) -> Result<Models, String> {
        let known = engine.can().efforts;
        let look = |runs| {
            let set = self.machine.model_for(worksite, name, runs);
            match &set.effort {
                Some(effort) if !known.contains(&effort.as_str()) => Err(format!(
                    "The settings name an effort that {name} does not have. Choose one of {}",
                    known.join(", ")
                )),
                _ => Ok(set),
            }
        };
        Ok(Models {
            own: look(runs)?,
            subagents: look(Runs::Subagents)?,
        })
    }

    fn locks_of(&self, agent: &AgentId) -> Arc<Locks> {
        Arc::clone(lock(&self.busy).entry(agent.clone()).or_default())
    }

    /// Runs `work` alone on an agent. Refuses when it is being started, stopped or closed, or looked at for too long.
    fn alone<T>(
        &self,
        agent: &AgentId,
        work: impl FnOnce() -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let mine = self.locks_of(agent);
        let held = match mine.work.try_lock() {
            Ok(held) => held,
            Err(TryLockError::Poisoned(held)) => held.into_inner(),
            Err(TryLockError::WouldBlock) => {
                let message =
                    "that agent is just being started, stopped or closed: try again shortly";
                return Err(Refusal::conflict(message).into());
            }
        };
        // Going on beside a look is not safe: one that ends late could write down the end of what was just started.
        let Some(look) = mine.look.take_within(self.machine.look_limit()) else {
            return Err(ApiError::unavailable(
                "nothing was changed: the terminals take too long to say whether that agent still runs. Try again in \
                 a minute",
            ));
        };
        let _held = Held {
            _look: look,
            _work: held,
        };
        work()
    }

    pub fn open_floor(
        self: &Arc<Self>,
        who: &Caller,
        worksite: &WorksiteKey,
    ) -> Result<Agent, ApiError> {
        let ids = (&FloorId::mint(random()), &AgentId::mint(random()));
        let (record, is_new) = self.store.open_floor(who, worksite, ids, now())?;
        if is_new {
            self.launch_soon(&record.id);
        }
        Ok(self.view(record))
    }

    pub fn open_job(self: &Arc<Self>, who: &Caller, wanted: &OpenJob) -> Result<Agent, ApiError> {
        let ids = (&JobId::mint(random()), &AgentId::mint(random()));
        let level = wanted.level.unwrap_or(JobLevel::Default);
        let record =
            self.store
                .open_job(who, &wanted.worksite, (&wanted.name, level), ids, now())?;
        self.launch_soon(&record.id);
        Ok(self.view(record))
    }

    /// Presses a key in an agent's terminal.
    pub fn press(&self, agent: &AgentId, key: Key) -> Result<(), ApiError> {
        let record = self.store.agent(agent)?;
        let Some(session) = session_of(&record) else {
            return Err(Refusal::conflict("that agent does not run: restart it first").into());
        };
        Ok(self.machine.press(session, key)?)
    }

    /// Where a program on this machine finds its terminal.
    pub fn terminal(&self, agent: &AgentId) -> Result<AgentTerminal, ApiError> {
        let record = self.store.agent(agent)?;
        Ok(AgentTerminal {
            session: session_of(&record).cloned(),
            agent: self.view(record),
            socket: self.machine.socket().display().to_string(),
        })
    }

    /// How a job of this worksite hands its work in.
    pub fn hand_in(&self, worksite: &WorksiteKey) -> Result<HandIn, ApiError> {
        let has_remote = self.machine.has_remote(worksite);
        Ok(match has_remote.map_err(ApiError::unavailable)? {
            true => HandIn::PullRequest,
            false => HandIn::Commit,
        })
    }

    /// What its terminal shows, also after its program ended.
    pub fn screen(&self, agent: &AgentId) -> Result<String, ApiError> {
        self.store.agent(agent)?;
        match self.store.last_session(agent)? {
            Some(session) => Ok(self.machine.screen(&session)?),
            None => Err(Refusal::conflict("that agent has no terminal yet").into()),
        }
    }

    fn end_last(&self, agent: &AgentId) -> Result<(), ApiError> {
        match self.store.last_session(agent)? {
            Some(session) => {
                self.machine.wake().map_err(ApiError::unavailable)?;
                Ok(self.machine.end(&session)?)
            }
            None => Ok(()),
        }
    }

    fn run_again(&self, who: &Caller, agent: &AgentId) -> Result<AgentRecord, ApiError> {
        // The store refuses a closed one.
        if !matches!(self.store.agent(agent)?.run, Run::Closed { .. }) {
            self.end_last(agent)?;
        }
        Ok(self.store.run_again(who, agent, now())?)
    }

    pub fn restart(self: &Arc<Self>, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        let record = self.alone(agent, || self.run_again(who, agent))?;
        self.launch_soon(agent);
        Ok(self.view(record))
    }

    /// Ends an agent's program with all that it started, and leaves it so until somebody starts it again. It keeps its
    /// conversation, its tickets and its working copy.
    ///
    /// The store hears of it before anything is ended. A server that dies in between leaves the rest to the next one,
    /// in [`Self::finish_stops`].
    pub fn stop(&self, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        let record = self.alone(agent, || {
            let record = self.store.agent(agent)?;
            let Some(session) = session_of(&record) else {
                return Err(Refusal::conflict("that agent does not run").into());
            };
            self.machine.wake().map_err(ApiError::unavailable)?;
            let left_over = stopping(&record).map(|(_, noted)| noted.to_owned());
            let is_new = left_over.is_none();
            let noted = match left_over {
                Some(noted) => noted,
                None => self.machine.note(session)?,
            };
            if is_new {
                self.store.stop_asked(who, agent, &noted)?;
            }
            let ended = self.machine.end_noted(session, &noted);
            // The program can be gone although not all went well. It is stopped then, and never one that ended by itself.
            // What another server left stays with its note until all of it is gone, since that is tried again.
            if ended.is_ok() || (is_new && !self.may_run(session)) {
                self.store.stop_agent(who, agent, now())?;
            } else if is_new {
                self.store.stop_failed(agent)?;
            }
            ended?;
            Ok(self.store.agent(agent)?)
        })?;
        Ok(self.view(record))
    }

    /// Goes on with each Stop that the last server did not finish, until all of it is done.
    fn finish_stops(self: &Arc<Self>) {
        let left: Vec<_> = lock(&self.unfinished).keys().cloned().collect();
        for agent in left {
            let crew = Arc::clone(self);
            // On a thread of its own, since it can take seconds.
            thread::spawn(move || {
                // Refused while something else happens to the agent. Then the next look sees what came of that.
                let _ = crew.alone(&agent, || crew.finish_stop(&agent));
            });
        }
    }

    fn finish_stop(&self, agent: &AgentId) -> Result<(), ApiError> {
        let record = self.store.agent(agent)?;
        // Without one, the person did something else with the agent since.
        if let Some((session, noted)) = stopping(&record) {
            let woken = self.machine.wake();
            let ended = woken.and_then(|()| {
                let ended = self.machine.end_noted(session, noted);
                ended.map_err(|error| error.to_string())
            });
            if let Err(why) = ended {
                let why = Some(printable_line(&why));
                let before = lock(&self.unfinished).insert(agent.clone(), why.clone());
                if before != Some(why) {
                    self.store.agent_changed(agent, now())?;
                }
                return Ok(());
            }
            self.store.stop_agent(&Caller::Human, agent, now())?;
        }
        lock(&self.unfinished).remove(agent);
        Ok(())
    }

    /// Whether a session's program runs, or nobody can tell.
    fn may_run(&self, session: &SessionId) -> bool {
        let Ok(all) = self.machine.list() else {
            return true;
        };
        let its = all.iter().find(|one| one.id == *session);
        its.is_some_and(|one| !matches!(one.state, State::Gone(_)))
    }

    /// Starts an agent again whose program ended. One that still runs is reached with a post, and keeps its turn.
    pub fn reopen(self: &Arc<Self>, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        let record = self.alone(agent, || {
            if matches!(
                self.store.agent(agent)?.run,
                Run::Preparing | Run::Running { .. }
            ) {
                return Err(Refusal::conflict(
                    "that Operator still runs: write to it in its ticket. If it hangs, close the Job and assign the \
                     ticket to another one",
                )
                .into());
            }
            self.run_again(who, agent)
        })?;
        self.launch_soon(agent);
        Ok(self.view(record))
    }

    /// Refuses once when closing a job would cut its work off, so that its operator can wrap up first. The same words
    /// are not said twice: whoever asks again wants it closed as it is.
    pub fn check_wrapped_up(&self, operator: &AgentId) -> Result<(), ApiError> {
        let record = self.store.agent(operator)?;
        let mut open: Vec<String> = Vec::new();
        for ticket in &record.holds {
            open.push(format!("it holds ticket {}", ticket.number));
        }
        if !self
            .store
            .blueprints(None, Some(operator), false)?
            .is_empty()
        {
            open.push("its blueprint is not finished".to_owned());
        }
        // What git cannot say now, closing looks at again and keeps.
        let files = record.copy.as_ref().and_then(|copy| {
            let now = self.machine.tree(copy).ok()?;
            self.machine.changed(copy, "HEAD", &now).ok()
        });
        if let Some(files) = files.filter(|files| !files.is_empty()) {
            open.push(format!("{} of its files are not committed", files.len()));
        }
        if open.is_empty() {
            return Ok(());
        }
        let open = open.join(", ");
        let told = lock(&self.left_open).insert(operator.clone(), open.clone());
        if told.as_ref() == Some(&open) {
            return Ok(());
        }
        Err(Refusal::conflict(format!(
            "not closed yet: {open}. Have its Operator commit and say in the ticket where it stands. Call close_job \
             again to close it as it is"
        ))
        .into())
    }

    pub fn close(&self, who: &Caller, agent: &AgentId) -> Result<Agent, ApiError> {
        let record = self.alone(agent, || {
            let record = self.store.agent(agent)?;
            if matches!(record.run, Run::Closed { .. }) {
                return Ok(record);
            }
            self.store.check_may_close(who, agent)?;
            self.end_last(agent)?;
            let note = match (&record.person, &record.copy) {
                (Person::Foreman { floor_id, .. }, _) => {
                    self.close_floor_folder(&record.worksite, floor_id)
                }
                (Person::Operator { job, .. }, Some(copy)) => {
                    Some(self.close_copy(&record.worksite, &job.id, copy))
                }
                _ => None,
            };
            Ok(self.store.close_agent(who, agent, note.as_deref(), now())?)
        })?;
        Ok(self.view(record))
    }
}

#[cfg(test)]
#[path = "crew_tests.rs"]
mod tests;
