//! A blueprint: the steps an operator works through, each checked by the server before the next one starts.
//!
//! One step is open at a time, the first that has not ended. What happens to a blueprint makes a new one from the old.
//! Only [`look`] can end a step as checked, and it takes what a checker said.

mod later;
mod notices;
mod runs;

pub use later::{Held, LastLook, Owed};
pub use notices::{Mover, Notices, notices, stop_notice};
pub use runs::{Look, Spent, begin, record_name};

use crate::text::{at_most, filled};
use crate::tickets::{TicketNumber, words};
use crate::{Caller, FloorId, JobId, Refusal};
use std::fmt;

pub const MAX_TEXT: usize = 4000;
const MAX_STEPS: usize = 30;
const MAX_ENTRIES: usize = 30;
const MAX_BLOCKING: usize = 50;
/// From this look on, a blueprint whose checker still finds something wrong is held.
const LOOKS_ALONE: u32 = 3;

words!(
    /// What a step is for.
    StepKind {
        /// Finding out. Nothing checks it.
        Research = "research",
        Design = "design",
        Spec = "spec",
        Build = "build",
    }
);

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Blueprint {
    /// What the work is to achieve.
    pub goals: Vec<String>,
    pub tickets: Vec<TicketNumber>,
    /// In the order they are worked on.
    pub steps: Vec<Step>,
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub stage: Stage,
    /// How many checks and holds there were. It numbers them, so that a late answer never meets the wrong one.
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "stage", rename_all = "snake_case")
)]
pub enum Stage {
    /// The operator works on the open step, or answers what its checker found.
    Working,
    /// The server has the open step checked.
    Checking {
        check: u32,
    },
    /// It does not go on until the person or the foreman answers.
    Held {
        hold: u32,
        because: Reason,
    },
    /// Every step has ended.
    Finished,
    Stopped {
        why: String,
    },
}

/// Why a blueprint is held.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "snake_case")
)]
pub enum Reason {
    /// The operator declined something that the checker says must be fixed.
    Declined,
    /// The checker still found something wrong after several looks.
    NotSettled,
    /// There is no result: the checker failed, or took too long.
    CheckFailed { why: String },
    /// The checker found nothing wrong, and could not check all of it.
    NotChecked { what: Vec<Unchecked> },
    /// The operator wants to change what it is measured by.
    ChangeAsked { change: Change },
}

/// A criterion or a goal that nobody knows about yet.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Unchecked {
    /// In its own words.
    pub criterion: String,
    /// What the checker would have needed.
    pub missing: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Step {
    pub kind: StepKind,
    pub goal: String,
    /// What its checker holds it to. Only research may have none.
    pub criteria: Vec<String>,
    /// The operator's own account of what it did.
    pub result: Option<String>,
    /// How often a checker has looked at it and said something.
    pub looks: u32,
    /// Something was done that no checker has seen, or the last one could not check all of it.
    pub look_due: bool,
    /// What the last look that was taken found out. None before the first one, which is asked for everything.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub seen: Option<LastLook>,
    pub items: Vec<Item>,
    /// Every run of a check of it, the oldest first. One that failed is among them, and one that was cut off.
    #[cfg_attr(feature = "serde", serde(default))]
    pub checks: Vec<Check>,
    /// TRY75: the call that handed it in last.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub handed_in: Option<String>,
    /// How it ended. Steps after the open one have not.
    pub ended: Option<Ended>,
}

/// What one run of a check took. A check that a restarted server runs again has a run for each time.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Check {
    pub number: u32,
    /// One entry for each model that worked on it. None when the engine did not say.
    pub used: Vec<Used>,
    /// None for a check from before times were kept.
    #[cfg_attr(feature = "serde", serde(default))]
    pub started_at: Option<i64>,
    /// None while it runs, and for a run that was cut off.
    #[cfg_attr(feature = "serde", serde(default))]
    pub ended_at: Option<i64>,
    /// How long it was allowed to take.
    #[cfg_attr(feature = "serde", serde(default))]
    pub limit_ms: Option<i64>,
}

/// The tokens that one model read and wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Used {
    /// As the engine names it.
    pub model: String,
    /// What it read for the first time.
    pub input: u64,
    pub output: u64,
    /// What it read again from the provider's cache.
    pub cache_read: u64,
    /// What it read and the provider put into its cache.
    pub cache_write: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "how", rename_all = "snake_case")
)]
pub enum Ended {
    /// Research, which nothing checks.
    Unchecked,
    /// Its checker had nothing left that must be fixed.
    Passed,
    /// The person or the foreman let it pass as it was.
    Approved { by: Judge, text: String },
}

words!(
    /// Who answered a hold.
    Judge {
        Person = "person",
        Foreman = "foreman",
    }
);

words!(
    /// How a checker knows of a fault. Both kinds must be fixed.
    Seen {
        /// It ran something that showed the fault.
        Reproduced = "reproduced",
        /// It only read the code.
        Read = "read",
    }
);

/// How a fault shows.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Evidence {
    pub seen: Seen,
    /// What to run or to read, to see it.
    pub how: String,
}

/// Something a checker found, such as `B1`. It must be fixed. An older blueprint may also have suggestions, such as
/// `S1`, which nobody has to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Item {
    pub id: ItemId,
    pub text: String,
    /// The criterion or goal that does not hold, in its own words. `text` is then how the checker knows.
    #[cfg_attr(feature = "serde", serde(default))]
    pub criterion: Option<String>,
    /// How to see what the change breaks. Nothing else has any.
    #[cfg_attr(feature = "serde", serde(default))]
    pub evidence: Option<Evidence>,
    /// What a later look said about the fix.
    pub remark: Option<String>,
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub state: ItemState,
}

impl Item {
    /// It waits for its operator, and the step cannot end without.
    pub fn must_be_fixed(&self) -> bool {
        self.id.is_blocking() && self.state == ItemState::Open
    }

    /// What was found, with the criterion that it is about.
    pub fn finding(&self) -> String {
        match &self.criterion {
            Some(criterion) => format!("{criterion} ({})", self.text),
            None => self.text.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "state", rename_all = "snake_case")
)]
pub enum ItemState {
    /// It waits for the operator's answer.
    Open,
    /// The operator says it did something about it.
    Fixed { answer: String },
    /// The operator says why it did nothing.
    Declined { answer: String },
    /// A later look agreed that it is fixed.
    Resolved,
    /// It was let pass as it is.
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String", into = "String")
)]
pub enum ItemId {
    Blocking(u32),
    Suggestion(u32),
}

impl ItemId {
    pub fn parse(raw: &str) -> Result<Self, Refusal> {
        let number = |digits: &str| {
            let digits_only =
                digits.bytes().all(|b| b.is_ascii_digit()) && !digits.starts_with('0');
            digits.parse().ok().filter(|_| digits_only)
        };
        let (letter, digits) = raw.split_at_checked(1).unwrap_or_default();
        match (letter, number(digits)) {
            ("B", Some(n)) => Ok(Self::Blocking(n)),
            ("S", Some(n)) => Ok(Self::Suggestion(n)),
            _ => Err(Refusal::invalid("that is not an item's id, such as B1")),
        }
    }

    fn is_blocking(self) -> bool {
        matches!(self, Self::Blocking(_))
    }
}

impl fmt::Display for ItemId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blocking(n) => write!(f, "B{n}"),
            Self::Suggestion(n) => write!(f, "S{n}"),
        }
    }
}

impl TryFrom<String> for ItemId {
    type Error = Refusal;

    fn try_from(raw: String) -> Result<Self, Refusal> {
        Self::parse(&raw)
    }
}

impl From<ItemId> for String {
    fn from(id: ItemId) -> String {
        id.to_string()
    }
}

/// A step as somebody asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct NewStep {
    pub kind: StepKind,
    pub goal: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub criteria: Vec<String>,
}

/// What the operator wants to be different, and why. What is absent stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Change {
    pub reason: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub goals: Option<Vec<String>>,
    /// The whole new list for the open step.
    #[cfg_attr(feature = "serde", serde(default))]
    pub criteria: Option<Vec<String>>,
    /// All steps after the open one.
    #[cfg_attr(feature = "serde", serde(default))]
    pub later_steps: Option<Vec<NewStep>>,
}

/// What the operator says to an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemAnswer {
    Fixed,
    Declined,
}

/// The files when a step is ended, against those that the last check was about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Files {
    Seen,
    /// They are different, or nothing was checked yet.
    Unseen,
}

/// What came of a check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Reported(Report),
    /// Why there is no report, in words for the person.
    Failed(String),
}

/// Something that must be fixed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub wrong: String,
    pub evidence: Evidence,
}

words!(
    /// What a checker found out about a criterion.
    Holding {
        Holds = "holds",
        Fails = "fails",
        Unchecked = "unchecked",
    }
);

/// What a checker says of one criterion, or of one goal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// Which one, counted from 1.
    pub number: usize,
    pub holding: Holding,
    /// How it knows, or what was missing.
    pub how: String,
}

/// What a checker says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// One for each criterion of the step.
    pub criteria: Vec<Judged>,
    /// One for each goal, when the check covers the whole change.
    pub goals: Vec<Judged>,
    /// What else is newly found, and must be fixed.
    pub breaks: Vec<Finding>,
    /// One for each item that the operator says it fixed.
    pub fixes: Vec<Fix>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub item: ItemId,
    pub fixed: bool,
    pub remark: String,
}

/// How a hold is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The operator goes on, with the words as its direction.
    Continue,
    /// It is right as it is.
    Approve,
    /// It has to be done after all, or stays as it was.
    Refuse,
}

/// The operator of the job writes its blueprint. Nobody else does.
pub fn check_writes(caller: &Caller, job: &JobId) -> Result<(), Refusal> {
    match caller.job() {
        Some(own) if own == job => Ok(()),
        _ => Err(Refusal::forbidden(
            "only the Job's own Operator works on its blueprint",
        )),
    }
}

/// The person and the foreman of the job answer holds and stop blueprints.
pub fn check_judges(caller: &Caller, floor: &FloorId) -> Result<Judge, Refusal> {
    match caller {
        Caller::Human => Ok(Judge::Person),
        Caller::Foreman { floor: own, .. } if own == floor => Ok(Judge::Foreman),
        _ => Err(Refusal::forbidden(
            "only the person or the Job's Foreman may do that to a blueprint",
        )),
    }
}

/// Those who work with a blueprint may read it.
pub fn check_reads(caller: &Caller, job: &JobId, floor: &FloorId) -> Result<(), Refusal> {
    check_writes(caller, job).or_else(|_| check_judges(caller, floor).map(drop))
}

/// Makes a blueprint for tickets that the operator holds. `held` are the ones it does.
pub fn file(
    goals: &[String],
    tickets: &[TicketNumber],
    steps: &[NewStep],
    held: &[TicketNumber],
) -> Result<Blueprint, Refusal> {
    let mut own: Vec<TicketNumber> = Vec::new();
    for ticket in tickets {
        if !held.contains(ticket) {
            return Err(Refusal::conflict(format!(
                "you do not hold ticket {ticket}: claim it before you file a blueprint for it"
            )));
        }
        if !own.contains(ticket) {
            own.push(*ticket);
        }
    }
    if own.is_empty() {
        return Err(Refusal::invalid("name the tickets the blueprint is for"));
    }
    if steps.is_empty() {
        return Err(Refusal::invalid("a blueprint needs at least one step"));
    }
    Ok(Blueprint {
        goals: checked_goals(goals)?,
        tickets: own,
        steps: checked_steps(steps, 0)?,
        stage: Stage::Working,
        count: 0,
    })
}

impl Blueprint {
    /// Which step is worked on, unless all have ended.
    pub fn open_step(&self) -> Option<usize> {
        self.steps.iter().position(|step| step.ended.is_none())
    }

    pub fn is_over(&self) -> bool {
        matches!(self.stage, Stage::Finished | Stage::Stopped { .. })
    }

    /// Whether the open step's check covers all the blueprint has changed: it is the last one that builds something.
    pub fn is_last_build(&self) -> bool {
        self.open_step().is_some_and(|open| {
            let is_build = |step: &Step| step.kind == StepKind::Build;
            is_build(&self.steps[open]) && !self.steps[open + 1..].iter().any(is_build)
        })
    }

    /// The open step while the operator may work on it.
    fn working(&mut self) -> Result<&mut Step, Refusal> {
        match &self.stage {
            Stage::Working => {}
            Stage::Checking { .. } => {
                return Err(Refusal::conflict(
                    "this step is being checked: end your turn, and the result starts the next one",
                ));
            }
            Stage::Held { .. } => {
                return Err(Refusal::conflict(
                    "this blueprint is held: end your turn, and the answer starts the next one",
                ));
            }
            Stage::Finished | Stage::Stopped { .. } => {
                return Err(Refusal::conflict("this blueprint is over"));
            }
        }
        self.open()
    }

    fn open(&mut self) -> Result<&mut Step, Refusal> {
        self.steps
            .iter_mut()
            .find(|step| step.ended.is_none())
            .ok_or_else(|| Refusal::conflict("this blueprint has no open step"))
    }

    fn check(&mut self) {
        self.count += 1;
        self.stage = Stage::Checking { check: self.count };
    }

    fn hold(&mut self, because: Reason) {
        self.count += 1;
        self.stage = Stage::Held {
            hold: self.count,
            because,
        };
    }

    fn end_open(&mut self, how: Ended) -> Result<(), Refusal> {
        self.open()?.ended = Some(how);
        self.stage = match self.open_step() {
            Some(_) => Stage::Working,
            None => Stage::Finished,
        };
        Ok(())
    }
}

/// The operator answers items of the open step. All of them or none.
pub fn answer_items(
    blueprint: &Blueprint,
    answers: &[(ItemId, ItemAnswer, String)],
) -> Result<Blueprint, Refusal> {
    let mut blueprint = blueprint.clone();
    let step = blueprint.working()?;
    if answers.is_empty() {
        return Err(Refusal::invalid("name the items you answer"));
    }
    for (id, answer, text) in answers {
        let text = filled(text, MAX_TEXT, || {
            format!("say in 1 to {MAX_TEXT} characters what you did about {id}, or why nothing")
        })?;
        let item = step.items.iter_mut().find(|item| item.id == *id);
        let Some(item) = item else {
            return Err(Refusal::not_found(format!(
                "the open step has no item {id}: read_blueprint shows them"
            )));
        };
        if matches!(item.state, ItemState::Resolved | ItemState::Accepted) {
            return Err(Refusal::conflict(format!("{id} is settled already")));
        }
        item.state = match answer {
            ItemAnswer::Fixed => ItemState::Fixed { answer: text },
            ItemAnswer::Declined => ItemState::Declined { answer: text },
        };
        step.look_due |= id.is_blocking() && *answer == ItemAnswer::Fixed;
    }
    Ok(blueprint)
}

/// The operator says that the open step is done.
pub fn end_step(blueprint: &Blueprint, result: &str, files: Files) -> Result<Blueprint, Refusal> {
    let mut blueprint = blueprint.clone();
    let step = blueprint.working()?;
    let result = filled(result, MAX_TEXT, || {
        format!("say what you did in 1 to {MAX_TEXT} characters")
    })?;
    let open: Vec<String> = step
        .items
        .iter()
        .filter(|item| item.must_be_fixed())
        .map(|item| item.id.to_string())
        .collect();
    if !open.is_empty() {
        return Err(Refusal::conflict(format!(
            "answer {} first with answer_items",
            open.join(", ")
        )));
    }
    step.result = Some(result);
    step.look_due |= files == Files::Unseen && step.kind != StepKind::Research;
    if step.kind == StepKind::Research {
        blueprint.end_open(Ended::Unchecked)?;
    } else if step.items.iter().any(is_declined) {
        blueprint.hold(Reason::Declined);
    } else if step.look_due {
        blueprint.check();
    } else {
        blueprint.end_open(Ended::Passed)?;
    }
    Ok(blueprint)
}

/// Something that must be fixed and that the operator will not fix.
fn is_declined(item: &Item) -> bool {
    item.id.is_blocking() && matches!(item.state, ItemState::Declined { .. })
}

/// Takes what came of check number `check`, at the time `now`. `tree` is how the files were that it was about.
/// `None` when the blueprint does not wait for it any more.
///
/// A report that leaves anything in doubt counts as no report, and no report ever passes a step.
pub fn look(
    blueprint: &Blueprint,
    check: u32,
    outcome: &Outcome,
    used: &[Used],
    tree: &str,
    now: i64,
) -> Option<Blueprint> {
    if blueprint.stage != (Stage::Checking { check }) {
        return None;
    }
    let mut blueprint = blueprint.clone();
    let open = blueprint.open_step()?;
    let lasted = runs::end(&mut blueprint.steps[open], check, used, now);
    let mut after = blueprint.clone();
    let done = match outcome {
        Outcome::Reported(report) => take_report(&mut after, report, tree),
        Outcome::Failed(why) => Err(why.clone()),
    };
    if let Err(why) = done {
        after = blueprint;
        let why = match lasted {
            Some(lasted) => format!("{why} ({lasted})"),
            None => why,
        };
        after.hold(Reason::CheckFailed { why });
    }
    Some(after)
}

fn take_report(blueprint: &mut Blueprint, report: &Report, tree: &str) -> Result<(), String> {
    let whole = blueprint.is_last_build();
    let goals = blueprint.goals.clone();
    let owed = blueprint.owed().ok_or("No step is open")?;
    let own = |all: &[(usize, &str)]| -> Vec<(usize, String)> {
        all.iter()
            .map(|(number, words)| (*number, (*words).to_owned()))
            .collect()
    };
    let (asked_criteria, asked_goals) = (own(&owed.criteria), own(&owed.goals));
    let step = blueprint.open().map_err(|e| e.message)?;
    let goals_now = if whole { goals.clone() } else { Vec::new() };
    let before = step.seen.take();
    for item in &mut step.items {
        let is_fixed = item.id.is_blocking() && matches!(item.state, ItemState::Fixed { .. });
        let mut said = report.fixes.iter().filter(|fix| fix.item == item.id);
        match (is_fixed, said.next(), said.next()) {
            (true, Some(fix), None) => {
                item.state = if fix.fixed {
                    ItemState::Resolved
                } else {
                    ItemState::Open
                };
                item.remark = Some(cut(&fix.remark)).filter(|remark| !remark.is_empty());
            }
            (true, None, _) => return Err(format!("The Checker said nothing about {}", item.id)),
            (true, Some(_), Some(_)) => {
                return Err(format!("The Checker said two things about {}", item.id));
            }
            // What it says about anything else was not asked for, and changes nothing.
            (false, ..) => {}
        }
    }
    let mut unchecked = Vec::new();
    for (what, all, asked, said) in [
        (
            "criterion",
            step.criteria.clone(),
            &asked_criteria,
            &report.criteria,
        ),
        ("goal", goals_now, &asked_goals, &report.goals),
    ] {
        for (at, criterion) in all.into_iter().enumerate() {
            let number = at + 1;
            let mut about = said.iter().filter(|one| one.number == number);
            let judged = match (about.next(), about.next()) {
                (Some(judged), None) => judged,
                // What was not asked may go unsaid. A word against it counts all the same.
                (None, _) if !asked.iter().any(|(one, _)| *one == number) => continue,
                (None, _) => return Err(format!("The Checker said nothing about {what} {number}")),
                (Some(_), Some(_)) => {
                    return Err(format!("The Checker said two things about {what} {number}"));
                }
            };
            // It has an item that is still to be fixed, or somebody let it pass.
            let is_known = step.items.iter().any(|item| {
                item.criterion.as_ref() == Some(&criterion)
                    && matches!(item.state, ItemState::Open | ItemState::Accepted)
            });
            if is_known || judged.holding == Holding::Holds {
                continue;
            }
            let how = said_of(&judged.how)?;
            match judged.holding {
                Holding::Unchecked => unchecked.push(Unchecked {
                    criterion,
                    missing: how,
                }),
                Holding::Fails | Holding::Holds => step.must_fix(how, Some(criterion), None),
            }
        }
    }
    for found in &report.breaks {
        let evidence = Evidence {
            seen: found.evidence.seen,
            how: cut(&found.evidence.how),
        };
        step.must_fix(said_of(&found.wrong)?, None, Some(evidence));
    }
    if step.blocking() > MAX_BLOCKING {
        return Err(format!("The Checker found more than {MAX_BLOCKING} things"));
    }
    step.looks += 1;
    step.look_due = !unchecked.is_empty();
    let (criteria_before, goals_before) = before
        .as_ref()
        .map_or((&[][..], &[][..]), |last| (&last.criteria, &last.goals));
    let criteria = later::holding(
        step,
        &step.criteria,
        &asked_criteria,
        &report.criteria,
        criteria_before,
    );
    let held_goals = if whole {
        later::holding(step, &goals, &asked_goals, &report.goals, goals_before)
    } else {
        Vec::new()
    };
    step.seen = Some(LastLook {
        tree: tree.to_owned(),
        whole,
        criteria,
        goals: held_goals,
    });
    let looks = step.looks;
    if !step.items.iter().any(Item::must_be_fixed) {
        if unchecked.is_empty() {
            blueprint.end_open(Ended::Passed).map_err(|e| e.message)?;
        } else {
            blueprint.hold(Reason::NotChecked { what: unchecked });
        }
    } else if looks >= LOOKS_ALONE {
        blueprint.hold(Reason::NotSettled);
    } else {
        blueprint.stage = Stage::Working;
    }
    Ok(())
}

impl Step {
    fn blocking(&self) -> usize {
        let blocking = self.items.iter().filter(|item| item.id.is_blocking());
        blocking.count()
    }

    fn must_fix(&mut self, text: String, criterion: Option<String>, evidence: Option<Evidence>) {
        self.items.push(Item {
            id: ItemId::Blocking(self.blocking() as u32 + 1),
            text,
            criterion,
            evidence,
            remark: None,
            state: ItemState::Open,
        });
    }
}

/// The words of a finding, which has to have some.
fn said_of(text: &str) -> Result<String, String> {
    let text = cut(text);
    if text.is_empty() {
        return Err("The Checker found something and did not say what".to_owned());
    }
    Ok(text)
}

/// A checker's words, as long as we keep them.
fn cut(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT).collect()
}

/// The person or the foreman answers hold number `hold`.
pub fn answer_hold(
    blueprint: &Blueprint,
    judge: Judge,
    hold: u32,
    verdict: Verdict,
    text: &str,
) -> Result<Blueprint, Refusal> {
    let mut blueprint = blueprint.clone();
    let because = match &blueprint.stage {
        Stage::Held { hold: now, because } if *now == hold => because.clone(),
        Stage::Held { .. } => {
            return Err(Refusal::conflict(
                "that hold was answered, and the blueprint is held for something else now: read it again",
            ));
        }
        _ => return Err(Refusal::conflict("this blueprint is not held any more")),
    };
    let text = at_most(text, MAX_TEXT, || {
        format!("an answer has at most {MAX_TEXT} characters")
    })?;
    let is_recheck = matches!(because, Reason::CheckFailed { .. }) && verdict == Verdict::Continue;
    if text.is_empty() && verdict != Verdict::Approve && !is_recheck {
        return Err(Refusal::invalid(
            "tell the Operator what to do next, or why not",
        ));
    }
    let approved = Ended::Approved {
        by: judge,
        text: text.clone(),
    };
    let step = blueprint.open()?;
    match (because, verdict) {
        (Reason::Declined, Verdict::Approve) => {
            for item in step.items.iter_mut().filter(|item| is_declined(item)) {
                item.state = ItemState::Accepted;
            }
            if step.look_due {
                blueprint.check();
            } else {
                blueprint.end_open(approved)?;
            }
        }
        (Reason::Declined, Verdict::Refuse) => {
            for item in step.items.iter_mut().filter(|item| is_declined(item)) {
                item.state = ItemState::Open;
            }
            blueprint.stage = Stage::Working;
        }
        (Reason::NotSettled, Verdict::Approve) => {
            for item in &mut step.items {
                if item.state == ItemState::Open {
                    item.state = ItemState::Accepted;
                }
            }
            // The last look may also have left something unchecked, and nobody has heard of that yet.
            if step.look_due {
                blueprint.check();
            } else {
                blueprint.end_open(approved)?;
            }
        }
        (Reason::CheckFailed { .. } | Reason::NotChecked { .. }, Verdict::Approve) => {
            if judge == Judge::Foreman && text.is_empty() {
                return Err(Refusal::invalid(
                    "nothing has checked all of this step: say why it may pass, or answer with continue",
                ));
            }
            blueprint.end_open(approved)?;
        }
        (Reason::CheckFailed { .. }, Verdict::Continue) => blueprint.check(),
        (Reason::NotSettled | Reason::NotChecked { .. }, Verdict::Continue) => {
            blueprint.stage = Stage::Working;
        }
        (Reason::ChangeAsked { change }, Verdict::Approve) => {
            apply(&mut blueprint, &change)?;
            blueprint.stage = Stage::Working;
        }
        (Reason::ChangeAsked { .. }, Verdict::Refuse) => blueprint.stage = Stage::Working,
        (Reason::Declined | Reason::ChangeAsked { .. }, Verdict::Continue) => {
            return Err(Refusal::conflict("answer this hold with approve or refuse"));
        }
        (
            Reason::NotSettled | Reason::CheckFailed { .. } | Reason::NotChecked { .. },
            Verdict::Refuse,
        ) => {
            return Err(Refusal::conflict(
                "answer this hold with approve or continue",
            ));
        }
    }
    Ok(blueprint)
}

/// The operator changes what is still ahead. What it is measured by right now changes only once somebody agrees.
pub fn change(blueprint: &Blueprint, wanted: &Change) -> Result<Blueprint, Refusal> {
    let mut blueprint = blueprint.clone();
    blueprint.working()?;
    let reason = filled(&wanted.reason, MAX_TEXT, || {
        format!("say in 1 to {MAX_TEXT} characters why the blueprint changes")
    })?;
    if (&wanted.goals, &wanted.criteria, &wanted.later_steps) == (&None, &None, &None) {
        return Err(Refusal::invalid("say what is to change"));
    }
    let mut changed = blueprint.clone();
    apply(&mut changed, wanted)?;
    if wanted.goals.is_none() && wanted.criteria.is_none() {
        return Ok(changed);
    }
    let change = Change {
        reason,
        ..wanted.clone()
    };
    blueprint.hold(Reason::ChangeAsked { change });
    Ok(blueprint)
}

fn apply(blueprint: &mut Blueprint, wanted: &Change) -> Result<(), Refusal> {
    if let Some(goals) = &wanted.goals {
        blueprint.goals = checked_goals(goals)?;
        blueprint.open()?.look_due = true;
    }
    if let Some(criteria) = &wanted.criteria {
        let step = blueprint.open()?;
        step.criteria = checked_criteria(step.kind, criteria)?;
        step.look_due = true;
    }
    if let Some(steps) = &wanted.later_steps {
        let kept = blueprint
            .open_step()
            .map_or(blueprint.steps.len(), |open| open + 1);
        let later = checked_steps(steps, kept)?;
        let was_last_build = blueprint.is_last_build();
        let builds = |steps: &[Step]| steps.iter().any(|step| step.kind == StepKind::Build);
        let ahead = kept.saturating_sub(1);
        let had_one = builds(&blueprint.steps[ahead..]);
        blueprint.steps.truncate(kept);
        blueprint.steps.extend(later);
        // Or nothing would ever look at the whole of what was built.
        if had_one && builds(&blueprint.steps[..ahead]) && !builds(&blueprint.steps[ahead..]) {
            return Err(Refusal::conflict(
                "this blueprint has built something, so keep a build step: the last one has the whole change checked",
            ));
        }
        // Its check now covers the whole change, and an earlier look did not.
        if blueprint.is_last_build() && !was_last_build {
            blueprint.open()?.look_due = true;
        }
    }
    Ok(())
}

pub fn stop(blueprint: &Blueprint, why: &str, now: i64) -> Result<Blueprint, Refusal> {
    if blueprint.is_over() {
        return Err(Refusal::conflict("this blueprint is over already"));
    }
    let why = filled(why, MAX_TEXT, || {
        format!("say in 1 to {MAX_TEXT} characters why it stops")
    })?;
    let mut blueprint = blueprint.clone();
    // A check that runs now is given up with it, and what it says later is not taken.
    if let (Stage::Checking { check }, Some(open)) = (&blueprint.stage, blueprint.open_step()) {
        runs::close(&mut blueprint.steps[open], *check, now);
    }
    blueprint.stage = Stage::Stopped { why };
    Ok(blueprint)
}

fn checked_goals(goals: &[String]) -> Result<Vec<String>, Refusal> {
    let goals = lines(goals, "goal")?;
    if goals.is_empty() {
        return Err(Refusal::invalid("say what the blueprint is to achieve"));
    }
    Ok(goals)
}

fn checked_criteria(kind: StepKind, criteria: &[String]) -> Result<Vec<String>, Refusal> {
    let criteria = lines(criteria, "criterion")?;
    if criteria.is_empty() && kind != StepKind::Research {
        return Err(Refusal::invalid(format!(
            "a {kind} step is checked, so it needs at least one criterion"
        )));
    }
    Ok(criteria)
}

/// `before` is how many steps stay in front of these.
fn checked_steps(steps: &[NewStep], before: usize) -> Result<Vec<Step>, Refusal> {
    if before + steps.len() > MAX_STEPS {
        return Err(Refusal::invalid(format!(
            "a blueprint has at most {MAX_STEPS} steps"
        )));
    }
    steps
        .iter()
        .map(|step| {
            Ok(Step {
                kind: step.kind,
                goal: line(&step.goal, "goal")?,
                criteria: checked_criteria(step.kind, &step.criteria)?,
                result: None,
                looks: 0,
                look_due: step.kind != StepKind::Research,
                seen: None,
                items: Vec::new(),
                checks: Vec::new(),
                handed_in: None,
                ended: None,
            })
        })
        .collect()
}

fn lines(all: &[String], what: &str) -> Result<Vec<String>, Refusal> {
    if all.len() > MAX_ENTRIES {
        return Err(Refusal::invalid(format!(
            "at most {MAX_ENTRIES} of each {what} fit in one list"
        )));
    }
    all.iter().map(|text| line(text, what)).collect()
}

fn line(text: &str, what: &str) -> Result<String, Refusal> {
    filled(text, MAX_TEXT, || {
        format!("a {what} has 1 to {MAX_TEXT} characters")
    })
}

#[cfg(test)]
#[path = "blueprints_tests.rs"]
mod tests;
