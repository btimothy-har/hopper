//! What a later look is asked for. A step keeps what its last taken look found to hold and the files that look was
//! about. The next look then owes only what did not hold, and what changed in the files since.

use super::{Blueprint, Holding, ItemState, Judged, Step};

/// What the last look that was taken found out. A look without a result leaves it as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct LastLook {
    /// The files it was about, as a git tree.
    pub tree: String,
    /// It covered the whole change, and so the goals.
    pub whole: bool,
    /// The criteria that hold, each as of the look that saw it.
    pub criteria: Vec<Held>,
    pub goals: Vec<Held>,
}

/// A criterion or goal that a look found to hold. It is known by its words, so one that changes is asked again.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Held {
    pub words: String,
    /// The look that saw it hold, counted from 1.
    pub look: u32,
}

/// What the next check of the open step is asked for. Criteria and goals keep the numbers that they have in their lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owed<'a> {
    /// The files of the last look, when this one builds on it. None for a first look, which is asked for all.
    pub since: Option<&'a str>,
    pub criteria: Vec<(usize, &'a str)>,
    /// Empty unless the check covers the whole change.
    pub goals: Vec<(usize, &'a str)>,
    pub held_criteria: Vec<(usize, &'a str)>,
    pub held_goals: Vec<(usize, &'a str)>,
}

impl Blueprint {
    /// `None` when no step is open.
    pub fn owed(&self) -> Option<Owed<'_>> {
        let step = &self.steps[self.open_step()?];
        let whole = self.is_last_build();
        // A look that did not cover the whole change is nothing to build on for one that does.
        let last = step.seen.as_ref().filter(|last| last.whole || !whole);
        let goals: &[String] = if whole { &self.goals } else { &[] };
        let (criteria, held_criteria) = split(step, &step.criteria, last.map(|l| &l.criteria[..]));
        let (goals, held_goals) = split(step, goals, last.map(|l| &l.goals[..]));
        Some(Owed {
            since: last.map(|last| last.tree.as_str()),
            criteria,
            goals,
            held_criteria,
            held_goals,
        })
    }
}

type Numbered<'a> = Vec<(usize, &'a str)>;

/// What is asked, and what held. `held` is absent for a first look.
fn split<'a>(
    step: &Step,
    all: &'a [String],
    held: Option<&[Held]>,
) -> (Numbered<'a>, Numbered<'a>) {
    let numbered = all.iter().enumerate();
    let numbered = numbered.map(|(at, words)| (at + 1, words.as_str()));
    let Some(held) = held else {
        return (numbered.collect(), Vec::new());
    };
    // What somebody let pass is neither asked again nor said to hold.
    numbered
        .filter(|(_, words)| !is_about(step, words, &ItemState::Accepted))
        .partition(|(_, words)| !held.iter().any(|one| one.words == *words))
}

fn is_about(step: &Step, words: &str, state: &ItemState) -> bool {
    let about = |criterion: &String| criterion == words;
    step.items
        .iter()
        .any(|item| item.criterion.as_ref().is_some_and(about) && item.state == *state)
}

/// What holds after a look: what it found to hold, and what held before and it said nothing about.
pub(super) fn holding(
    step: &Step,
    all: &[String],
    asked: &[(usize, String)],
    said: &[Judged],
    before: &[Held],
) -> Vec<Held> {
    let held = |(at, words): (usize, &String)| {
        let number = at + 1;
        let mut about = said.iter().filter(|one| one.number == number);
        let judged = about.next().map(|one| one.holding);
        if judged.is_none() && !asked.iter().any(|(one, _)| *one == number) {
            let kept = before.iter().find(|one| one.words == *words);
            return kept.cloned();
        }
        let holds = judged == Some(Holding::Holds);
        // A finding about it that is still open says otherwise.
        (holds && !is_about(step, words, &ItemState::Open)).then(|| Held {
            words: words.clone(),
            look: step.looks,
        })
    };
    all.iter().enumerate().filter_map(held).collect()
}
