//! The runs of checks: when each began and ended, and what people read of that.

use super::{Blueprint, Check, Stage, Step, Used};

/// How long one run of a check took, or has taken so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spent {
    Running(i64),
    Took(i64),
    /// The server ended while it ran, so nobody knows when it stopped.
    CutOff,
    /// It is from before times were kept.
    NotKept,
}

/// One run of a check, as a person counts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// Counted from 1.
    pub step: usize,
    /// Which check of that step, counted from 1. A run that was cut off and its run again are the same look.
    pub look: usize,
    pub spent: Spent,
}

impl Blueprint {
    /// Every run of every check, the steps in their order and the oldest first.
    pub fn looks(&self, now: i64) -> Vec<Look> {
        let open = self.open_step();
        let mut found = Vec::new();
        for (at, step) in self.steps.iter().enumerate() {
            let (mut look, mut number) = (0, None);
            for (index, run) in step.checks.iter().enumerate() {
                if number != Some(run.number) {
                    (look, number) = (look + 1, Some(run.number));
                }
                let running = self.stage == (Stage::Checking { check: run.number })
                    && open == Some(at)
                    && index + 1 == step.checks.len();
                let spent = match (run.started_at, run.ended_at) {
                    (None, _) => Spent::NotKept,
                    (Some(from), Some(to)) => Spent::Took((to - from).max(0)),
                    (Some(from), None) if running => Spent::Running((now - from).max(0)),
                    (Some(_), None) => Spent::CutOff,
                };
                found.push(Look {
                    step: at + 1,
                    look,
                    spent,
                });
            }
        }
        found
    }
}

impl Spent {
    pub fn words(self) -> String {
        match self {
            Self::Running(ms) => format!("running for {}", minutes(ms)),
            Self::Took(ms) => format!("took {}", minutes(ms)),
            Self::CutOff => "cut off when the server ended".to_owned(),
            Self::NotKept => "its time was not kept".to_owned(),
        }
    }
}

pub(super) fn minutes(ms: i64) -> String {
    match ms / 60_000 {
        0 => "under a minute".to_owned(),
        1 => "1 minute".to_owned(),
        n => format!("{n} minutes"),
    }
}

/// What the record of a run is called: what was done in it. Two runs never share one, also not after an older store was
/// put back.
pub fn record_name(blueprint: i64, check: u32, started_at: i64) -> String {
    format!("{blueprint}-{check}-{started_at}")
}

impl Check {
    /// How long it ran, once it has ended.
    pub fn ran(&self) -> Option<i64> {
        Some((self.ended_at? - self.started_at?).max(0))
    }

    /// None for a run from before times were kept, which has no record.
    pub fn record_name(&self, blueprint: i64) -> Option<String> {
        let started_at = self.started_at?;
        Some(record_name(blueprint, self.number, started_at))
    }
}

/// Says that a run of check number `check` begins. `None` when the blueprint does not wait for it any more.
pub fn begin(blueprint: &Blueprint, check: u32, limit_ms: i64, now: i64) -> Option<Blueprint> {
    if blueprint.stage != (Stage::Checking { check }) {
        return None;
    }
    let mut blueprint = blueprint.clone();
    let open = blueprint.open_step()?;
    blueprint.steps[open].checks.push(Check {
        number: check,
        used: Vec::new(),
        started_at: Some(now),
        ended_at: None,
        limit_ms: Some(limit_ms),
    });
    Some(blueprint)
}

/// Ends the newest run of this check, if it has one that has not ended.
pub(super) fn close(step: &mut Step, check: u32, now: i64) -> Option<&mut Check> {
    let mut runs = step.checks.iter_mut().rev();
    let run = runs.find(|run| run.number == check && run.ended_at.is_none())?;
    run.ended_at = Some(now);
    Some(run)
}

/// Ends the newest run of this check. What it gives back says how long that was and what was allowed.
pub(super) fn end(step: &mut Step, check: u32, used: &[Used], now: i64) -> Option<String> {
    let Some(run) = close(step, check, now) else {
        step.checks.push(Check {
            number: check,
            used: used.to_vec(),
            started_at: None,
            ended_at: Some(now),
            limit_ms: None,
        });
        return None;
    };
    run.used = used.to_vec();
    lasted(run)
}

/// How long a run that has ended took, against its limit.
pub(super) fn lasted(run: &Check) -> Option<String> {
    let ran = run.ran()?;
    let limit = run.limit_ms?;
    Some(format!(
        "it ran for {}, and the limit is {}",
        minutes(ran),
        minutes(limit)
    ))
}
