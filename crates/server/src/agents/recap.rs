//! Where an agent stands, from Hopper's own records.

use super::Running;
use crate::App;
use crate::answer::ApiError;
use hopper_domain::blueprints::{Reason, Stage};
use hopper_domain::fleet::{JobLevel, Status};
use hopper_domain::recap::{self, Section};
use hopper_domain::tickets::TicketState;
use hopper_domain::{AgentId, Caller, FloorId, WorksiteKey, deliveries, summaries};
use hopper_engine::{Role, tools as offered};
use hopper_protocol::{Agent, Blueprint, JobRef, Person, Ticket};
use hopper_store::{EntrySearch, Store, StoreError, TicketFilter};

const BEFORE: &str =
    "This is how things stand now. Where you remember it differently, this is right.";
const AFTER_FOREMAN: &str = "What the person settled is in the tickets and the notes. Read a ticket again before you act on it.";
const AFTER_OPERATOR: &str = "Read your ticket and its posts again before you go on.";

/// `None` when there is nothing to say.
pub(super) fn of(app: &App, running: &Running) -> Result<Option<String>, ApiError> {
    let (sections, after) = match &running.caller {
        Caller::Foreman { agent, floor } => {
            let worksite = app.store.agent(agent)?.worksite;
            let who = (agent, floor, &worksite);
            (foreman(app, &running.caller, who)?, AFTER_FOREMAN)
        }
        Caller::Operator {
            agent, worksite, ..
        } => (
            operator(app, &running.caller, agent, worksite)?,
            AFTER_OPERATOR,
        ),
        Caller::Human => return Ok(None),
    };
    debug_assert!(
        sections
            .iter()
            .all(|section| is_offered(running.role(), section.tool))
    );
    let stands = recap::recap(BEFORE, &sections, after);
    let said = channels(&app.store, &running.caller)?;
    let both: Vec<String> = stands.into_iter().chain(said).collect();
    Ok((!both.is_empty()).then(|| both.join("\n\n")))
}

const IN_CHANNELS: &str = "What the person and the Foremen of this worksite said in its channels, summed up. The newest \
     posts are not in it: read_posts shows them, and opens any other by its number.";

/// The summaries of the channels, for a foreman. An operator talks in tickets.
fn channels(store: &Store, caller: &Caller) -> Result<Option<String>, StoreError> {
    let Caller::Foreman { agent, .. } = caller else {
        return Ok(None);
    };
    let all = store.summaries(&store.agent(agent)?.worksite)?;
    let all: Vec<_> = all
        .into_iter()
        .map(|(name, summary)| (name, summary.through_number, summary.text))
        .collect();
    Ok(summaries::told(&all).map(|said| format!("{IN_CHANNELS}\n\n{said}")))
}

fn is_offered(role: Role, tool: &str) -> bool {
    offered::of(role).iter().any(|offered| offered.name == tool)
}

fn section(heading: &'static str, tool: &'static str, lines: Vec<String>) -> Section {
    Section {
        heading,
        tool,
        lines,
        more: 0,
    }
}

fn foreman(
    app: &App,
    caller: &Caller,
    (agent, floor, worksite): (&AgentId, &FloorId, &WorksiteKey),
) -> Result<Vec<Section>, ApiError> {
    let store = &app.store;
    let filter = TicketFilter {
        worksite: Some(worksite.clone()),
        ..TicketFilter::default()
    };
    let mut tickets = store.tickets(caller, &filter)?.tickets;
    // What is under way before what waits its turn. Within a state they keep their order.
    tickets.sort_by_key(|ticket| {
        std::cmp::Reverse(TicketState::ALL.iter().position(|s| *s == ticket.state))
    });
    let blueprints = store.blueprints(Some(worksite), None, false)?;
    let jobs = app.crew.jobs(worksite)?;
    let jobs = jobs
        .iter()
        .filter_map(|(agent, status)| job(agent, *status, &tickets, &blueprints));

    let held = blueprints.iter().rev().filter_map(|blueprint| {
        let Stage::Held { because, .. } = &blueprint.blueprint.stage else {
            return None;
        };
        let whose = name(&blueprint.operator).unwrap_or_default();
        Some(format!(
            "{whose}, {}: {}",
            step(blueprint),
            held_because(because)
        ))
    });

    let notes = |standing_rules_only| {
        let search = EntrySearch {
            standing_rules_only,
            limit: Some(hopper_domain::scratchpad::MAX_LIMIT),
            ..EntrySearch::default()
        };
        store.search_entries(caller, floor, &search)
    };
    let note = |entry: &hopper_protocol::Entry| format!("[{}] {}", entry.id, entry.text);
    let rules = notes(true)?;
    let newest = notes(false)?;
    let news = store.unread(agent)?;
    let news = (!news.is_empty()).then(|| deliveries::count_line(&news));

    Ok(vec![
        Section {
            more: rules.more,
            ..section(
                "Standing rules",
                "search_notes",
                rules.entries.iter().map(note).collect(),
            )
        },
        section("Held blueprints", "read_blueprint", held.collect()),
        section("Jobs", "list_jobs", jobs.collect()),
        section(
            "Tickets that are not closed",
            "list_tickets",
            tickets.iter().map(ticket).collect(),
        ),
        section("Not read yet", "read_posts", news.into_iter().collect()),
        Section {
            more: newest.more,
            ..section(
                "Newest notes",
                "search_notes",
                newest
                    .entries
                    .iter()
                    .filter(|e| !e.standing_rule)
                    .map(note)
                    .collect(),
            )
        },
    ])
}

fn operator(
    app: &App,
    caller: &Caller,
    agent: &AgentId,
    worksite: &WorksiteKey,
) -> Result<Vec<Section>, ApiError> {
    let store = &app.store;
    let filter = TicketFilter {
        worksite: Some(worksite.clone()),
        ..TicketFilter::default()
    };
    let me = store.agent(agent)?.person;
    let mine = |job: &JobRef| matches!(&me, Person::Operator { job: own, .. } if own.id == job.id);
    let tickets = store.tickets(caller, &filter)?.tickets;
    let own = tickets.iter().filter_map(|ticket| {
        let how = match ticket.state {
            _ if ticket.assigned_to.as_ref().is_some_and(mine) => {
                "assigned to you, not claimed yet"
            }
            TicketState::Claimed if ticket.holder.as_ref() == Some(&me) => "you hold it",
            TicketState::Blocked if ticket.holder.as_ref() == Some(&me) => {
                "you hold it, and it is blocked"
            }
            TicketState::Done if ticket.done_by.as_ref() == Some(&me) => "you finished it",
            _ => return None,
        };
        Some(format!(
            "ticket {} {}: {how}{}",
            ticket.number,
            ticket.title,
            links(ticket)
        ))
    });

    let mut blueprint = Vec::new();
    for filed in store.blueprints(None, Some(agent), false)? {
        let stage = match &filed.blueprint.stage {
            Stage::Held { because, .. } => held_because(because),
            stage => stands(stage).to_owned(),
        };
        blueprint.push(format!("{}: {stage}", step(&filed)));
        blueprint.push(format!("its goals: {}", filed.blueprint.goals.join("; ")));
        let open = filed
            .blueprint
            .open_step()
            .map(|open| &filed.blueprint.steps[open]);
        let items = open.into_iter().flat_map(|open| &open.items);
        let items = items.filter(|item| item.must_be_fixed());
        blueprint.extend(items.map(|item| {
            let seen = item.evidence.as_ref().map(|evidence| evidence.seen);
            let seen = seen.map_or(String::new(), |seen| format!(" ({seen})"));
            format!("{}{seen} is not answered: {}", item.id, item.finding())
        }));
    }

    Ok(vec![
        section("Your tickets", "read_ticket", own.collect()),
        section("Your blueprint", "read_blueprint", blueprint),
    ])
}

fn name(person: &Person) -> Option<&str> {
    match person {
        Person::Operator { job, .. } => Some(&job.name),
        Person::Human | Person::Program | Person::Foreman { .. } => None,
    }
}

fn ticket(ticket: &Ticket) -> String {
    let state = ticket.state.as_str();
    let who = match (&ticket.holder, &ticket.done_by, &ticket.assigned_to) {
        (Some(holder), _, _) => format!(", held by {}", name(holder).unwrap_or("the person")),
        (None, Some(by), _) => format!(", finished by {}", name(by).unwrap_or("the person")),
        (None, None, Some(job)) => format!(", assigned to {}", job.name),
        (None, None, None) => String::new(),
    };
    let labels = ticket
        .labels
        .iter()
        .map(|label| format!(", {}", label.name));
    let labels: String = labels.collect();
    let waits: Vec<String> = ticket.open_waits.iter().map(ToString::to_string).collect();
    let waits = match waits.as_slice() {
        [] => String::new(),
        waits => format!(", waits for {}", waits.join(" ")),
    };
    format!(
        "{} {state}{who}{waits}{labels}{}: {}",
        ticket.number,
        links(ticket),
        ticket.title
    )
}

fn links(ticket: &Ticket) -> String {
    match (&ticket.pull, &ticket.branch) {
        (Some(pull), _) => format!(", pull request {pull}"),
        (None, Some(branch)) => format!(", branch {branch}"),
        (None, None) => String::new(),
    }
}

fn job(
    agent: &Agent,
    status: Status,
    tickets: &[Ticket],
    blueprints: &[Blueprint],
) -> Option<String> {
    let name = name(&agent.person)?;
    let status = status.as_str();
    let of = |which: &dyn Fn(&Ticket) -> bool| {
        let numbers = tickets
            .iter()
            .filter(|t| which(t))
            .map(|t| t.number.to_string());
        numbers.collect::<Vec<_>>().join(" ")
    };
    let holds = of(&|t| t.holder.as_ref() == Some(&agent.person));
    let assigned = of(&|t| t.assigned_to.as_ref().is_some_and(|job| job.name == name));
    let holds = match holds.as_str() {
        "" => "holds no ticket".to_owned(),
        holds => format!("holds {holds}"),
    };
    let assigned = match assigned.as_str() {
        "" => String::new(),
        assigned => format!(", was assigned {assigned}"),
    };
    let blueprint = blueprints
        .iter()
        .find(|blueprint| blueprint.operator == agent.person);
    let blueprint = blueprint.map_or(String::new(), |blueprint| {
        format!("; its blueprint is {}", stands(&blueprint.blueprint.stage))
    });
    let level = match agent.level {
        None | Some(JobLevel::Default) => String::new(),
        Some(level) => format!(", level {level}"),
    };
    Some(format!(
        "{name}: {status}{level}, {holds}{assigned}{blueprint}"
    ))
}

fn step(blueprint: &Blueprint) -> String {
    let steps = blueprint.blueprint.steps.len();
    match blueprint.blueprint.open_step() {
        Some(open) => format!(
            "step {} of {steps} ({})",
            open + 1,
            blueprint.blueprint.steps[open].goal
        ),
        None => format!("the end of its {steps} steps"),
    }
}

fn stands(stage: &Stage) -> &'static str {
    match stage {
        Stage::Working => "being worked on",
        Stage::Checking { .. } => "being checked",
        Stage::Held { .. } => "held",
        Stage::Finished => "finished",
        Stage::Stopped { .. } => "stopped",
    }
}

fn held_because(reason: &Reason) -> String {
    match reason {
        Reason::Declined => {
            "held, because its Operator declined what the Checker wants fixed".into()
        }
        Reason::NotSettled => {
            "held, because the Checker still finds something after several looks".into()
        }
        Reason::CheckFailed { why } => format!("held, because the check gave no result: {why}"),
        Reason::NotChecked { .. } => "held, because the Checker could not check all of it".into(),
        Reason::ChangeAsked { .. } => {
            "held, because its Operator wants to change the blueprint".into()
        }
    }
}
