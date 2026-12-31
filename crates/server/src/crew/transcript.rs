//! What an engine wrote down of a conversation, a page at a time.

use super::Crew;
use crate::answer::ApiError;
use crate::now;
use hopper_domain::{AgentId, Caller, Refusal};
use hopper_engine::wire::Reference;
use hopper_engine::{EngineError, Entry, EntryKind, Position};
use hopper_protocol::{Blueprint, CheckAccount, Said, TranscriptEntry, TranscriptResponse};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;

impl Crew {
    pub fn transcript(
        &self,
        agent: &AgentId,
        from: Option<&str>,
    ) -> Result<TranscriptResponse, ApiError> {
        let empty = TranscriptResponse {
            entries: Vec::new(),
            next: String::new(),
            fresh: true,
        };
        self.store.agent(agent)?;
        let Some(last) = self.store.last_talk(agent)? else {
            return Ok(empty);
        };
        let mut hasher = DefaultHasher::new();
        last.reference.hash(&mut hasher);
        let name = format!("{:x}", hasher.finish());
        let known = from
            .and_then(|from| from.split_once('.'))
            .filter(|(which, _)| *which == name)
            .and_then(|(_, at)| at.parse().ok());
        let ready = self.machine.engine(&last.engine);
        let ready = ready.map_err(ApiError::unavailable)?;
        let from = Position(known.unwrap_or(0));
        let page = match ready.engine.transcript(&Reference(last.reference), from) {
            Ok(page) => page,
            // An engine may write nothing down before the first turn.
            Err(EngineError::NoConversation) => return Ok(empty),
            Err(e) => return Err(ApiError::unavailable(e.to_string())),
        };
        Ok(TranscriptResponse {
            entries: page.entries.into_iter().map(entry).collect(),
            next: format!("{name}.{}", page.next.0),
            fresh: known.is_none(),
        })
    }

    /// The file of the latest conversation of an agent, as its engine names it. None when it has had none, or the file
    /// is not there.
    pub(crate) fn conversation_file(&self, agent: &AgentId) -> Result<Option<PathBuf>, ApiError> {
        let Some(last) = self.store.last_talk(agent)? else {
            return Ok(None);
        };
        let ready = self.machine.engine(&last.engine);
        let ready = ready.map_err(ApiError::unavailable)?;
        match ready.engine.conversation_file(&Reference(last.reference)) {
            Ok(file) => Ok(Some(file)),
            Err(EngineError::NoConversation) => Ok(None),
            Err(e) => Err(ApiError::unavailable(e.to_string())),
        }
    }

    /// Whether an agent's conversation has the answer to this call. An engine writes down that it gave up on one, too,
    /// and may take a moment for either. Without a word of it, the agent does not have it.
    pub fn has_answer(&self, agent: &AgentId, wanted: &str) -> bool {
        for _ in 0..LOOKS {
            let newest = self.newest(agent).unwrap_or_default();
            let returned = newest.into_iter().rev().find_map(|entry| match entry.kind {
                EntryKind::Returned { call, failed, .. } if call == wanted => Some(!failed),
                _ => None,
            });
            if let Some(is_there) = returned {
                return is_there;
            }
            std::thread::sleep(self.waits.times.look);
        }
        false
    }

    /// The end of an agent's conversation, if it can be read.
    fn newest(&self, agent: &AgentId) -> Option<Vec<Entry>> {
        let last = self.store.last_talk(agent).ok()??;
        let ready = self.machine.engine(&last.engine).ok()?;
        ready.engine.newest(&Reference(last.reference)).ok()
    }

    /// What was done in one run of a check. Steps and the runs of a step are counted from 1.
    pub fn record_of_check(
        &self,
        who: &Caller,
        (blueprint, step, run): (i64, usize, usize),
        from: Option<&str>,
    ) -> Result<TranscriptResponse, ApiError> {
        let known = from.and_then(|from| from.parse().ok());
        let (name, _) = self.run_of_check(who, (blueprint, step, run))?;
        let page = self.records.read(&name, Position(known.unwrap_or(0)));
        let page = page.map_err(no_record)?;
        Ok(TranscriptResponse {
            entries: page.entries.into_iter().map(entry).collect(),
            next: page.next.0.to_string(),
            fresh: known.is_none(),
        })
    }

    /// What the time of one run of a check went on, by its record.
    pub fn account_of_check(
        &self,
        who: &Caller,
        run: (i64, usize, usize),
    ) -> Result<CheckAccount, ApiError> {
        let (name, ended_at) = self.run_of_check(who, run)?;
        let account = self.records.account(&name, ended_at).map_err(no_record)?;
        Ok(CheckAccount { account })
    }

    /// Every run of a check as an agent reads it: how long it took, or has taken.
    pub(crate) fn looks(&self, who: &Caller, blueprint: &Blueprint) -> Vec<Value> {
        let looks = blueprint.blueprint.looks(now()).into_iter();
        let steps = blueprint.blueprint.steps.iter();
        let runs = steps.flat_map(|step| &step.checks);
        let words = looks.zip(runs).map(|(look, run)| {
            let time = look.spent.words();
            let mut said = json!({"step": look.step, "look": look.look, "time": time});
            // What a checker did is not for the one whose work it checked.
            let name = match who {
                Caller::Foreman { .. } => run.record_name(blueprint.id),
                Caller::Operator { .. } | Caller::Human => None,
            };
            if let Some(name) = name
                && let Some(record) = self.records.find(&name)
            {
                said["record"] = json!(record);
                let account = |at| self.records.account(&name, at).ok();
                if let Some((account, ran)) = run.ended_at.and_then(account).zip(run.ran()) {
                    let longest = account.longest_calls(ran);
                    if !longest.is_empty() {
                        said["longest_calls"] = json!(longest);
                    }
                }
            }
            said
        });
        words.collect()
    }

    /// What the record of a run is called, and when the run ended. Before that it has no record.
    fn run_of_check(
        &self,
        who: &Caller,
        (blueprint, step, run): (i64, usize, usize),
    ) -> Result<(String, i64), ApiError> {
        let blueprint = self.store.blueprint(who, blueprint)?;
        let steps = &blueprint.blueprint.steps;
        let step = step.checked_sub(1).and_then(|at| steps.get(at));
        let check = step.and_then(|step| step.checks.get(run.checked_sub(1)?));
        let found =
            check.and_then(|check| Some((check.record_name(blueprint.id)?, check.ended_at?)));
        found.ok_or_else(|| no_record(EngineError::NoConversation))
    }
}

fn no_record(e: EngineError) -> ApiError {
    match e {
        EngineError::NoConversation => Refusal::not_found(NO_RECORD).into(),
        e => ApiError::internal(e.to_string()),
    }
}

/// How often a conversation is read for what an engine is about to write down.
const LOOKS: u32 = 8;

const NO_RECORD: &str = "There is no record of this check. It still runs, or the server ended while \
                         it ran, or its record was cleared away for its age, or it is from before \
                         records were kept.";

fn entry(entry: hopper_engine::Entry) -> TranscriptEntry {
    TranscriptEntry {
        at: entry.at,
        said: match entry.kind {
            EntryKind::Told { text } => Said::Told { text },
            EntryKind::Said { text } => Said::Said { text },
            EntryKind::Thought { text } => Said::Thought { text },
            EntryKind::Called {
                call,
                tool,
                arguments,
            } => Said::Called {
                call,
                tool,
                arguments,
            },
            EntryKind::Returned { call, text, failed } => Said::Returned { call, text, failed },
            EntryKind::Shortened { summary } => Said::Shortened { summary },
            EntryKind::Failed { text } => Said::Failed { text },
        },
    }
}
