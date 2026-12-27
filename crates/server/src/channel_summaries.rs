//! Writes the summary that the person sees on top of a channel. As for the one that foremen read, each is one question
//! to the engine, which gets no tool and no folder.

use crate::clock::now;
use crate::crew::Crew;
use crate::engines::{Runs, Work};
use crate::log::Log;
use crate::summaries::told;
use hopper_domain::channel_summaries::{Failed, MAX_DECIDED, MAX_LINE, MAX_RECAP, Parts, REST_MS};
use hopper_engine::{Models, Once};
use hopper_store::{DueSummary, Summing};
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
                let (wrong, then) = sum_all(&crew, &mut failed, now);
                for why in wrong {
                    log.failed("the summary of a channel for the person", &why);
                }
                next = then;
            }
            std::thread::sleep(NAP);
        }
    });
}

/// Writes until nothing is due any more. Answers with what went wrong, and when to look again though nothing changed.
pub(crate) fn sum_all(
    crew: &Weak<Crew>,
    failed: &mut Failures,
    clock: impl Fn() -> i64,
) -> (Vec<String>, Option<i64>) {
    let mut wrong = Vec::new();
    loop {
        let Some(running) = crew.upgrade() else {
            return (wrong, None);
        };
        let due = match running.store.due_summary(failed, clock()) {
            Ok(Summing::Now(due)) => due,
            Ok(Summing::From(at)) => return (wrong, Some(at)),
            Ok(Summing::Nothing) => return (wrong, None),
            Err(why) => {
                wrong.push(why.to_string());
                return (wrong, Some(clock() + REST_MS));
            }
        };
        let asked = running.question_for_the_person(&due);
        drop(running);
        let written = asked.and_then(|ask| ask());
        let Some(running) = crew.upgrade() else {
            return (wrong, None);
        };
        let kept = written.and_then(|says| {
            let kept = running.store.keep_summary(&due, says, clock());
            kept.map_err(|why| why.to_string())
        });
        let id = due.conversation;
        match kept {
            Ok(()) => {
                failed.remove(&id);
            }
            Err(why) => {
                wrong.push(why);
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
    ) -> Result<impl FnOnce() -> Result<Parts, String> + use<>, String> {
        // The model for summaries is one of the engine that works as the foreman there.
        let name = self.machine.engine_for(&due.worksite, Work::Foreman);
        let engine = self.machine.engine_afresh(&name)?.check()?.engine;
        let models = self.models(&due.worksite, (&name, engine.as_ref()), Runs::Summary)?;
        let once = question(due, models);
        Ok(move || {
            let answer = engine.run_once(&once).answer.map_err(|e| e.to_string())?;
            parts(answer)
        })
    }
}

/// What the engine is asked for a summary.
pub(crate) fn question(due: &DueSummary, models: Models) -> Once {
    Once {
        prompt: prompt(due),
        schema: schema(),
        cwd: None,
        limit: LIMIT,
        models,
    }
}

/// Reads an answer. Whether what it says is any good is checked where it is kept.
pub(crate) fn parts(answer: Value) -> Result<Parts, String> {
    serde_json::from_value(answer)
        .map_err(|_| "the answer does not have the form that was asked for".to_owned())
}

fn schema() -> Value {
    let points = |what: &str, most: Option<usize>| {
        let mut list = json!({
            "type": "array",
            "description": what,
            "items": {
                "type": "object",
                "properties": {
                    "text": {"type": "string", "maxLength": MAX_LINE},
                    "post": {"type": "integer", "description": "The number of the one post it rests on"},
                },
                "required": ["text", "post"],
                "additionalProperties": false,
            },
        });
        if let Some(most) = most {
            list["maxItems"] = most.into();
        }
        list
    };
    json!({
        "type": "object",
        "properties": {
            "context": {"type": "string", "maxLength": MAX_LINE},
            "waiting": points("What waits on the person, oldest first", None),
            "recap": points("What happened in the newest stretch, oldest first", Some(MAX_RECAP)),
            "decided": points("What was decided and still holds, newest first", Some(MAX_DECIDED)),
        },
        "required": ["context", "waiting", "recap", "decided"],
        "additionalProperties": false,
    })
}

fn prompt(due: &DueSummary) -> String {
    let last = due.last.as_ref().map(|says| {
        serde_json::to_string_pretty(says).expect("the parts of a summary write as JSON")
    });
    let mut text = format!(
        "{RULES}\n# The summary of #{} so far\n\n{}\n\n# The posts after it\n",
        due.channel,
        last.as_deref().unwrap_or("There is none yet.")
    );
    for post in &due.posts {
        write!(text, "\n{}\n", told(post)).expect("a string");
    }
    text
}
