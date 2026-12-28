//! Writes the summary that the person sees on top of a channel. As for the one that foremen read, each is one question
//! to the engine, which gets no tool and no folder.

use crate::clock::now;
use crate::crew::Crew;
use crate::engines::{Runs, Work};
use crate::log::Log;
use crate::summaries::told;
use hopper_domain::channel_summaries::{Failed, MAX_TEXT, REST_MS};
use hopper_engine::{Models, Once, Used};
use hopper_store::{DueSummary, Summing};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::sync::watch;

const RULES: &str = include_str!("../prompts/channel_summary.md");
/// How often to look whether something changed or is due.
const NAP: Duration = Duration::from_secs(1);
/// How long one question may take.
const LIMIT: Duration = Duration::from_secs(5 * 60);

/// What the log calls it.
const WHAT: &str = "the summary of a channel for the person";

/// What came of writing all that was due.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Round {
    pub(crate) wrong: Vec<String>,
    pub(crate) used: Vec<Used>,
    /// When to look again though nothing changed.
    pub(crate) next: Option<i64>,
}

/// Channels whose last run failed.
pub(crate) type Failures = HashMap<i64, Failed>;

/// Writes whatever is due, one channel after another. One thread watches all channels: it knows when the next one is
/// due, and asks again after each change.
///
/// As with folding, the server does not wait for a run when it stops, so this holds on to nothing.
pub(crate) fn keep_summing(
    crew: Weak<Crew>,
    log: Arc<Log>,
    mut changed: watch::Receiver<u64>,
    stopping: watch::Receiver<bool>,
) {
    std::thread::spawn(move || {
        let mut failed = Failures::new();
        let mut next = Some(now());
        while !*stopping.borrow() {
            if next.is_some_and(|at| at <= now()) || changed.has_changed().unwrap_or(false) {
                changed.borrow_and_update();
                let round = sum_all(&crew, &mut failed, now);
                for used in round.used {
                    log.used(WHAT, &used);
                }
                for why in round.wrong {
                    log.failed(WHAT, &why);
                }
                next = round.next;
            }
            std::thread::sleep(NAP);
        }
    });
}

/// Writes until nothing is due any more.
pub(crate) fn sum_all(crew: &Weak<Crew>, failed: &mut Failures, clock: impl Fn() -> i64) -> Round {
    let mut round = Round::default();
    loop {
        let Some(running) = crew.upgrade() else {
            return round;
        };
        let due = match running.store.due_summary(failed, clock()) {
            Ok(Summing::Now(due)) => due,
            Ok(Summing::From(at)) => {
                round.next = Some(at);
                return round;
            }
            Ok(Summing::Nothing) => return round,
            Err(why) => {
                round.wrong.push(why.to_string());
                round.next = Some(clock() + REST_MS);
                return round;
            }
        };
        let asked = running.question_for_the_person(&due);
        drop(running);
        let written = asked.and_then(|ask| {
            let (answer, used) = ask();
            round.used.extend(used);
            said(answer?)
        });
        let Some(running) = crew.upgrade() else {
            return round;
        };
        let kept = written.and_then(|says| {
            let kept = running.store.keep_summary(&due, &says, clock());
            kept.map_err(|why| why.to_string())
        });
        let id = due.conversation;
        match kept {
            Ok(()) => {
                failed.remove(&id);
            }
            Err(why) => {
                round.wrong.push(why);
                let before = failed.get(&id).copied();
                failed.insert(id, Failed::again(before, due.newest, clock()));
            }
        }
    }
}

impl Crew {
    /// The engine and all that it is asked, so that nothing else is held on to while it works.
    fn question_for_the_person(
        &self,
        due: &DueSummary,
    ) -> Result<impl FnOnce() -> (Result<Value, String>, Vec<Used>) + use<>, String> {
        // The model for summaries is one of the engine that works as the foreman there.
        let name = self.machine.engine_for(&due.worksite, Work::Foreman);
        let engine = self.machine.engine_afresh(&name)?.check()?.engine;
        let models = self.models(&due.worksite, (&name, engine.as_ref()), Runs::Summary)?;
        let once = question(due, models);
        Ok(move || {
            let answered = engine.run_once(&once);
            (answered.answer.map_err(|e| e.to_string()), answered.used)
        })
    }
}

/// What the engine is asked for a summary.
fn question(due: &DueSummary, models: Models) -> Once {
    Once {
        prompt: prompt(due),
        schema: schema(),
        cwd: None,
        limit: LIMIT,
        models,
    }
}

/// Reads an answer. Whether what it says is any good is checked where it is kept.
fn said(answer: Value) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Said {
        summary: String,
    }
    serde_json::from_value(answer)
        .map(|said: Said| said.summary)
        .map_err(|_| "the answer does not have the form that was asked for".to_owned())
}

fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {"summary": {"type": "string", "maxLength": MAX_TEXT}},
        "required": ["summary"],
        "additionalProperties": false,
    })
}

fn prompt(due: &DueSummary) -> String {
    let mut text = format!("{RULES}\n# The newest posts of #{}\n", due.channel);
    for post in &due.posts {
        write!(text, "\n{}\n", told(post)).expect("a string");
    }
    text
}
