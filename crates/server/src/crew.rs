//! Runs the agents: starts, stops, restarts and closes them. `launch` starts one, `asked` ends one, `follow` hears how
//! they are, `new_folder` takes them along when their worksite's folder changes, `routines` hands over what is due,
//! `shown` says how they are, and `transcript` reads what was said.
//!
//! The store says which agents there should be, the machine says which there are, and this brings the two together. One
//! thing at a time happens to an agent: whoever starts, ends or closes it holds its locks.

mod asked;
mod follow;
mod inactive;
mod launch;
mod new_folder;
mod restart_due;
mod routines;
mod shown;
mod transcript;

use crate::answer::ApiError;
use crate::engines::Runs;
use crate::machine::Machine;
use crate::records::Records;
use crate::waits::Waits;
use crate::{now, random};
use hopper_domain::asked::Wish;
use hopper_domain::fleet::{HandedOut, JobLevel, Looked};
use hopper_domain::reminders::Reminders;
use hopper_domain::tickets::HandIn;
use hopper_domain::{AgentId, Caller, FloorId, JobId, Refusal, SessionId, WorksiteKey};
use hopper_engine::{Engine, Models};
use hopper_host::terminals::{Carries, End, Key, Session, TerminalError};
use hopper_protocol::{Agent, AgentTerminal, EngineState, ModelsOffered, OpenJob};
use hopper_store::{AgentRecord, Run, Store, StoreError};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError};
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
    /// What Hopper's own try is finishing, for as long as that try holds `work`.
    again: Mutex<Option<Wish>>,
    /// Held by whoever brings a foreman's checkout up to date.
    checkout: Mutex<()>,
}

/// A lock that can be waited for with a limit.
#[derive(Default)]
struct Look {
    is_taken: Mutex<bool>,
    freed: Condvar,
}

/// Held by whoever looks. Dropping it lets the next one in.
struct Looking<'a>(&'a Look);

/// Takes back what `Locks::again` says, before `work` is let go of.
struct Again<'a>(&'a Mutex<Option<Wish>>);

impl Drop for Again<'_> {
    fn drop(&mut self) {
        *lock(self.0) = None;
    }
}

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
    /// The foremen whose due routines wait for their checkout.
    bringing: Mutex<HashSet<AgentId>>,
    /// What waits for each foreman. A server that starts again counts from its start.
    reminders: Mutex<HashMap<AgentId, Reminders>>,
    pub waits: Arc<Waits>,
    /// The agents with something asked for that nobody is at, since the last server died over it or the last try failed,
    /// with why it did.
    unfinished: Mutex<HashMap<AgentId, Option<String>>>,
    /// What ran of each foreman while its terminal was there. Once that is gone, nothing leads to it any more.
    runs_of: Mutex<HashMap<SessionId, String>>,
    /// What each session was started with, as far as it was asked.
    carries: Mutex<HashMap<SessionId, Carries>>,
    /// What this program would start a Foreman with, and an Operator.
    handed_out: OnceLock<[HandedOut; 2]>,
    /// Held by whoever adds a worksite or changes the folder of one.
    placing: Mutex<()>,
    /// The checks that this server has set about, by blueprint and number, so that none runs twice.
    begun: Mutex<HashSet<(i64, u32)>>,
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
            bringing: Mutex::default(),
            reminders: Mutex::new(HashMap::new()),
            waits,
            unfinished: Mutex::new(HashMap::new()),
            runs_of: Mutex::default(),
            carries: Mutex::default(),
            handed_out: OnceLock::new(),
            placing: Mutex::default(),
            begun: Mutex::default(),
        };
        crew.store.name_engine(&crew.machine.earlier_engine())?;
        crew.settle_starts()?;
        let mut left = crew.store.agents(None, false)?;
        left.retain(|record| record.asked.is_some());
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

    /// Whether nobody here has set about this check yet.
    pub(crate) fn is_first_for(&self, blueprint: i64, check: u32) -> bool {
        lock(&self.begun).insert((blueprint, check))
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
        self.alone_as(agent, false, work)
    }

    /// `alone`, where `is_again` says that this is Hopper's own try to finish what was asked for.
    fn alone_as<T>(
        &self,
        agent: &AgentId,
        is_again: bool,
        work: impl FnOnce() -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let mine = self.locks_of(agent);
        let held = match mine.work.try_lock() {
            Ok(held) => held,
            Err(TryLockError::Poisoned(held)) => held.into_inner(),
            Err(TryLockError::WouldBlock) => {
                let again = *lock(&mine.again);
                let message = again.map_or_else(
                    || {
                        "that agent is just being started, stopped or closed: try again shortly"
                            .to_owned()
                    },
                    Wish::trying_again,
                );
                return Err(Refusal::conflict(message).into());
            }
        };
        // Read with the agent to itself, so that no press changes it in between.
        let _again = if is_again {
            *lock(&mine.again) = self.store.agent(agent)?.asked.map(|asked| asked.wish);
            Some(Again(&mine.again))
        } else {
            None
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
        launch::check_folder(worksite).map_err(Refusal::conflict)?;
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

    /// Refuses once when closing a job would cut its work off, so that its operator can wrap up first. The same words
    /// are not said twice: whoever asks again wants it closed as it is.
    pub fn check_wrapped_up(&self, operator: &AgentId) -> Result<(), ApiError> {
        let record = self.store.agent(operator)?;
        // It is too late for that, and asking again only goes on with it.
        if record
            .asked
            .as_ref()
            .is_some_and(|asked| asked.wish == Wish::Close)
        {
            return Ok(());
        }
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
}

#[cfg(test)]
#[path = "crew_tests.rs"]
mod tests;
