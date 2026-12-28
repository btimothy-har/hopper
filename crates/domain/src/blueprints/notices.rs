//! What Hopper tells the two agents of a blueprint when it goes on, is held or stops.

use super::{Account, Blueprint, Judge, Reason, Stage, Verdict, runs};

/// How much of a criterion is in a notice. The blueprint has all of it.
const MOST_SHOWN: usize = 200;

/// Who made a blueprint go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mover<'a> {
    Operator,
    /// With what the time of the check went on, where that is known.
    Checker(Option<&'a Account>),
    Judge(Judge, Verdict),
}

/// What Hopper tells the two agents who could not know. Whoever made the change has its answer already.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notices {
    pub operator: Option<String>,
    pub foreman: Option<String>,
}

/// `job` is the name of the blueprint's job, and `text` what a judge said.
pub fn notices(
    before: &Blueprint,
    after: &Blueprint,
    by: Mover<'_>,
    job: &str,
    text: &str,
) -> Notices {
    let number = before.open_step().map_or(0, |open| open + 1);
    let ended = after.open_step() != before.open_step();
    let next = match &after.stage {
        Stage::Finished => "The blueprint is finished, so finish its tickets.".to_owned(),
        Stage::Checking { .. } => {
            "It is being checked. End your turn, and the result starts the next one.".to_owned()
        }
        Stage::Working if ended => {
            format!("Step {} is open: see read_blueprint.", number + 1)
        }
        Stage::Working => {
            "See read_blueprint, answer every open item with answer_items, and end the step again."
                .to_owned()
        }
        Stage::Held { .. } | Stage::Stopped { .. } => String::new(),
    };
    let operator = match (by, &after.stage) {
        (Mover::Operator, _) | (_, Stage::Held { .. } | Stage::Stopped { .. }) => None,
        (Mover::Checker(_), _) if ended => Some(format!("Step {number} passed its check. {next}")),
        (Mover::Checker(_), _) => Some(format!(
            "The check of step {number} found something. {next}"
        )),
        (Mover::Judge(judge, verdict), _) => {
            let who = match judge {
                Judge::Person => "The person",
                Judge::Foreman => "The Foreman",
            };
            let did = match verdict {
                Verdict::Continue => "had the blueprint go on",
                Verdict::Approve => "approved",
                Verdict::Refuse => "refused",
            };
            Some(match text {
                "" => format!("{who} {did} at step {number}. {next}"),
                text => format!("{who} {did} at step {number}:\n\n{text}\n\n{next}"),
            })
        }
    };
    let foreman = match &after.stage {
        Stage::Held { because, .. } => {
            let why = match because {
                Reason::Declined => {
                    "its Operator will not fix something that the Checker says must be. ".to_owned()
                }
                Reason::NotSettled => "the Checker still finds something wrong. ".to_owned(),
                Reason::CheckFailed { .. } => {
                    let open = after.open_step().map(|at| &after.steps[at]);
                    let run = open.and_then(|step| step.checks.last());
                    match run.and_then(|run| Some((runs::lasted(run)?, run.ran()?))) {
                        Some((lasted, ran)) => {
                            // Another agent's work, so only the foreman reads it, and the blueprint does not say it.
                            let went_on = match by {
                                Mover::Checker(Some(account)) => account.sentences(ran),
                                _ => String::new(),
                            };
                            format!("its check gave no result: {lasted}. {went_on}")
                        }
                        None => "its check gave no result. ".to_owned(),
                    }
                }
                Reason::NotChecked { what } => {
                    let short = |text: &str| text.chars().take(MOST_SHOWN).collect::<String>();
                    let what = what.iter().map(|one| {
                        format!("\n- {}: {}", short(&one.criterion), short(&one.missing))
                    });
                    format!(
                        "the Checker found nothing wrong, but could not check this, and says what was \
                         missing:\n{}\n\n",
                        what.collect::<String>()
                    )
                }
                Reason::ChangeAsked { .. } => {
                    "its Operator asks to change what it is measured by. ".to_owned()
                }
            };
            Some(format!(
                "The blueprint of {job} is held at step {number}: {why}See read_blueprint, look at the work, and \
                 answer with answer_hold. It waits for you and for nobody else."
            ))
        }
        _ => None,
    };
    Notices { operator, foreman }
}

/// Tells the operator that its blueprint was stopped.
pub fn stop_notice(judge: Judge, why: &str) -> String {
    let who = match judge {
        Judge::Person => "The person",
        Judge::Foreman => "The Foreman",
    };
    format!("{who} stopped your blueprint. Go on without it, unless this says otherwise:\n\n{why}")
}
