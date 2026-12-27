//! The engines that this Hopper has, and which of them does what.

use crate::Settings;
use hopper_domain::fleet::JobLevel;
use hopper_domain::{WorksiteKey, printable_line};
use hopper_engine::Engine;
use hopper_protocol::{EngineChoice, ModelChoice, ModelsChoice};
use std::sync::Arc;

/// Makes an engine, given the environment that the person's login shell sets up.
pub type MakeEngine = Box<dyn Fn(&[(String, String)]) -> Arc<dyn Engine> + Send + Sync>;

/// Every engine in this program, by the name that settings call it. There is always one, which does everything that
/// nobody set.
pub struct Engines {
    first: (&'static str, MakeEngine),
    more: Vec<(&'static str, MakeEngine)>,
}

impl Engines {
    pub fn new(name: &'static str, make: MakeEngine) -> Self {
        Self {
            first: (name, make),
            more: Vec::new(),
        }
    }

    #[must_use]
    pub fn and(mut self, name: &'static str, make: MakeEngine) -> Self {
        self.more.push((name, make));
        self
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
