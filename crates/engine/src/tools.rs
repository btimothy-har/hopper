//! The tools an agent gets from Hopper: their names, their words, and how a call is read. What a call does is the
//! server's business, and an adapter only passes both along.

mod offered;

pub use offered::of;

use crate::Role;
use crate::wire::{Tool, ToolCall};
use hopper_domain::blueprints::{Change, ItemId, NewStep};
use hopper_domain::fleet::JobLevel;
use hopper_domain::outbox::OutboxNumber;
use hopper_domain::routines::{Days, TimeOfDay};
use hopper_domain::tickets::{BlueprintChoice, TicketNumber, TicketState};
use hopper_domain::walkthroughs::WalkthroughNumber;
use hopper_protocol::{ActOnTicket, EditTicket};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::path::PathBuf;

/// A call that names a tool of this role and fits it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    ListTickets(ListTickets),
    ReadTicket(TicketNumber),
    FileTicket(FileTicket),
    EditTicket(TicketNumber, EditTicket),
    ActOnTicket(TicketNumber, ActOnTicket),
    ReadPosts(ReadPosts),
    Post(Post),
    ListChannels,
    FindJobs(FindJobs),
    /// Of the one that is named.
    GetTranscript(String),
    ListRoutines,
    SetRoutine(SetRoutine),
    /// By its name.
    RemoveRoutine(String),
    ListJobs,
    ReadScreen(String),
    OpenJob(OpenJob),
    ReopenJob(String),
    CloseJob(String),
    AssignTicket(AssignTicket),
    WithdrawAssignment(TicketNumber),
    WriteNote(WriteNote),
    SearchNotes(SearchNotes),
    ReadNotes(Vec<i64>),
    StrikeNote(StrikeNote),
    /// Of the job that is named, or the operator's own.
    ReadBlueprint(Option<String>),
    FileBlueprint(FileBlueprint),
    AnswerItems(Vec<ItemReply>),
    EndStep(StepResult),
    ChangeBlueprint(Change),
    AnswerHold(AnswerHold),
    StopBlueprint(StopBlueprint),
    MakeWalkthrough(MakeWalkthrough),
    FindWalkthroughs(FindWalkthroughs),
    ReadWalkthrough(ReadWalkthrough),
    CommentOnWalkthrough(CommentOnWalkthrough),
    FileOutboxText(FileOutboxText),
    ReadOutboxText(ReadOutboxText),
    TakeBackOutboxText(OutboxNumber),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileOutboxText {
    /// Has `outbox.json` in it.
    pub folder: PathBuf,
    pub to: Filing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filing {
    New(TicketNumber),
    Next(Replaced),
}

/// A version that the next one was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replaced {
    pub number: OutboxNumber,
    pub version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadOutboxText {
    pub number: OutboxNumber,
    /// Without it, the newest.
    pub version: Option<u32>,
    /// As in `ReadWalkthrough`.
    pub page: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MakeWalkthrough {
    pub ticket: TicketNumber,
    /// Has `walkthrough.json` in it.
    pub folder: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FindWalkthroughs {
    pub words: Option<String>,
    pub ticket: Option<TicketNumber>,
    pub limit: Option<usize>,
}

/// Without a stop and a file, what there is to read.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadWalkthrough {
    pub number: WalkthroughNumber,
    pub stop: Option<u32>,
    /// The path of a changed one.
    pub file: Option<String>,
    /// From 1, where an answer is too long for one.
    pub page: Option<usize>,
}

/// It answers another comment, or else says what it is about, as in `hopper_domain::walkthroughs::About`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommentOnWalkthrough {
    pub number: WalkthroughNumber,
    pub text: String,
    pub answers: Option<u32>,
    pub stop: Option<u32>,
    pub thing: Option<String>,
    pub version: Option<String>,
    pub place: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FindJobs {
    pub words: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenJob {
    pub job: String,
    pub level: Option<JobLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRoutine {
    pub name: String,
    pub words: String,
    pub channel: String,
    pub days: Days,
    pub time: TimeOfDay,
    pub zone: Option<String>,
    pub on: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileBlueprint {
    pub goals: Vec<String>,
    pub tickets: Vec<TicketNumber>,
    pub steps: Vec<NewStep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemReply {
    pub item: ItemId,
    pub answer: Reply,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Fixed,
    Declined,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerHold {
    pub job: String,
    pub hold: u32,
    pub answer: HoldReply,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldReply {
    Continue,
    Approve,
    Refuse,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopBlueprint {
    pub job: String,
    pub reason: String,
}

/// Jobs are named here and never numbered, because their names are what agents read in posts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignTicket {
    pub number: TicketNumber,
    pub job: String,
    pub note: String,
    #[serde(default)]
    pub rules: Vec<i64>,
    #[serde(default)]
    pub limits: Vec<String>,
    pub blueprint: BlueprintChoice,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteNote {
    pub text: String,
    #[serde(default)]
    pub evidence: Option<String>,
    #[serde(default)]
    pub standing_rule: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SearchNotes {
    pub text: Option<String>,
    pub standing_rules_only: bool,
    pub with_struck: bool,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrikeNote {
    pub number: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ListTickets {
    /// Without any, every state but closed.
    pub states: Vec<TicketState>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileTicket {
    pub title: String,
    pub body: String,
    #[serde(default)]
    pub parent: Option<TicketNumber>,
    #[serde(default)]
    pub waits_for: Vec<TicketNumber>,
    #[serde(default)]
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Where {
    Ticket(TicketNumber),
    Channel(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadPosts {
    /// Posts for this agent that it has not taken yet.
    New,
    /// The newest page of a conversation, or the page before a post.
    In { at: Where, before: Option<i64> },
    /// One post, whole, by its number.
    One(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub at: Where,
    pub text: String,
    /// Jobs by name, or the foreman by that word.
    pub mentions: Vec<String>,
}

/// For an operator that cannot repair it by itself: its engine may leave out a field that its session does not know.
const FROM_BEFORE_STEPS: &str = "This session began before Hopper's last upgrade and cannot name the step, so nothing \
                                 was handed in. Calling end_step again will not help. Post in your ticket that the \
                                 person has to press Restart on this Job, then end your turn.";

/// Reads a call as this role may make it. The error is for the agent that made the call.
pub fn read(role: Role, call: &ToolCall) -> Result<Call, String> {
    let known = of(role).into_iter().find(|tool| tool.name == call.name);
    let Some(tool) = known else {
        return Err("Hopper has no such tool for you.".to_owned());
    };
    if call.by_subagent && !tool.for_subagents {
        return Err(format!(
            "Only the main agent may use {}. Give it your result and let it decide.",
            tool.name
        ));
    }
    let arguments = without_blanks(&tool, call.arguments.clone());
    // A session keeps the tools that it began with, and up to 0.2 this one had no step.
    let is_old = arguments.get("result").is_some() && arguments.get("step").is_none();
    if tool.name == END_STEP && is_old {
        return Err(FROM_BEFORE_STEPS.to_owned());
    }
    match tool.name.as_str() {
        LIST_TICKETS => fits(arguments).map(Call::ListTickets),
        READ_TICKET => numbered::<Nothing>(arguments).map(|(number, _)| Call::ReadTicket(number)),
        FILE_TICKET => fits(arguments).map(Call::FileTicket),
        EDIT_TICKET => numbered(arguments).map(|(number, edit)| Call::EditTicket(number, edit)),
        ACT_ON_TICKET => numbered(arguments).map(|(number, act)| Call::ActOnTicket(number, act)),
        READ_POSTS => {
            let raw: RawRead = fits(arguments)?;
            // Its number says where it is, so a conversation beside it changes nothing.
            if let Some(post) = raw.post {
                return Ok(Call::ReadPosts(ReadPosts::One(post)));
            }
            match (raw.ticket, raw.channel, raw.before) {
                // The posts are the main agent's, and reading them here would hide them from it.
                (None, None, None) if call.by_subagent => {
                    Err("name the ticket or channel to read".to_owned())
                }
                (None, None, None) => Ok(Call::ReadPosts(ReadPosts::New)),
                (ticket, channel, before) => {
                    let at = worksite_of(ticket, channel)?;
                    Ok(Call::ReadPosts(ReadPosts::In { at, before }))
                }
            }
        }
        POST => {
            let raw: RawPost = fits(arguments)?;
            let at = worksite_of(raw.ticket, raw.channel)?;
            Ok(Call::Post(Post {
                at,
                text: raw.text,
                mentions: raw.mentions,
            }))
        }
        LIST_CHANNELS => fits::<Nothing>(arguments).map(|_| Call::ListChannels),
        FIND_JOBS => fits(arguments).map(Call::FindJobs),
        GET_TRANSCRIPT => fits(arguments).map(|Transcript { of }| Call::GetTranscript(of)),
        LIST_ROUTINES => fits::<Nothing>(arguments).map(|_| Call::ListRoutines),
        SET_ROUTINE => fits(arguments).map(Call::SetRoutine),
        REMOVE_ROUTINE => fits(arguments).map(|OneName { name }| Call::RemoveRoutine(name)),
        LIST_JOBS => fits::<Nothing>(arguments).map(|_| Call::ListJobs),
        READ_SCREEN => fits(arguments).map(|OneJob { job }| Call::ReadScreen(job)),
        OPEN_JOB => fits(arguments).map(Call::OpenJob),
        REOPEN_JOB => fits(arguments).map(|OneJob { job }| Call::ReopenJob(job)),
        CLOSE_JOB => fits(arguments).map(|OneJob { job }| Call::CloseJob(job)),
        ASSIGN_TICKET => fits(arguments).and_then(|wanted: AssignTicket| {
            if wanted.note.trim().is_empty() {
                return Err("the note is empty: say where to start".to_owned());
            }
            Ok(Call::AssignTicket(wanted))
        }),
        WITHDRAW_ASSIGNMENT => {
            numbered::<Nothing>(arguments).map(|(number, _)| Call::WithdrawAssignment(number))
        }
        WRITE_NOTE => fits(arguments).map(Call::WriteNote),
        SEARCH_NOTES => fits(arguments).map(Call::SearchNotes),
        READ_NOTES => fits(arguments).map(|Notes { numbers }| Call::ReadNotes(numbers)),
        STRIKE_NOTE => fits(arguments).map(Call::StrikeNote),
        READ_BLUEPRINT if role == Role::Operator => {
            fits::<Nothing>(arguments).map(|_| Call::ReadBlueprint(None))
        }
        READ_BLUEPRINT => fits(arguments).map(|OneJob { job }| Call::ReadBlueprint(Some(job))),
        FILE_BLUEPRINT => fits(arguments).map(Call::FileBlueprint),
        ANSWER_ITEMS => fits(arguments).map(|Replies { answers }| Call::AnswerItems(answers)),
        END_STEP => fits(arguments).map(Call::EndStep),
        CHANGE_BLUEPRINT => fits(arguments).map(Call::ChangeBlueprint),
        ANSWER_HOLD => fits(arguments).map(Call::AnswerHold),
        STOP_BLUEPRINT => fits(arguments).map(Call::StopBlueprint),
        MAKE_WALKTHROUGH => fits(arguments).map(Call::MakeWalkthrough),
        FIND_WALKTHROUGHS => fits(arguments).map(Call::FindWalkthroughs),
        READ_WALKTHROUGH => fits(arguments).map(Call::ReadWalkthrough),
        COMMENT_ON_WALKTHROUGH => fits(arguments).map(Call::CommentOnWalkthrough),
        FILE_OUTBOX_TEXT => {
            let raw: RawFiling = fits(arguments)?;
            let to = match (raw.replaces, raw.ticket) {
                // A text stays with its ticket.
                (Some(one), _) => Ok(Filing::Next(one)),
                (None, Some(ticket)) => Ok(Filing::New(ticket)),
                (None, None) => Err(
                    "name the ticket that a new text belongs to, or the version that yours replaces"
                        .to_owned(),
                ),
            };
            to.map(|to| {
                let folder = raw.folder;
                Call::FileOutboxText(FileOutboxText { folder, to })
            })
        }
        READ_OUTBOX_TEXT => fits(arguments).map(Call::ReadOutboxText),
        TAKE_BACK_OUTBOX_TEXT => {
            fits(arguments).map(|OneText { number }| Call::TakeBackOutboxText(number))
        }
        _ => unreachable!("every tool in the list is read above"),
    }
    .map_err(|why: String| format!("{} was not called: {why}", tool.name))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRead {
    ticket: Option<TicketNumber>,
    channel: Option<String>,
    before: Option<i64>,
    post: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPost {
    ticket: Option<TicketNumber>,
    channel: Option<String>,
    text: String,
    #[serde(default)]
    mentions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFiling {
    folder: PathBuf,
    ticket: Option<TicketNumber>,
    replaces: Option<Replaced>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OneText {
    number: OutboxNumber,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OneJob {
    job: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Transcript {
    of: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OneName {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Notes {
    numbers: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Replies {
    answers: Vec<ItemReply>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepResult {
    /// Counted from 1.
    pub step: usize,
    pub result: String,
}

/// Takes out the blank fields that a call does not need. Models fill in what they mean to leave out, and a
/// call should not be refused for it. An edit keeps them: there they empty a text, or take a ticket from its parent.
fn without_blanks(tool: &Tool, mut arguments: Value) -> Value {
    let is_needed = |name: &str| {
        let needed = tool.parameters["required"].as_array();
        needed.is_some_and(|all| all.iter().any(|one| one == name))
    };
    let is_blank = |value: &Value| match value {
        Value::Null => true,
        Value::String(text) => text.trim().is_empty(),
        _ => false,
    };
    if tool.name != EDIT_TICKET
        && let Some(fields) = arguments.as_object_mut()
    {
        fields.retain(|name, value| is_needed(name) || !is_blank(value));
    }
    arguments
}

fn fits<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments).map_err(|error| error.to_string())
}

/// Takes `number` out, so that what is left can be a shape that refuses fields it does not know.
fn numbered<T: DeserializeOwned>(mut arguments: Value) -> Result<(TicketNumber, T), String> {
    let number = arguments
        .as_object_mut()
        .and_then(|fields| fields.remove("number"))
        .ok_or("it needs the ticket's number")?;
    Ok((fits(number)?, fits(arguments)?))
}

fn worksite_of(ticket: Option<TicketNumber>, channel: Option<String>) -> Result<Where, String> {
    match (ticket, channel) {
        (Some(ticket), None) => Ok(Where::Ticket(ticket)),
        (None, Some(channel)) => Ok(Where::Channel(channel)),
        _ => Err("name one conversation: either a ticket or a channel".to_owned()),
    }
}

const LIST_TICKETS: &str = "list_tickets";
const READ_TICKET: &str = "read_ticket";
const FILE_TICKET: &str = "file_ticket";
const EDIT_TICKET: &str = "edit_ticket";
const ACT_ON_TICKET: &str = "act_on_ticket";
const READ_POSTS: &str = "read_posts";
const POST: &str = "post";
const LIST_CHANNELS: &str = "list_channels";
const FIND_JOBS: &str = "find_jobs";
const GET_TRANSCRIPT: &str = "get_transcript";
const LIST_ROUTINES: &str = "list_routines";
const SET_ROUTINE: &str = "set_routine";
const REMOVE_ROUTINE: &str = "remove_routine";
const LIST_JOBS: &str = "list_jobs";
const READ_SCREEN: &str = "read_screen";
const OPEN_JOB: &str = "open_job";
const REOPEN_JOB: &str = "reopen_job";
const CLOSE_JOB: &str = "close_job";
const ASSIGN_TICKET: &str = "assign_ticket";
const WITHDRAW_ASSIGNMENT: &str = "withdraw_assignment";
const WRITE_NOTE: &str = "write_note";
const SEARCH_NOTES: &str = "search_notes";
const READ_NOTES: &str = "read_notes";
const STRIKE_NOTE: &str = "strike_note";
const READ_BLUEPRINT: &str = "read_blueprint";
const FILE_BLUEPRINT: &str = "file_blueprint";
const ANSWER_ITEMS: &str = "answer_items";
const END_STEP: &str = "end_step";
const CHANGE_BLUEPRINT: &str = "change_blueprint";
const ANSWER_HOLD: &str = "answer_hold";
const STOP_BLUEPRINT: &str = "stop_blueprint";
const MAKE_WALKTHROUGH: &str = "make_walkthrough";
const FIND_WALKTHROUGHS: &str = "find_walkthroughs";
const READ_WALKTHROUGH: &str = "read_walkthrough";
const COMMENT_ON_WALKTHROUGH: &str = "comment_on_walkthrough";
const FILE_OUTBOX_TEXT: &str = "file_outbox_text";
const READ_OUTBOX_TEXT: &str = "read_outbox_text";
const TAKE_BACK_OUTBOX_TEXT: &str = "take_back_outbox_text";

#[cfg(test)]
mod tests {
    use super::*;
    use hopper_domain::tickets::CloseReason;
    use serde_json::json;

    const ROLES: [Role; 2] = [Role::Foreman, Role::Operator];

    fn call(name: &str, arguments: Value) -> ToolCall {
        ToolCall {
            call: "c1".into(),
            name: name.into(),
            arguments,
            by_subagent: false,
        }
    }

    /// Something that fits a property's schema.
    fn sample(schema: &Value) -> Value {
        if let Some(words) = schema["enum"].as_array() {
            return words[0].clone();
        }
        if let Some(examples) = schema["examples"].as_array() {
            return examples[0].clone();
        }
        match schema["type"].as_str() {
            Some("integer") | None => json!(3),
            Some("string") => json!("words"),
            Some("boolean") => json!(true),
            Some("array") => json!([sample(&schema["items"])]),
            Some("object") => {
                let fields = schema["properties"].as_object().expect("properties");
                let all = fields
                    .iter()
                    .map(|(name, field)| (name.clone(), sample(field)));
                Value::Object(all.collect())
            }
            Some(other) => panic!("no sample for {other}"),
        }
    }

    #[test]
    fn a_blueprint_is_asked_for_narrow_tests_wherever_it_is_written() {
        let tools = of(Role::Operator);
        let find = |name| tools.iter().find(|tool| tool.name == name).expect(name);
        let wanted = "How somebody else can tell that the step is done, in the ticket's own words where it has them. \
                      Name the narrowest test that shows it, not the whole suite. The Checker sees your working copy \
                      and nothing else, so never name a ticket, a post or a link. Only research may have none.";
        for (tool, steps) in [(FILE_BLUEPRINT, "steps"), (CHANGE_BLUEPRINT, "later_steps")] {
            let steps = &find(tool).parameters["properties"][steps];
            let criteria = &steps["items"]["properties"]["criteria"];
            assert_eq!(criteria["description"], wanted, "{tool}");
        }
    }

    #[test]
    fn a_session_that_cannot_name_its_step_reads_what_to_do() {
        let ends = |arguments| read(Role::Operator, &call(END_STEP, arguments));
        let old = ends(json!({"result": "I added"})).expect_err("no step");
        assert_eq!(
            old,
            "This session began before Hopper's last upgrade and cannot name the step, so nothing was handed in. \
             Calling end_step again will not help. Post in your ticket that the person has to press Restart on this \
             Job, then end your turn."
        );
        let empty = ends(json!({})).expect_err("nothing");
        assert!(empty.starts_with("end_step was not called:"), "{empty}");
    }

    #[test]
    fn every_schema_describes_what_is_read() {
        for role in ROLES {
            for tool in of(role) {
                let fields = tool.parameters["properties"]
                    .as_object()
                    .expect("properties");
                let needed: Vec<&str> = tool.parameters["required"]
                    .as_array()
                    .expect("required")
                    .iter()
                    .map(|name| name.as_str().expect("a name"))
                    .collect();
                let mut base = json!({});
                for name in &needed {
                    base[*name] = sample(&fields[*name]);
                }
                // One of two names what it is for, and neither is needed by itself.
                if (tool.name == POST && role == Role::Foreman) || tool.name == FILE_OUTBOX_TEXT {
                    base["ticket"] = json!(1);
                }
                read(role, &call(&tool.name, base.clone())).expect(&tool.name);
                for (name, schema) in fields {
                    let mut with = base.clone();
                    with[name.as_str()] = sample(schema);
                    if name == "channel" {
                        with.as_object_mut().expect("fields").remove("ticket");
                    }
                    if name == "before" {
                        with["ticket"] = json!(1);
                    }
                    read(role, &call(&tool.name, with)).unwrap_or_else(|e| panic!("{name}: {e}"));
                }
                for name in needed {
                    let mut without = base.clone();
                    without.as_object_mut().expect("fields").remove(name);
                    assert!(
                        read(role, &call(&tool.name, without)).is_err(),
                        "{} {name}",
                        tool.name
                    );
                }
            }
        }
    }

    #[test]
    fn every_action_in_the_schema_is_one() {
        for role in ROLES {
            let act = of(role)
                .into_iter()
                .find(|t| t.name == ACT_ON_TICKET)
                .expect("act");
            for action in act.parameters["properties"]["action"]["enum"]
                .as_array()
                .expect("enum")
            {
                let arguments = json!({"number": 1, "action": action, "rank": 1, "reason": CloseReason::ALL[0].as_str()});
                read(role, &call(ACT_ON_TICKET, arguments)).expect("an action");
            }
        }
    }

    #[test]
    fn a_call_that_does_not_fit_says_what_to_do() {
        let refused = |name: &str, arguments: Value| {
            read(Role::Operator, &call(name, arguments)).expect_err("refused")
        };
        assert_eq!(refused("rm", json!({})), "Hopper has no such tool for you.");
        assert!(refused(READ_TICKET, json!({})).contains("the ticket's number"));
        assert!(refused(POST, json!({"text": "hi"})).contains("either a ticket or a channel"));
        for tool in [
            LIST_CHANNELS,
            LIST_ROUTINES,
            SET_ROUTINE,
            REMOVE_ROUTINE,
            LIST_JOBS,
            OPEN_JOB,
            ASSIGN_TICKET,
            WRITE_NOTE,
            ANSWER_HOLD,
            STOP_BLUEPRINT,
        ] {
            assert!(refused(tool, json!({})).contains("no such tool"), "{tool}");
        }
        let both = json!({"text": "hi", "ticket": 1, "channel": "general"});
        assert!(refused(POST, both).contains("either a ticket or a channel"));
        assert!(refused(LIST_TICKETS, json!({"worksite": "/x"})).contains("unknown field"));
    }

    /// Models fill in what they mean to leave out.
    #[test]
    fn a_blank_field_that_is_not_needed_counts_as_left_out() {
        for role in ROLES {
            for tool in of(role) {
                let fields = tool.parameters["properties"].as_object().expect("fields");
                let needed = tool.parameters["required"].as_array().expect("needed");
                let mut base = json!({});
                for name in needed.iter().filter_map(Value::as_str) {
                    base[name] = sample(&fields[name]);
                }
                if [POST, FILE_OUTBOX_TEXT].contains(&tool.name.as_str()) {
                    base["ticket"] = json!(1);
                }
                let without = read(role, &call(&tool.name, base.clone())).expect(&tool.name);
                for (name, schema) in fields {
                    // An edit names what it changes, and a text can be emptied.
                    if !base[name.as_str()].is_null() || tool.name == EDIT_TICKET {
                        continue;
                    }
                    let blanks = match schema["type"].as_str() {
                        Some("string") => vec![json!(""), json!("  "), Value::Null],
                        _ => vec![Value::Null],
                    };
                    for blank in blanks {
                        let mut with = base.clone();
                        with[name.as_str()] = blank;
                        let with = read(role, &call(&tool.name, with));
                        assert_eq!(with.as_ref(), Ok(&without), "{} {name}", tool.name);
                    }
                }
            }
        }
        let emptied = json!({"number": 1, "body": ""});
        let Ok(Call::EditTicket(_, edit)) = read(Role::Foreman, &call(EDIT_TICKET, emptied)) else {
            panic!("an edit");
        };
        assert_eq!(edit.body.as_deref(), Some(""));
        let needed = json!({"number": 1, "text": null});
        assert!(read(Role::Operator, &call(POST, needed)).is_err());
    }

    #[test]
    fn a_routine_is_the_persons_to_ask_for_and_only_the_words_say_so() {
        let tools = of(Role::Foreman);
        for name in [SET_ROUTINE, REMOVE_ROUTINE] {
            let tool = tools.iter().find(|tool| tool.name == name).expect(name);
            let says = &tool.description;
            assert!(says.contains("Only when the person asks"), "{says}");
        }
        let wanted = json!({
            "name": "morning look", "words": "Look at the board.", "channel": "general",
            "days": ["friday", "monday"], "time": "8:00",
        });
        let Ok(Call::SetRoutine(set)) = read(Role::Foreman, &call(SET_ROUTINE, wanted.clone()))
        else {
            panic!("a routine");
        };
        assert_eq!(
            (set.time.to_string(), set.zone, set.on),
            ("08:00".into(), None, None)
        );
        for (field, wrong, says) in [
            ("time", json!("8am"), "08:00 or 17:30"),
            ("days", json!([]), "at least one day"),
            ("days", json!(["someday"]), "someday"),
        ] {
            let mut with = wanted.clone();
            with[field] = wrong;
            let why = read(Role::Foreman, &call(SET_ROUTINE, with)).expect_err("refused");
            assert!(why.contains(says), "{why}");
        }
    }

    /// Whoever did the work makes one, and anybody may say something about it. A note is a Foreman's own.
    #[test]
    fn a_foreman_and_an_operator_have_the_same_tools_for_walkthroughs() {
        let about = |role| {
            let tools = of(role).into_iter();
            let found = tools.filter(|tool| tool.name.contains("walkthrough"));
            found.collect::<Vec<Tool>>()
        };
        let all = about(Role::Foreman);
        assert_eq!((all.len(), &all), (4, &about(Role::Operator)));
        for tool in all {
            let words = format!("{} {}", tool.description, tool.parameters).to_lowercase();
            assert!(!words.contains("note"), "{words}");
        }
    }

    #[test]
    fn a_text_is_filed_for_a_ticket_or_in_the_place_of_a_version() {
        for role in ROLES {
            let found = of(role).into_iter();
            let found = found.filter(|tool| tool.name.contains("outbox"));
            assert_eq!(found.count(), 3, "{role:?}");
        }
        let filing = |mut more: Value| -> Result<Filing, String> {
            more["folder"] = json!("/tmp/x");
            match read(Role::Operator, &call(FILE_OUTBOX_TEXT, more))? {
                Call::FileOutboxText(FileOutboxText { to, .. }) => Ok(to),
                other => panic!("{other:?}"),
            }
        };
        let number = OutboxNumber(3);
        let next = Filing::Next(Replaced { number, version: 2 });
        let replaces = json!({"number": 3, "version": 2});
        assert_eq!(filing(json!({"replaces": replaces})), Ok(next));
        assert_eq!(filing(json!({"replaces": replaces, "ticket": 1})), Ok(next));
        let new = Filing::New(TicketNumber(1));
        assert_eq!(filing(json!({"ticket": 1})), Ok(new));
        let neither = filing(json!({})).expect_err("for nothing");
        assert!(neither.contains("name the ticket"), "{neither}");
        // Without it, an agent could write over what the person changed.
        let why = filing(json!({"replaces": {"number": 3}})).expect_err("from nothing");
        assert!(why.contains("version"), "{why}");
    }

    #[test]
    fn a_subagent_reads_and_never_writes() {
        for tool in of(Role::Foreman) {
            let reads = ["list_", "read_", "search_", "find_", "get_"]
                .iter()
                .any(|verb| tool.name.starts_with(verb));
            assert_eq!(tool.for_subagents, reads, "{}", tool.name);
        }
        let mut post = call(POST, json!({"ticket": 1, "text": "hi"}));
        post.by_subagent = true;
        assert!(
            read(Role::Operator, &post)
                .expect_err("refused")
                .contains("Only the main agent")
        );
        let mut mine = call(READ_POSTS, json!({}));
        assert_eq!(
            read(Role::Operator, &mine),
            Ok(Call::ReadPosts(ReadPosts::New))
        );
        mine.by_subagent = true;
        assert!(read(Role::Operator, &mine).is_err());
        let one = call(READ_POSTS, json!({"post": 7, "channel": "general"}));
        let one = read(Role::Foreman, &one);
        assert_eq!(one, Ok(Call::ReadPosts(ReadPosts::One(7))));
    }
}
