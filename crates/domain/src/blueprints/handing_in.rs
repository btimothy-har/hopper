//! An operator hands in a step by its number, as often as it likes. A call may come again because its answer was lost,
//! and then it must neither have the step checked twice nor hand in the next one.

use super::{Blueprint, Ended, Files, Item, ItemState, Reason, Stage, Step, end_step};
use crate::Refusal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandedIn {
    /// It was open, and this is the blueprint after it.
    Now(Blueprint),
    /// It was handed in before, or can be no more. Nothing changes.
    Before,
}

/// `step` counts from 1.
pub fn hand_in(
    blueprint: &Blueprint,
    step: usize,
    result: &str,
    files: Files,
) -> Result<HandedIn, Refusal> {
    let Some(named) = step.checked_sub(1).and_then(|at| blueprint.steps.get(at)) else {
        return Err(Refusal::invalid(
            "this blueprint has no step with that number: see read_blueprint",
        ));
    };
    if named.ended.is_some() || blueprint.is_over() {
        return Ok(HandedIn::Before);
    }
    let open = blueprint.open_step().map_or(0, |open| open + 1);
    match blueprint.stage {
        Stage::Checking { .. } if step != open => Err(Refusal::conflict(format!(
            "Step {open} is still being checked. Call end_step for step {open} to wait for the result."
        ))),
        _ if step != open => Err(Refusal::conflict(format!(
            "Step {open} is open, not step {step}."
        ))),
        // Asked for while the step was worked on, so nothing was handed in that an answer could be about.
        Stage::Held {
            because: Reason::ChangeAsked { .. },
            ..
        } => end_step(blueprint, result, files).map(HandedIn::Now),
        Stage::Checking { .. } | Stage::Held { .. } => Ok(HandedIn::Before),
        // Nothing was done about what the last check found, so there is nothing new to check.
        Stage::Working if named.is_unanswered() => Ok(HandedIn::Before),
        _ => end_step(blueprint, result, files).map(HandedIn::Now),
    }
}

impl Step {
    /// The last check found something, and its operator has not said a word about it yet.
    fn is_unanswered(&self) -> bool {
        let is_answered = |item: &Item| {
            matches!(
                item.state,
                ItemState::Fixed { .. } | ItemState::Declined { .. }
            )
        };
        self.items.iter().any(Item::must_be_fixed) && !self.items.iter().any(is_answered)
    }
}

/// What came of a step that was handed in, for its operator. `None` while it is being checked.
pub fn came_of(blueprint: &Blueprint, step: usize) -> Option<String> {
    let named = step.checked_sub(1).and_then(|at| blueprint.steps.get(at))?;
    let next = match &blueprint.stage {
        Stage::Finished => "The blueprint is finished, so finish its tickets.".to_owned(),
        Stage::Stopped { why } => format!("Your blueprint was stopped: {why}"),
        Stage::Working | Stage::Checking { .. } | Stage::Held { .. } => {
            let open = blueprint.open_step().map_or(0, |open| open + 1);
            format!("Step {open} is open.")
        }
    };
    let how = match (&named.ended, &blueprint.stage) {
        (Some(Ended::Passed), _) => format!("Step {step} passed its check. "),
        (Some(Ended::Approved { .. }), _) => format!("Step {step} was approved. "),
        (Some(Ended::Unchecked), _) | (None, Stage::Finished | Stage::Stopped { .. }) => {
            String::new()
        }
        (None, Stage::Checking { .. }) => return None,
        (None, Stage::Held { because, .. }) => {
            let held = "blueprint is held until your Foreman answers. It was told, so do not ask it as well. End \
                        your turn: the answer starts the next one.";
            return Some(match because {
                Reason::ChangeAsked { .. } => format!("The {held}"),
                _ => format!("Step {step} did not pass: the {held}"),
            });
        }
        (None, Stage::Working) => {
            return Some(format!(
                "The check of step {step} found something. See read_blueprint, answer every open item with \
                 answer_items, and end the step again."
            ));
        }
    };
    Some(how + &next)
}
