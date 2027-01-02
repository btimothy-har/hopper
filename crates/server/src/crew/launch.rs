//! Starts an agent: its folder, its engine, its session and its terminal.

use super::{Crew, Held, lock, restart_due, words};
use crate::engines::{Runs, Work};
use crate::{now, random, secret};
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::fleet::terminal_name;
use hopper_domain::worksite::no_folder;
use hopper_domain::{AgentId, SessionId, TokenId, WorksiteKey, printable_line};
use hopper_engine::wire::{Key as SessionKey, Reference};
use hopper_engine::{EngineError, Launch, Role};
use hopper_host::terminals::Start;
use hopper_protocol::Person;
use hopper_store::{NewToken, Run, StoreError};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Whether a worksite's folder is there, in words that say what the person can do about it.
pub(super) fn check_folder(worksite: &WorksiteKey) -> Result<(), String> {
    let is_there = Path::new(worksite.as_str()).is_dir();
    is_there.then_some(()).ok_or_else(|| no_folder(worksite))
}

impl Crew {
    /// On a thread of its own, since a working copy can take minutes and nothing waits for it.
    pub(super) fn launch_soon(self: &Arc<Self>, agent: &AgentId) {
        let (crew, agent) = (Arc::clone(self), agent.clone());
        std::thread::spawn(move || {
            let mine = crew.locks_of(&agent);
            let held = mine.hold();
            if let Err(why) = crew.try_launch(&agent) {
                crew.not_started(&agent, held, &why);
            }
        });
    }

    /// Writes down why a start failed, and lets go of the agent. Whoever sees the end may restart it at once: nobody gets
    /// at the locks of an agent between the two.
    fn not_started(&self, agent: &AgentId, held: Held<'_>, why: &str) {
        let _nobody_asks = lock(&self.busy);
        // Also when the store fails now: the next start of the server finds an agent without a session.
        let at = now();
        let _ = self.store.agent_ended(
            agent,
            &printable_line(why),
            (ProgramEnd::NotStarted, at),
            at,
        );
        drop(held);
    }

    /// Keeps whether an agent's start waits for its set-up command, and tells open pages.
    fn set_setting_up(&self, agent: &AgentId, is: bool) {
        {
            let mut setting_up = lock(&self.setting_up);
            if is {
                setting_up.insert(agent.clone());
            } else {
                setting_up.remove(agent);
            }
        }
        // Without the word a page is behind until the next change, which is no reason to stop the start.
        let _ = self.store.agent_changed(agent, now());
    }

    /// Starts an agent that is to run. The caller holds it.
    fn try_launch(&self, agent: &AgentId) -> Result<(), String> {
        let store = |e: StoreError| words(&e);
        let record = self.store.agent(agent).map_err(store)?;
        if record.run != Run::Preparing || record.asked.is_some() {
            return Ok(());
        }
        // Only the engine that had its conversation can go on with it, whatever was set since.
        let last = self.store.last_talk(agent).map_err(store)?;
        let work = match &record.person {
            Person::Operator { .. } => Work::Operator,
            _ => Work::Foreman,
        };
        let engine = match &last {
            Some(last) => last.engine.clone(),
            None => self.machine.engine_for(&record.worksite, work),
        };
        let ready = self.machine.engine_afresh(&engine)?.check()?;
        let runs = match record.level {
            Some(level) => Runs::Job(level),
            None => Runs::Foreman,
        };
        // Read afresh at each start, so what the person set meanwhile counts from then on.
        let models = self.models(&record.worksite, (&engine, ready.engine.as_ref()), runs)?;
        let running = |is| self.set_setting_up(agent, is);
        let (role, cwd) = match &record.person {
            Person::Operator { job, .. } => {
                let copy = match record.copy {
                    Some(copy) => copy,
                    None => {
                        check_folder(&record.worksite)?;
                        let made = self
                            .machine
                            .make_copy(&record.worksite, &job.name, &running);
                        let (copy, found) = made?;
                        let kept = self.store.keep_copy(&job.id, &copy, found.as_ref(), now());
                        kept.map_err(|e| {
                            let gone = self.machine.remove_copy(&record.worksite, &copy);
                            format!("{}. {gone}", words(&e))
                        })?;
                        self.note_copy(&record.worksite, &job.id, &copy);
                        copy
                    }
                };
                let path = PathBuf::from(copy.path);
                (
                    Role::Operator,
                    copy.subfolder.map_or(path.clone(), |sub| path.join(sub)),
                )
            }
            Person::Foreman { floor_id, .. } => {
                check_folder(&record.worksite)?;
                let made = self
                    .machine
                    .floor_folder(&record.worksite, floor_id, &running)?;
                if let Some(found) = made.found {
                    let told = self.store.floor_started(agent, &found, now());
                    told.map_err(store)?;
                }
                if let Some(failed) = made.setup_failed {
                    let told = self.store.folder_not_set_up(agent, &failed, now());
                    told.map_err(store)?;
                }
                if made.setup_left_files {
                    let told = self.store.folder_holds_setup_files(agent, now());
                    told.map_err(store)?;
                }
                (Role::Foreman, made.path)
            }
            Person::Human | Person::Program => return Err("Only an agent can be started".into()),
        };
        if !cwd.is_dir() {
            return Err(format!("Its folder {} is not there", cwd.display()));
        }
        self.machine.wake()?;
        let files = self.machine.unpack(ready.engine.as_ref())?;
        let secret = secret();
        let session = SessionId::mint(random());
        let mut launch = Launch {
            session: session.clone(),
            role,
            cwd: cwd.clone(),
            files,
            resume: last.as_ref().map(|last| Reference(last.reference.clone())),
            server: self.address.clone(),
            key: SessionKey::new(secret.clone()),
            models,
        };
        let command = match ready.engine.command(&launch) {
            // Its conversation is gone. What it was told is still in Hopper, so it starts a new one.
            Err(EngineError::NoConversation) => {
                launch.resume = None;
                ready.engine.command(&launch)
            }
            other => other,
        }
        .map_err(|e| e.to_string())?;
        let program: Vec<String> = std::iter::once(command.program)
            .chain(command.args)
            .collect();
        let mut env: BTreeMap<String, String> = ready.env.into_iter().chain(command.env).collect();
        let job = match &record.person {
            Person::Operator { job, .. } => Some(job),
            _ => None,
        };
        let count = env.get("GIT_CONFIG_COUNT").map(String::as_str);
        let recording = self.recording(&record.worksite, job.map(|job| &job.id), &session, count);
        env.extend(recording);
        // Known to the store before it runs, so that no session is ever a stranger.
        let token = NewToken {
            id: TokenId::mint(random()),
            secret: &secret,
        };
        self.store
            .start_session(&session, agent, &engine, &token, now())
            .map_err(store)?;
        let name = terminal_name(&record.worksite, job.map(|job| job.name.as_str()));
        let mark = restart_due::mark(ready.engine.as_ref(), launch.role);
        let start = Start {
            name: &name,
            session: &session,
            program: &program,
            cwd: &cwd,
            env: &env,
            mark: &mark,
        };
        self.machine.start(&start).map_err(|e| {
            // It may have started without saying so.
            let _ = self.machine.end(&session);
            e.to_string()
        })
    }
}
