//! Does what an agent's tool call says, as that agent. A call that is sent again does nothing twice: what it writes
//! carries a key made from the session and the call.

use super::{ONLY_SOME_FOLDERS, outbox, posts, walkthroughs};
use crate::answer::ApiError;
use crate::clock::day;
use crate::history;
use crate::{App, now, random};
use hopper_domain::blueprints::{ItemAnswer, Spent, Stage};
use hopper_domain::fleet::Status;
use hopper_domain::routines::{Zones, shown};
use hopper_domain::tickets::BlueprintDuty;
use hopper_domain::{Caller, FloorId, SessionId, WorksiteKey};
use hopper_engine::tools::{self as offered, Call, HoldReply, Reply, Where};
use hopper_engine::wire::ToolResult;
use hopper_protocol::{
    ActOnBlueprint, Agent, AgentState, AssignTicket, Blueprint, FileTicket, OpenJob, Person,
    Routine, TicketAction, WritePost,
};
use hopper_store::{
    AgentRecord, EntrySearch, SetRoutine, Store, TicketFilter, WriteEntry, call_key,
};
use serde::Serialize;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

/// How many answers are kept for calls that come again.
const KEPT: usize = 200;

type Slot = Arc<Mutex<Option<ToolResult>>>;

/// Calls that start or end programs, that move a blueprint on, or that take a routine or a text away. A key in the store cannot
/// tell that they were made before, so one that comes again waits for the first and gets its answer. After a restart of
/// the server the rules have to do: a name is taken, a job is closed.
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
            | Call::RemoveRoutine(_)
            | Call::FileBlueprint(_)
            | Call::ChangeBlueprint(_)
            | Call::AnswerHold(_)
            | Call::StopBlueprint(_)
            | Call::TakeBackOutboxText(_)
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
        Call::FindJobs(wanted) => history::find_jobs(store, caller, &wanted),
        Call::GetTranscript(of) => history::transcript(store, crew, caller, &of),
        Call::ListRoutines => {
            let all = store.routines(caller, &worksite)?.routines;
            let zones = crew.machine.zones();
            Ok(text(
                &all.iter()
                    .map(|one| routine(one, zones))
                    .collect::<Vec<_>>(),
            ))
        }
        Call::SetRoutine(wanted) => {
            let wanted = SetRoutine {
                name: wanted.name,
                words: wanted.words,
                channel: wanted.channel,
                days: wanted.days,
                time: wanted.time,
                zone: wanted.zone,
                on: wanted.on,
            };
            let zones = crew.machine.zones();
            let set = store.set_routine(caller, &worksite, &wanted, zones, now())?;
            let next = match set.next_at {
                Some(_) => {
                    "Tell the person its days, its time, its time zone and when it runs next."
                }
                None => "It is switched off.",
            };
            Ok(format!("Set: {}\n{next}", routine(&set, zones)))
        }
        Call::RemoveRoutine(name) => {
            store.remove_routine_named(caller, &worksite, &name, now())?;
            Ok("Taken away.".to_owned())
        }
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
            let looks = crew.looks(caller, &blueprint);
            // The runs in the blueprint itself say what tokens they took, which is for the person.
            for step in &mut blueprint.blueprint.steps {
                step.checks.clear();
            }
            Ok(text(&ReadBlueprint {
                blueprint: &blueprint,
                looks,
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
        Call::EndStep(_) => Err(ApiError::internal("a step that nobody waits for")),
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
        Call::MakeWalkthrough(wanted) => {
            walkthroughs::make(store, crew.machine.as_ref(), caller, &wanted, &key)
        }
        Call::FindWalkthroughs(wanted) => walkthroughs::find(store, caller, &worksite, wanted),
        Call::ReadWalkthrough(wanted) => walkthroughs::read(store, caller, &worksite, &wanted),
        Call::CommentOnWalkthrough(wanted) => {
            walkthroughs::comment(store, caller, &worksite, wanted, key)
        }
        Call::FileOutboxText(wanted) => outbox::file(
            store,
            crew.machine.as_ref(),
            caller,
            &worksite,
            (&wanted, &key),
        ),
        Call::ReadOutboxText(wanted) => outbox::read(store, caller, &worksite, wanted),
        Call::TakeBackOutboxText(number) => {
            store.take_back_text(caller, &worksite, number, now())?;
            Ok(format!(
                "{number} is taken back, and nobody can send it any more."
            ))
        }
    }
}

/// A blueprint as an agent reads it.
#[derive(Serialize)]
struct ReadBlueprint<'a> {
    #[serde(flatten)]
    blueprint: &'a Blueprint,
    /// How long each run of a check took, or has taken. For a foreman also the longest calls, and
    /// the file that says what was done in it.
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
        Stage::Checking { .. } => "The open step is being checked.".to_owned(),
        Stage::Held { .. } => {
            "The blueprint is held until your Foreman answers. It was told, so do not ask it as well. End your turn: \
             the answer starts the next one."
                .to_owned()
        }
        Stage::Finished => "The blueprint is finished, so finish its tickets.".to_owned(),
        Stage::Stopped { .. } => "The blueprint is over.".to_owned(),
    }
}

/// What a foreman needs to know of a job.
fn job(agent: &Agent, status: Status, blueprints: &[Blueprint]) -> Option<serde_json::Value> {
    let Person::Operator { job, .. } = &agent.person else {
        return None;
    };
    // With what goes with the state, such as the line that a dialog shows. What a start waits for is for the person.
    let mut operator = match &agent.state {
        AgentState::Starting { .. } => json!({}),
        state => json!(state),
    };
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

/// A routine as a foreman reads it, with times as the clocks of its zone show them.
fn routine(routine: &Routine, zones: &dyn Zones) -> serde_json::Value {
    let clock = |at: i64| {
        let ahead = zones.offset(&routine.zone, at).unwrap_or(0);
        let (weekday, time) = shown(at, ahead);
        format!("{weekday}, {} at {time}", day(at + ahead))
    };
    let mut line = json!({
        "name": routine.name,
        "words": routine.words,
        "channel": routine.channel,
        "days": routine.days,
        "time": routine.time,
        "zone": routine.zone,
        "on": routine.next_at.is_some(),
        "next_run": routine.next_at.map(clock),
        "last_run": routine.last_run_at.map(clock),
    });
    if routine.channel_archived {
        line["paused"] = json!("its channel is archived");
    }
    line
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
    use hopper_domain::{AgentId, JobId};
    use hopper_protocol::JobRef;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    #[test]
    fn what_a_start_waits_for_is_not_told_to_a_foreman() {
        let agent = |state| Agent {
            person: Person::Operator {
                agent_id: AgentId::mint(2),
                floor_id: FloorId::mint(1),
                job: JobRef {
                    id: JobId::mint(1),
                    name: "kestrel".into(),
                },
            },
            worksite: WorksiteKey::parse("/work/repo").expect("a worksite"),
            conversation_id: 1,
            state,
            since: None,
            holds: Vec::new(),
            copy: None,
            level: None,
            checking: None,
            outdated: false,
        };
        let told = |state, status| {
            let line = job(&agent(state), status, &[]).expect("a job");
            line["operator"].clone()
        };
        for line in [Some("Running a command.".to_owned()), None] {
            let state = AgentState::Starting { line };
            let said = told(state, Status::Starting);
            assert_eq!(said, json!({ "state": "starting" }));
        }
        // What an engine says at its terminal still goes with its state.
        let state = AgentState::Failed {
            line: "No sign-in".into(),
        };
        let said = told(state, Status::Error);
        assert_eq!(said, json!({ "state": "error", "line": "No sign-in" }));
    }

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
