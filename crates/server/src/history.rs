//! What an agent reads about those who worked in its worksite before: find_jobs and get_transcript.

use crate::answer::ApiError;
use crate::clock::day;
use crate::crew::Crew;
use hopper_domain::fleet::{FOREMAN, check_job_search};
use hopper_domain::{AgentId, Caller, Refusal};
use hopper_engine::tools::FindJobs;
use hopper_store::{PastForeman, Store, Work};
use serde_json::{Value, json};

/// How much of what a Job said is shown in its line.
const LINE: usize = 200;
/// How many earlier Foremen are named at once.
const FOREMEN: usize = 5;

pub(crate) fn find_jobs(
    store: &Store,
    caller: &Caller,
    wanted: &FindJobs,
) -> Result<String, ApiError> {
    let limit = check_job_search(wanted.words.as_deref(), wanted.limit)?;
    let (found, more) = store.find_jobs(caller, wanted.words.as_deref(), limit)?;
    if found.is_empty() {
        return Ok(match wanted.words {
            Some(_) => "No Job here matches those words. Try others, or none for the newest.",
            None => "There has been no Job here yet.",
        }
        .to_owned());
    }
    let jobs: Vec<Value> = found.iter().map(line).collect();
    let mut said = json!({ "jobs": jobs });
    if more > 0 {
        said["more"] = json!(format!("{more} more: raise limit, or use other words"));
    }
    Ok(said.to_string())
}

/// From when to when, in days.
fn ran(from: i64, until: Option<i64>) -> String {
    match until {
        Some(until) => format!("{} to {}", day(from), day(until)),
        None => format!("open since {}", day(from)),
    }
}

fn line(work: &Work) -> Value {
    let tickets: Vec<String> = work
        .tickets
        .iter()
        .map(|ticket| {
            let state = match &ticket.closed_as {
                Some(how) => format!("closed as {how}"),
                None => ticket.state.clone(),
            };
            format!("{} {} ({state})", ticket.number, ticket.title)
        })
        .collect();
    let mut line = json!({
        "job": work.job.name,
        "id": work.job.id,
        "ran": ran(work.job.opened_at, work.job.closed_at),
        "tickets": tickets,
    });
    if let Some(branch) = &work.branch {
        line["branch"] = json!(branch);
    }
    if let Some(pull) = &work.pull {
        line["pull"] = json!(pull);
    }
    if let Some(did) = &work.did {
        let words = did.split_whitespace().collect::<Vec<_>>().join(" ");
        line["did"] = json!(match words.char_indices().nth(LINE) {
            Some((end, _)) => format!("{}…", &words[..end]),
            None => words,
        });
    }
    line
}

/// The file of the latest conversation of one Job, or of one Foreman.
pub(crate) fn transcript(
    store: &Store,
    crew: &Crew,
    caller: &Caller,
    of: &str,
) -> Result<String, ApiError> {
    let of = of.trim();
    let foremen = store.past_foremen(caller)?;
    if of.eq_ignore_ascii_case(FOREMAN) {
        let Some((newest, earlier)) = foremen.split_first() else {
            return Err(Refusal::not_found("there has been no Foreman here yet").into());
        };
        let mut said = file(crew, &newest.agent, "the Foreman")?;
        said.push_str(&earlier_ones(earlier));
        return Ok(said);
    }
    if let Some(one) = foremen.iter().find(|one| one.agent.as_str() == of) {
        let who = format!("the Foreman of {}", ran(one.began_at, one.ended_at));
        return file(crew, &one.agent, &who);
    }
    let jobs = store.past_jobs(caller)?;
    let by_id = jobs.iter().find(|job| job.id.as_str() == of);
    let named: Vec<_> = match by_id {
        Some(job) => vec![job],
        None => jobs
            .iter()
            .filter(|job| job.name.eq_ignore_ascii_case(of))
            .collect(),
    };
    match named[..] {
        [job] => file(
            crew,
            &job.agent,
            &format!("Job {} ({})", job.name, job.id.as_str()),
        ),
        [] => Err(Refusal::not_found(
            "no Job or Foreman here has that name or id: find_jobs shows the Jobs",
        )
        .into()),
        _ => {
            let each: Vec<String> = named
                .iter()
                .map(|job| {
                    format!(
                        "{} ({})",
                        job.id.as_str(),
                        ran(job.opened_at, job.closed_at)
                    )
                })
                .collect();
            Err(Refusal::conflict(format!(
                "several Jobs here have had that name: hand over the id of the one you mean, {}",
                each.join(" or ")
            ))
            .into())
        }
    }
}

fn file(crew: &Crew, agent: &AgentId, who: &str) -> Result<String, ApiError> {
    Ok(match crew.conversation_file(agent)? {
        Some(path) => format!(
            "The latest conversation of {who} is in this file:\n{}\nSearch in it and do not read it whole. Its lines \
             can be very long, so print a little around each match, such as with grep -oiE '.{{0,200}}word.{{0,200}}'.",
            path.display()
        ),
        None => format!(
            "There is no file of the latest conversation of {who}: nothing was written yet, or it is gone. Hopper \
             deletes none, but the program that ran the agent may clear its own away."
        ),
    })
}

fn earlier_ones(earlier: &[PastForeman]) -> String {
    if earlier.is_empty() {
        return String::new();
    }
    let named: Vec<String> = earlier
        .iter()
        .take(FOREMEN)
        .map(|one| {
            format!(
                "{} ({})",
                one.agent.as_str(),
                ran(one.began_at, one.ended_at)
            )
        })
        .collect();
    let more = match earlier.len().saturating_sub(FOREMEN) {
        0 => String::new(),
        more => format!(", and {more} before them"),
    };
    format!(
        "\nEarlier Foremen here, whose id you can hand over: {}{more}.",
        named.join(", ")
    )
}
