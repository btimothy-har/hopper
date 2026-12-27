//! Does what an agent's tool call says, as that agent. A call that is sent again does nothing twice: what it writes
//! carries a key made from the session and the call.

use super::{ONLY_SOME_FOLDERS, posts};
use crate::answer::ApiError;
use crate::{App, now, random};
use hopper_domain::blueprints::{ItemAnswer, Spent, Stage};
use hopper_domain::fleet::Status;
use hopper_domain::tickets::BlueprintDuty;
use hopper_domain::{Caller, FloorId, SessionId, WorksiteKey};
use hopper_engine::tools::{self as offered, Call, HoldReply, Reply, Where};
use hopper_engine::wire::ToolResult;
use hopper_protocol::{
    ActOnBlueprint, Agent, AssignTicket, Blueprint, FileTicket, OpenJob, Person, TicketAction,
    WritePost,
};
use hopper_store::{AgentRecord, EntrySearch, Store, TicketFilter, WriteEntry, call_key};
use serde::Serialize;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

/// How many answers are kept for calls that come again.
const KEPT: usize = 200;

type Slot = Arc<Mutex<Option<ToolResult>>>;

/// Calls that start or end programs, or that move a blueprint on. A key in the store cannot tell that they were made
/// before, so one that comes again waits for the first and gets its answer. After a restart of the server the rules
/// have to do: a name is taken, a job is closed.
#[derive(Default)]
pub(crate) struct Calls(Mutex<VecDeque<(String, Slot)>>);

impl Calls {
    fn once(
        &self,
        key: &str,
        work: impl FnOnce() -> Result<ToolResult, ApiError>,
    ) -> Result<ToolResult, ApiError> {
        let slot = {
            let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            match known.iter().find(|(one, _)| one == key) {
                Some((_, slot)) => Arc::clone(slot),
                None => {
                    let slot = Slot::default();
                    known.push_back((key.to_owned(), Arc::clone(&slot)));
                    if known.len() > KEPT {
                        known.pop_front();
                    }
                    slot
                }
            }
        };
        let mut answer = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(answer) = answer.as_ref() {
            return Ok(answer.clone());
        }
        Ok(answer.insert(work()?).clone())
    }
}

/// Who called.
pub(super) struct From<'a> {
    pub session: &'a SessionId,
    pub caller: &'a Caller,
    pub call: &'a str,
    pub by_subagent: bool,
}

pub(super) fn run(app: &App, from: &From<'_>, wanted: Call) -> Result<ToolResult, ApiError> {
    let is_done_once = matches!(
        wanted,
        Call::OpenJob(_)
            | Call::ReopenJob(_)
            | Call::CloseJob(_)
            | Call::FileBlueprint(_)
            | Call::EndStep(_)
            | Call::ChangeBlueprint(_)
            | Call::AnswerHold(_)
            | Call::StopBlueprint(_)
    );
    let work = || match act(app, from, wanted) {
        Ok(text) => Ok(ToolResult {
            text,
            failed: false,
        }),
        // For the agent, which can do something about it. Anything else is ours, and the session asks again.
        Err(error) => Ok(ToolResult {
            text: error.into_words()?,
            failed: true,
        }),
    };
    if is_done_once {
        app.calls.once(&call_key(from.session, from.call), work)
    } else {
        work()
    }
}

fn act(app: &App, from: &From<'_>, wanted: Call) -> Result<String, ApiError> {
    let From {
        session,
        caller,
        call,
        ..
    } = *from;
    let (store, crew): (&Store, _) = (&app.store, &app.crew);
    let worksite = store
        .worksite_of(caller)?
        .ok_or_else(|| ApiError::internal("a session without a worksite"))?;
    let key = call_key(session, call);
    match wanted {
        Call::ListTickets(wanted) => {
            let filter = TicketFilter {
                worksite: Some(worksite),
                states: wanted.states,
                label: wanted.label,
                limit: None,
            };
            Ok(text(&store.tickets(caller, &filter)?))
        }
        Call::ReadTicket(number) => Ok(text(&store.ticket(caller, &worksite, number)?)),
        Call::FileTicket(wanted) => {
            let wanted = FileTicket {
                worksite,
                title: wanted.title,
                body: wanted.body,
                parent: wanted.parent,
                waits_for: wanted.waits_for,
                labels: wanted.labels,
                key: Some(key),
            };
            let filed = store.file_ticket(caller, &wanted, random(), now())?;
            Ok(format!("Filed as ticket {}.", filed.number))
        }
        Call::EditTicket(number, wanted) => {
            let ticket = store.edit_ticket(caller, &worksite, number, &wanted, random(), now())?;
            Ok(text(&ticket))
        }
        Call::ActOnTicket(number, wanted) => {
            let ticket =
                store.act_on_ticket_once(caller, &worksite, number, &wanted, Some(&key), now())?;
            let mut said = format!("Ticket {number} is {}.", ticket.state.as_str());
            if let (TicketAction::Claim, Caller::Operator { agent, .. }) = (wanted.action, caller) {
                // Said here because a model that read it long before the work forgets it.
                let has_none = store.blueprints(None, Some(agent), false)?.is_empty();
                match store.blueprint_duty(caller, &worksite, number)? {
                    BlueprintDuty::Owed => said.push_str(
                        " It needs a blueprint: file one with file_blueprint before you change any code. Without one \
                         you cannot finish the ticket.",
                    ),
                    BlueprintDuty::Unsaid if has_none => said.push_str(
                        " Before you change how something behaves, file a blueprint with file_blueprint: without one \
                         nobody checks your work.",
                    ),
                    _ => {}
                }
                if crew.machine.has_only_some_folders(&worksite) {
                    said.push_str(&format!("\n{ONLY_SOME_FOLDERS}"));
                }
            }
            Ok(said)
        }
        Call::ReadPosts(wanted) => posts::read(app, from, &worksite, wanted),
        Call::Post(wanted) => {
            let id = conversation(store, caller, &worksite, &wanted.at)?;
            let named = |name: &String| store.agent_named(&worksite, name).map(|agent| agent.id);
            let post = WritePost {
                text: wanted.text,
                key: Some(key),
                mentions: wanted
                    .mentions
                    .iter()
                    .map(named)
                    .collect::<Result<_, _>>()?,
                attachments: vec![],
            };
            store.write_post(caller, id, &post, now())?;
            Ok("Posted.".to_owned())
        }
        Call::ListChannels => Ok(text(&store.open_channels(caller, &worksite)?)),
        Call::ListJobs => {
            let all = crew.jobs(&worksite)?;
            let blueprints = store.blueprints(Some(&worksite), None, false)?;
            Ok(text(
                &all.iter()
                    .filter_map(|(agent, status)| job(agent, *status, &blueprints))
                    .collect::<Vec<_>>(),
            ))
        }
        Call::ReadScreen(name) => {
            let screen = crew.screen(&operator(store, &worksite, &name)?.id)?;
            Ok(match screen.trim_end() {
                "" => "Its terminal shows nothing.".to_owned(),
                screen => format!("Its terminal shows:\n\n{screen}"),
            })
        }
        Call::OpenJob(offered::OpenJob { job: name, level }) => {
            crew.open_job(
                caller,
                &OpenJob {
                    worksite,
                    name,
                    level,
                },
            )?;
            Ok(
                "It is being opened. Assign it a ticket now: it will find it when it starts."
                    .to_owned(),
            )
        }
        Call::ReopenJob(name) => {
            crew.reopen(caller, &operator(store, &worksite, &name)?.id)?;
            Ok("It is being started again.".to_owned())
        }
        Call::CloseJob(name) => {
            let job = operator(store, &worksite, &name)?.id;
            crew.check_wrapped_up(&job)?;
            let closed = crew.close(caller, &job)?;
            Ok(text(&closed.state))
        }
        Call::AssignTicket(wanted) => {
            let Person::Operator { job, .. } = operator(store, &worksite, &wanted.job)?.person
            else {
                return Err(ApiError::internal("an operator without a job"));
            };
            let to = AssignTicket {
                job_id: job.id,
                text: Some(wanted.note),
                rules: wanted.rules,
                limits: wanted.limits,
                blueprint: Some(wanted.blueprint),
                seen_holder: None,
                key: Some(key),
            };
            let hand_in = crew.hand_in(&worksite)?;
            let done =
                store.assign_ticket(caller, &worksite, wanted.number, &to, hand_in, now())?;
            Ok(if done.sent_back {
                "Assigned. The Job had this ticket before, so its Operator gets your note alone, without rules and \
                 limits. Post in the ticket what else it has to know."
            } else if done.response.assigned {
                "Assigned. You hear of what happens to it."
            } else {
                "Not assigned: somebody else holds that ticket. Read it to see who."
            }
            .to_owned())
        }
        Call::WithdrawAssignment(number) => {
            store.withdraw_assignment(caller, &worksite, number, now())?;
            Ok(format!("Ticket {number} is assigned to nobody."))
        }
        Call::WriteNote(wanted) => {
            let note = WriteEntry {
                text: wanted.text,
                evidence: wanted.evidence,
                standing_rule: wanted.standing_rule,
                key: Some(key),
            };
            let written = store.write_entry(caller, floor(caller)?, &note, now())?;
            Ok(format!("Written as note {}.", written.id))
        }
        Call::SearchNotes(wanted) => {
            let search = EntrySearch {
                text: wanted.text,
                standing_rules_only: wanted.standing_rules_only,
                with_struck: wanted.with_struck,
                limit: wanted.limit,
            };
            Ok(text(&store.search_entries(
                caller,
                floor(caller)?,
                &search,
            )?))
        }
        Call::ReadNotes(numbers) => Ok(text(&store.read_entries(
            caller,
            floor(caller)?,
            &numbers,
        )?)),
        Call::StrikeNote(offered::StrikeNote { number, reason }) => {
            store.strike_entry(caller, floor(caller)?, number, &reason, now())?;
            Ok(format!("Note {number} is struck."))
        }
        Call::ReadBlueprint(name) => {
            let mut blueprint = match (name, caller) {
                (Some(name), _) => {
                    let job = operator(store, &worksite, &name)?;
                    store.blueprint_of(caller, &job.id)?
                }
                (None, Caller::Operator { agent, .. }) => store.blueprint_of(caller, agent)?,
                (None, _) => return Err(ApiError::internal("a blueprint of nobody")),
            };
            let looks = blueprint.blueprint.looks(now());
            let runs = blueprint
                .blueprint
                .steps
                .iter()
                .flat_map(|step| &step.checks);
            // What a checker did is not for the one whose work it checked.
            let records = runs.map(|run| match caller {
                Caller::Foreman { .. } => crew.records.find(&run.record_name(blueprint.id)?),
                Caller::Operator { .. } | Caller::Human => None,
            });
            let looks: Vec<_> = looks.into_iter().zip(records.collect::<Vec<_>>()).collect();
            // The runs in the blueprint itself say what tokens they took, which is for the person.
            for step in &mut blueprint.blueprint.steps {
                step.checks.clear();
            }
            let looks = looks.into_iter().map(|(look, record)| {
                let time = look.spent.words();
                let mut look = json!({"step": look.step, "look": look.look, "time": time});
                if let Some(record) = record {
                    look["record"] = json!(record);
                }
                look
            });
            Ok(text(&ReadBlueprint {
                blueprint: &blueprint,
                looks: looks.collect(),
            }))
        }
        Call::FileBlueprint(wanted) => {
            crew.file_blueprint(caller, (&wanted.goals, &wanted.tickets, &wanted.steps))?;
            Ok("Filed. Step 1 is open.".to_owned())
        }
        Call::AnswerItems(answers) => {
            let answers: Vec<_> = answers
                .into_iter()
                .map(|reply| {
                    let answer = match reply.answer {
                        Reply::Fixed => ItemAnswer::Fixed,
                        Reply::Declined => ItemAnswer::Declined,
                    };
                    (reply.item, answer, reply.text)
                })
                .collect();
            crew.answer_items(caller, &answers)?;
            Ok("Noted. End the step again once every item has an answer.".to_owned())
        }
        // Only without a wait of its own: `super::tool` takes it otherwise.
        Call::EndStep(wanted) => {
            let mut blueprint = crew.end_step(caller, &wanted.result)?;
            while crate::waits::mode() == "memory"
                && matches!(blueprint.blueprint.stage, Stage::Checking { .. })
            {
                std::thread::sleep(std::time::Duration::from_millis(200));
                blueprint = store.blueprint(caller, blueprint.id)?;
            }
            Ok(goes_on(&blueprint))
        }
        Call::ChangeBlueprint(wanted) => Ok(goes_on(&crew.change_blueprint(caller, &wanted)?)),
        Call::AnswerHold(wanted) => {
            let job = operator(store, &worksite, &wanted.job)?;
            let blueprint = store.blueprint_of(caller, &job.id)?;
            let (hold, words) = (wanted.hold, wanted.text);
            let act = match wanted.answer {
                HoldReply::Continue => ActOnBlueprint::Continue { hold, text: words },
                HoldReply::Approve => ActOnBlueprint::Approve { hold, text: words },
                HoldReply::Refuse => ActOnBlueprint::Refuse { hold, text: words },
            };
            crew.act_on_blueprint(caller, blueprint.id, &act)?;
            Ok("Answered. The Operator hears of it.".to_owned())
        }
        Call::StopBlueprint(wanted) => {
            let job = operator(store, &worksite, &wanted.job)?;
            let blueprint = store.blueprint_of(caller, &job.id)?;
            let stop = ActOnBlueprint::Stop {
                text: wanted.reason,
            };
            crew.act_on_blueprint(caller, blueprint.id, &stop)?;
            Ok("Stopped. The Operator hears of it.".to_owned())
        }
    }
}

/// A blueprint as an agent reads it.
#[derive(Serialize)]
struct ReadBlueprint<'a> {
    #[serde(flatten)]
    blueprint: &'a Blueprint,
    /// How long each run of a check took, or has taken. For a foreman also the file that says what was done in it.
    looks: Vec<serde_json::Value>,
}

/// The check of a blueprint that runs now, in words.
fn looking(blueprint: &Blueprint) -> Option<String> {
    let looks = blueprint.blueprint.looks(now()).into_iter();
    let mut running = looks.filter(|look| matches!(look.spent, Spent::Running(_)));
    let look = running.next()?;
    let (step, number, time) = (look.step, look.look, look.spent.words());
    Some(format!("step {step}, look {number}, {time}"))
}

/// What an operator has to do now that its blueprint is where it is.
fn goes_on(blueprint: &Blueprint) -> String {
    match &blueprint.blueprint.stage {
        Stage::Working => {
            let open = blueprint.blueprint.open_step().map_or(0, |open| open + 1);
            format!("Step {open} is open.")
        }
        Stage::Checking { .. } => {
            "It is being checked. End your turn now and change no files: the result starts the next one.".to_owned()
        }
        Stage::Held { .. } => {
            "The blueprint is held until your Foreman answers. It was told, so do not ask it as well. End your turn: \
             the answer starts the next one."
                .to_owned()
        }
        Stage::Finished => "The blueprint is finished, so finish its tickets.".to_owned(),
        Stage::Stopped { .. } => "The blueprint is over.".to_owned(),
    }
}

/// What came of a step that was handed in.
pub(super) fn came_of(blueprint: &Blueprint, step: usize) -> String {
    let number = step + 1;
    let blueprint = &blueprint.blueprint;
    if blueprint
        .steps
        .get(step)
        .is_some_and(|step| step.ended.is_some())
    {
        let next = match (&blueprint.stage, blueprint.open_step()) {
            (Stage::Finished, _) | (_, None) => {
                "The blueprint is finished, so finish its tickets.".to_owned()
            }
            (_, Some(open)) => format!("Step {} is open.", open + 1),
        };
        return format!("Step {number} passed its check. {next}");
    }
    match &blueprint.stage {
        Stage::Held { .. } => format!(
            "The check of step {number} is over, and the blueprint is held until your Foreman answers. It was told, so \
             do not ask it as well. End your turn: the answer starts the next one."
        ),
        Stage::Stopped { why } => format!("Your blueprint was stopped: {why}"),
        _ => format!(
            "The check of step {number} found something. See read_blueprint, answer every open item with \
             answer_items, and end the step again."
        ),
    }
}

/// What a foreman needs to know of a job.
fn job(agent: &Agent, status: Status, blueprints: &[Blueprint]) -> Option<serde_json::Value> {
    let Person::Operator { job, .. } = &agent.person else {
        return None;
    };
    // With what goes with the state, such as the line that a dialog shows.
    let mut operator = json!(agent.state);
    operator["state"] = json!(status.as_str());
    if let Some(since) = agent.since {
        operator["for_minutes"] = json!((now() - since).max(0) / 60_000);
    }
    let mut its = blueprints.iter().filter(|one| one.operator == agent.person);
    let its = its.next();
    let mut line = json!({
        "job": job.name,
        "level": agent.level,
        "operator": operator,
        "holds": agent.holds,
        "working_copy": agent.copy,
        "blueprint": its.map(|one| &one.blueprint.stage),
    });
    if let Some(looking) = its.and_then(looking) {
        line["check"] = json!(looking);
    }
    Some(line)
}

fn operator(store: &Store, worksite: &WorksiteKey, name: &str) -> Result<AgentRecord, ApiError> {
    let found = store.agent_named(worksite, name)?;
    match found.person {
        Person::Operator { .. } => Ok(found),
        _ => Err(ApiError::invalid(
            "that names the Foreman: name one of its Jobs",
        )),
    }
}

fn floor(caller: &Caller) -> Result<&FloorId, ApiError> {
    caller
        .floor()
        .ok_or_else(|| ApiError::internal("a session without a floor"))
}

pub(super) fn conversation(
    store: &Store,
    caller: &Caller,
    worksite: &WorksiteKey,
    at: &Where,
) -> Result<i64, ApiError> {
    match at {
        Where::Ticket(number) => {
            let found = store.ticket(caller, worksite, *number)?;
            Ok(found.ticket.conversation_id)
        }
        Where::Channel(name) => Ok(store.channel(caller, worksite, name)?),
    }
}

pub(super) fn text(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("the wire shapes write as JSON")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    #[test]
    fn a_call_that_comes_again_waits_for_the_first_and_gets_its_answer() {
        let (calls, runs) = (Calls::default(), AtomicU32::new(0));
        let call = |key: &str| {
            calls.once(key, || {
                std::thread::sleep(Duration::from_millis(30));
                let n = runs.fetch_add(1, Ordering::Relaxed);
                Ok(ToolResult {
                    text: format!("run {n}"),
                    failed: false,
                })
            })
        };
        std::thread::scope(|scope| {
            let both = [(); 2].map(|()| scope.spawn(|| call("one").expect("an answer").text));
            for answer in both {
                assert_eq!(answer.join().expect("joins"), "run 0");
            }
        });
        assert_eq!(call("two").expect("an answer").text, "run 1");
        // A failure of our own is no answer, so the next one tries again.
        let broken = calls.once("three", || Err(ApiError::internal("no")));
        assert!(broken.is_err());
        assert_eq!(call("three").expect("an answer").text, "run 2");
    }
}
