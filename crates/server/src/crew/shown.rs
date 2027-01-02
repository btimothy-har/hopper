//! How agents look from outside: to the person, and to the Foreman of a job.

use super::{Crew, Sight, lock, session_of, since};
use crate::answer::ApiError;
use hopper_domain::blueprints::Stage;
use hopper_domain::comeback::starting_line;
use hopper_domain::fleet::{SETTING_UP_LINE, Standing, Status, waits_for_person};
use hopper_domain::{AgentId, WorksiteKey, printable_line};
use hopper_engine::Role;
use hopper_host::terminals::{State, Wait};
use hopper_protocol::{Agent, AgentState, Copy, Person, TryAgain, WaitingResponse, WaitsFor};
use hopper_store::{AgentRecord, Run};

fn state(state: State) -> AgentState {
    match state {
        State::Unknown | State::Gone(_) => AgentState::Unknown,
        State::Idle => AgentState::Idle,
        State::Working => AgentState::Working,
        State::Done => AgentState::Done,
        State::Blocked { on, line } => AgentState::Blocked {
            on: match on {
                Wait::Permission => WaitsFor::Permission,
                Wait::Question => WaitsFor::Question,
                Wait::SignIn => WaitsFor::SignIn,
                Wait::Unsaid => WaitsFor::Unsaid,
            },
            line: printable_line(&line),
        },
        State::Error { line } => AgentState::Failed {
            line: printable_line(&line),
        },
    }
}

impl Crew {
    pub(super) fn view(&self, record: AgentRecord) -> Agent {
        let role = match record.person {
            Person::Operator { .. } => Role::Operator,
            _ => Role::Foreman,
        };
        // Before the lock, since the first look at a session asks the system.
        let outdated = session_of(&record).is_some_and(|session| self.is_outdated(session, role));
        let sight = lock(&self.sight);
        let seen = session_of(&record).and_then(|session| sight.of(session));
        let known_since = seen.and_then(since);
        let doing = match (seen, &*sight) {
            (Some(seen), _) => state(seen.state.clone()),
            // It goes on by itself once there are terminals again. Until then the person has to know.
            (None, Sight::Lost(Some(why))) => AgentState::Failed { line: why.clone() },
            (None, _) => AgentState::Unknown,
        };
        let unfinished = lock(&self.unfinished).get(&record.id).cloned();
        let unfinished = record.asked.as_ref().zip(unfinished);
        let (state, since) = match record.run {
            // Neither what its terminal said last nor what was asked for is true yet.
            _ if let Some((asked, why)) = unfinished => {
                let state = why.map_or(AgentState::Unknown, |why| AgentState::Failed {
                    line: asked.wish.unfinished(&why),
                });
                (state, None)
            }
            Run::Preparing => {
                let is_setting_up = lock(&self.setting_up).contains(&record.id);
                let tries = record.comeback.map_or(0, |it| it.tries);
                let line = match is_setting_up {
                    true => Some(SETTING_UP_LINE.to_owned()),
                    false => (tries > 0).then(|| starting_line(tries)),
                };
                (AgentState::Starting { line }, None)
            }
            // A question at the first start would otherwise look like a slow one.
            Run::Running {
                opened: false,
                started_at,
                ..
            } if !matches!(
                doing,
                AgentState::Blocked { .. } | AgentState::Failed { .. }
            ) =>
            {
                (AgentState::Starting { line: None }, Some(started_at))
            }
            Run::Running { .. } => (doing, known_since),
            Run::Ended { why, at } => {
                let again = record.comeback.and_then(|it| {
                    let (tries, at) = (it.tries, it.due_at?);
                    Some(TryAgain { tries, at })
                });
                (AgentState::Ended { why, again }, Some(at))
            }
            Run::Stopped { at } => (AgentState::Stopped, Some(at)),
            Run::Closed { note, at } => (AgentState::Closed { note }, Some(at)),
        };
        Agent {
            person: record.person,
            worksite: record.worksite,
            conversation_id: record.conversation_id,
            state,
            since,
            holds: record.holds,
            copy: record.copy.map(|copy| Copy {
                path: copy.path,
                branch: copy.branch,
            }),
            level: record.level,
            checking: record.checking,
            outdated,
        }
    }

    pub fn agents(
        &self,
        worksite: Option<&WorksiteKey>,
        closed: bool,
    ) -> Result<Vec<Agent>, ApiError> {
        let mut found = self.store.agents(worksite, closed)?;
        // One that is asked for by name is shown, for whoever follows an old link.
        if worksite.is_none() {
            let inactive = self.inactive()?;
            found.retain(|record| !inactive.contains(&record.worksite));
        }
        Ok(found.into_iter().map(|record| self.view(record)).collect())
    }

    /// The open jobs of a worksite, and how each is.
    pub fn jobs(&self, worksite: &WorksiteKey) -> Result<Vec<(Agent, Status)>, ApiError> {
        let mut found = self.store.agents(Some(worksite), false)?;
        found.retain(|record| matches!(record.person, Person::Operator { .. }));
        let jobs = found.into_iter().map(|record| {
            let status = self.status(&record);
            (self.view(record), status)
        });
        Ok(jobs.collect())
    }

    fn status(&self, record: &AgentRecord) -> Status {
        if record.asked.is_some() && lock(&self.unfinished).contains_key(&record.id) {
            return Status::Unseen;
        }
        let (session, opened) = match &record.run {
            Run::Preparing => return Status::Starting,
            Run::Ended { .. } | Run::Closed { .. } => return Status::Ended,
            Run::Stopped { .. } => return Status::Stopped,
            Run::Running {
                session, opened, ..
            } => (session, *opened),
        };
        match (&*lock(&self.sight), opened) {
            (Sight::Lost(_), _) => Status::Unseen,
            (Sight::Clear(live), opened) => match live.get(session).map(|seen| &seen.state) {
                Some(State::Blocked { .. }) => Status::Blocked,
                Some(State::Error { .. }) => Status::Error,
                _ if !opened => Status::Starting,
                Some(State::Working) => Status::Working,
                Some(State::Idle | State::Done) => Status::Idle,
                Some(State::Unknown | State::Gone(_)) | None => Status::Unseen,
            },
        }
    }

    /// What waits for the person, in every worksite.
    pub fn waiting(&self) -> Result<WaitingResponse, ApiError> {
        let mut blueprints = self.store.blueprints(None, None, false)?;
        blueprints.retain(|blueprint| !matches!(blueprint.blueprint.stage, Stage::Working));
        let mut agents = self.agents(None, false)?;
        agents.retain(|agent| {
            let standing = match agent.state {
                AgentState::Starting { .. } | AgentState::Working | AgentState::Unknown => {
                    Standing::Busy
                }
                AgentState::Idle | AgentState::Done | AgentState::Closed { .. } => Standing::AtRest,
                AgentState::Stopped => Standing::Stopped,
                AgentState::Blocked { .. }
                | AgentState::Failed { .. }
                | AgentState::Ended { .. } => Standing::Stuck,
            };
            let blueprint_waits = blueprints
                .iter()
                .any(|blueprint| blueprint.operator == agent.person);
            waits_for_person(standing, !agent.holds.is_empty(), blueprint_waits)
        });
        blueprints.retain(|blueprint| matches!(blueprint.blueprint.stage, Stage::Held { .. }));
        blueprints.reverse();
        Ok(WaitingResponse { blueprints, agents })
    }

    pub fn agent(&self, agent: &AgentId) -> Result<Agent, ApiError> {
        Ok(self.view(self.store.agent(agent)?))
    }
}
