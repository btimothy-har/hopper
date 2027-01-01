//! The engines that this Hopper has, and which of them does what.

use crate::Settings;
use crate::answer::ApiError;
use crate::settings::{Along, Before, SettingsFile};
use hopper_domain::fleet::JobLevel;
use hopper_domain::{WorksiteKey, printable_line};
use hopper_engine::Engine;
use hopper_protocol::{EditSettings, EngineChoice, ModelChoice, ModelsChoice};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Makes an engine, given the environment that the person's login shell sets up.
pub type MakeEngine = Box<dyn Fn(&[(String, String)]) -> Arc<dyn Engine> + Send + Sync>;

/// Every engine in this program, by the name that settings call it. There is always one, the default.
pub struct Engines {
    first: (&'static str, MakeEngine),
    more: Vec<(&'static str, MakeEngine)>,
    earlier: Option<&'static str>,
}

impl Engines {
    pub fn new(name: &'static str, make: MakeEngine) -> Self {
        Self {
            first: (name, make),
            more: Vec::new(),
            earlier: None,
        }
    }

    #[must_use]
    pub fn and(mut self, name: &'static str, make: MakeEngine) -> Self {
        self.more.push((name, make));
        self
    }

    /// For the one that was the default in earlier releases. A Hopper that was one of those goes on with it.
    #[must_use]
    pub fn earlier_default(mut self, name: &'static str) -> Self {
        self.earlier = Some(name);
        self
    }

    /// The first one, unless another was the default before.
    pub fn earlier(&self) -> &'static str {
        self.earlier.unwrap_or(self.first.0)
    }

    pub fn first(&self) -> &'static str {
        self.first.0
    }

    fn all(&self) -> impl Iterator<Item = &(&'static str, MakeEngine)> {
        std::iter::once(&self.first).chain(&self.more)
    }

    /// The first one comes first.
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.all().map(|(name, _)| *name)
    }

    /// The error is for the person, who may have written the name.
    pub fn make(&self, name: &str, env: &[(String, String)]) -> Result<Arc<dyn Engine>, String> {
        if let Some((_, make)) = self.all().find(|(known, _)| *known == name) {
            return Ok(make(env));
        }
        let known: Vec<&str> = self.names().collect();
        Err(format!(
            "this Hopper has no engine called \"{}\", only {}. Choose another one in \
             the settings",
            printable_line(name),
            known.join(" and ")
        ))
    }
}

/// What an engine is wanted for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    Foreman,
    Operator,
    Checker,
}

impl Work {
    pub const ALL: [Self; 3] = [Self::Foreman, Self::Operator, Self::Checker];
}

fn chosen(choice: &EngineChoice, work: Work) -> Option<&str> {
    match work {
        Work::Foreman => &choice.foreman,
        Work::Operator => &choice.operator,
        Work::Checker => &choice.checker,
    }
    .as_deref()
}

/// Whose model is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    Foreman,
    Job(JobLevel),
    Checker,
    Summary,
    Subagents,
}

fn set_for(all: &ModelsChoice, runs: Runs) -> &ModelChoice {
    match runs {
        Runs::Foreman => &all.foreman,
        Runs::Job(JobLevel::High) => &all.job_high,
        Runs::Job(JobLevel::Default) => &all.job_default,
        Runs::Job(JobLevel::Low) => &all.job_low,
        Runs::Checker => &all.checker,
        Runs::Summary => &all.summary,
        Runs::Subagents => &all.subagents,
    }
}

/// `set`, with `fill` for every role that has no engine. No role is saved without one (decision 134).
fn filled(set: &EngineChoice, fill: impl Fn(Work) -> String) -> EngineChoice {
    let role = |work| Some(chosen(set, work).map_or_else(|| fill(work), str::to_owned));
    EngineChoice {
        foreman: role(Work::Foreman),
        operator: role(Work::Operator),
        checker: role(Work::Checker),
    }
}

/// For a file that could not be written, which some people keep read-only.
fn by_hand(
    file: &str,
    all: Option<&EngineChoice>,
    worksites: &BTreeMap<WorksiteKey, EngineChoice>,
) -> String {
    let mut entries = Vec::new();
    if let Some(all) = all {
        entries.push(format!("\"engines\": {}", json!(all)));
    }
    if !worksites.is_empty() {
        entries.push(format!("\"worksite_engines\": {}", json!(worksites)));
    }
    format!(
        "Make {file} writable, or add these lines to it, inside the outermost braces and into an entry of the same \
         name where there is one: {}",
        entries.join(", ")
    )
}

impl SettingsFile {
    /// Saves an engine for every role that has none: for all, which takes `default`, and for each of `worksites`,
    /// which takes what is then set for all. Writes nothing where nothing is missing.
    pub(crate) fn name_engines(
        &self,
        default: &str,
        worksites: &[WorksiteKey],
    ) -> Result<(), String> {
        let shown = self.show();
        let all = filled(&shown.engines, |_| default.to_owned());
        let mut here = shown.worksite_engines.clone();
        let mut new = BTreeMap::new();
        for worksite in worksites {
            let had = here.get(worksite).cloned().unwrap_or_default();
            let has = filled(&had, |work| {
                chosen(&all, work).unwrap_or(default).to_owned()
            });
            if has != had {
                new.insert(worksite.clone(), has.clone());
                here.insert(worksite.clone(), has);
            }
        }
        let new_all = (all != shown.engines).then_some(all);
        if new_all.is_none() && new.is_empty() {
            return Ok(());
        }
        let edit = EditSettings {
            version: shown.version,
            engines: new_all.clone(),
            worksite_engines: (!new.is_empty()).then_some(here),
            ..EditSettings::default()
        };
        self.edit(edit).map(drop).map_err(|why| {
            let by_hand = by_hand(&shown.file, new_all.as_ref(), &new);
            format!(
                "the engines that are missing were not saved in the settings: {}. {by_hand}",
                why.told().0
            )
        })
    }

    /// What `set` says, and for what it leaves out what is set for all here.
    pub(crate) fn engines_for_new(&self, set: &EngineChoice) -> EngineChoice {
        let now = self.now();
        let first = self.first_engine();
        filled(set, |work| {
            chosen(&now.engines, work).unwrap_or(first).to_owned()
        })
    }

    /// Gives a worksite that is about to be added an engine for each role. One that is set for its folder stays.
    /// Answers with how to take it back.
    pub(crate) fn name_engines_of(
        &self,
        worksite: &WorksiteKey,
    ) -> Result<Option<Before>, ApiError> {
        let shown = self.show();
        let had = shown.worksite_engines.get(worksite).cloned();
        let had = had.unwrap_or_default();
        let engines = self.engines_for_new(&had);
        if engines == had {
            return Ok(None);
        }
        let along = Along {
            engines: engines.clone(),
            ..Along::default()
        };
        self.put(worksite, along, false).map(Some).map_err(|why| {
            let new = BTreeMap::from([(worksite.clone(), engines)]);
            let by_hand = by_hand(&shown.file, None, &new);
            let words = format!("{}. {by_hand}", why.told().0);
            why.saying(words)
        })
    }
}

impl Settings {
    /// The model and the effort, each by itself: what is set for the worksite, then what is set for all, and for a job
    /// of another level then the same for the default one, and for a summary for the foreman, whose engine writes it.
    pub fn model_for(&self, worksite: &WorksiteKey, engine: &str, runs: Runs) -> ModelChoice {
        let here = self
            .worksite_models
            .get(worksite)
            .and_then(|all| all.get(engine));
        let sets: Vec<&ModelsChoice> = here.into_iter().chain(self.models.get(engine)).collect();
        let order = match runs {
            Runs::Job(JobLevel::High | JobLevel::Low) => vec![runs, Runs::Job(JobLevel::Default)],
            Runs::Summary => vec![runs, Runs::Foreman],
            _ => vec![runs],
        };
        let choices = || {
            let of = |runs: &Runs| {
                sets.iter()
                    .map(|all| set_for(all, *runs))
                    .collect::<Vec<_>>()
            };
            order.iter().flat_map(of)
        };
        ModelChoice {
            model: choices().find_map(|set| set.model.clone()),
            effort: choices().find_map(|set| set.effort.clone()),
        }
    }

    /// What is set for the worksite counts before what is set for all of them.
    pub fn engine_for(&self, worksite: &WorksiteKey, work: Work) -> Option<&str> {
        let here = self
            .worksite_engines
            .get(worksite)
            .and_then(|here| chosen(here, work));
        here.or_else(|| chosen(&self.engines, work))
    }

    /// The engines that agents may need, each once.
    pub fn engines_in_use<'a>(&'a self, first: &'a str) -> Vec<&'a str> {
        let mut all: Vec<&str> = Vec::new();
        let usual = |work| chosen(&self.engines, work).unwrap_or(first);
        all.extend(Work::ALL.map(usual));
        let here = self.worksite_engines.values();
        all.extend(
            here.flat_map(|here| Work::ALL.into_iter().filter_map(|work| chosen(here, work))),
        );
        all.sort_unstable();
        all.dedup();
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(text: &str) -> Settings {
        serde_json::from_str(text).expect("settings")
    }

    fn key(raw: &str) -> WorksiteKey {
        WorksiteKey::parse(raw).expect("a worksite")
    }

    #[test]
    fn a_worksite_goes_before_the_role_and_the_role_before_nothing() {
        let set = settings(
            r#"{"engines": {"operator": "two", "checker": "three"},
                "worksite_engines": {"/work/a": {"operator": "four"}}}"#,
        );
        let all = |worksite: &str| Work::ALL.map(|work| set.engine_for(&key(worksite), work));
        assert_eq!(all("/work/a"), [None, Some("four"), Some("three")]);
        assert_eq!(all("/work/b"), [None, Some("two"), Some("three")]);
        assert_eq!(set.engines_in_use("one"), ["four", "one", "three", "two"]);

        let none = settings("{}");
        assert_eq!(none.engine_for(&key("/work/a"), Work::Checker), None);
        assert_eq!(none.engines_in_use("one"), ["one"]);
        assert!(serde_json::from_str::<Settings>(r#"{"engines": {"job": "two"}}"#).is_err());
    }

    #[test]
    fn a_blank_model_falls_back_by_itself() {
        let set = settings(
            r#"{"models": {"one": {
                    "job_default": {"model": "m", "effort": "much"},
                    "job_high": {"model": "big"},
                    "checker": {"effort": "little"},
                    "foreman": {"model": "chief", "effort": "some"}}},
                "worksite_models": {"/work/a": {"one": {
                    "job_default": {"model": "here"},
                    "job_low": {"effort": "little"},
                    "foreman": {"model": "boss"}}}}}"#,
        );
        let of = |worksite: &str, engine: &str, runs| {
            let set = set.model_for(&key(worksite), engine, runs);
            [set.model, set.effort].map(Option::unwrap_or_default)
        };
        let job = Runs::Job;
        for (worksite, runs, expected) in [
            ("/work/b", job(JobLevel::High), ["big", "much"]),
            ("/work/b", job(JobLevel::Default), ["m", "much"]),
            ("/work/b", job(JobLevel::Low), ["m", "much"]),
            ("/work/b", Runs::Checker, ["", "little"]),
            ("/work/b", Runs::Summary, ["chief", "some"]),
            ("/work/b", Runs::Foreman, ["chief", "some"]),
            ("/work/b", Runs::Subagents, ["", ""]),
            // What is set for a level counts before what a worksite says about the default one.
            ("/work/a", job(JobLevel::High), ["big", "much"]),
            ("/work/a", job(JobLevel::Default), ["here", "much"]),
            ("/work/a", job(JobLevel::Low), ["here", "little"]),
            ("/work/a", Runs::Summary, ["boss", "some"]),
        ] {
            assert_eq!(of(worksite, "one", runs), expected, "{worksite} {runs:?}");
        }
        assert_eq!(of("/work/a", "two", Runs::Job(JobLevel::High)), ["", ""]);
        let own = settings(
            r#"{"models": {"one": {"summary": {"model": "tiny"}, "foreman": {"model": "chief"}}},
                "worksite_models": {"/work/a": {"one": {"foreman": {"model": "boss"}}}}}"#,
        );
        let summary = own.model_for(&key("/work/a"), "one", Runs::Summary);
        assert_eq!(summary.model.as_deref(), Some("tiny"));

        // With nothing for the foreman, a summary takes nothing from a job.
        let jobs = r#"{"one": {"job_default": {"model": "m", "effort": "e"},
                               "job_low": {"model": "s", "effort": "l"}}}"#;
        let jobs = settings(&format!(
            r#"{{"models": {jobs}, "worksite_models": {{"/work/a": {jobs}}}}}"#
        ));
        for worksite in ["/work/a", "/work/b"] {
            let summary = jobs.model_for(&key(worksite), "one", Runs::Summary);
            assert_eq!(summary, ModelChoice::default());
        }
    }
}
