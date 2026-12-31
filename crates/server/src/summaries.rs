//! Keeps the running summaries of channels. Each fold is one question to the engine, which gets no tool and no folder:
//! all that it needs is in the prompt.

use crate::clock::{day, now};
use crate::crew::Crew;
use crate::engines::{Runs, Work};
use crate::log::Log;
use hopper_domain::summaries::summary;
use hopper_engine::Once;
use hopper_protocol::{Person, Post};
use hopper_store::DueFold;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::fmt::Write;
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::sync::watch;

const RULES: &str = include_str!("../prompts/summary.md");
/// How often to look whether something changed.
const NAP: Duration = Duration::from_secs(1);
/// How long one question may take.
const LIMIT: Duration = Duration::from_secs(5 * 60);
/// How long a channel is left alone after a fold that failed.
const REST_MS: i64 = 10 * 60 * 1000;

/// Channels whose last fold failed, and when to try them again.
pub(crate) type Resting = HashMap<i64, i64>;

/// Folds whatever is due, one channel after another, at the start and after each change.
///
/// The server does not wait for a fold when it stops. So this holds on to nothing, or the store could not be closed.
/// What was not written then is due again at the next start.
pub(crate) fn keep_folding(
    crew: Weak<Crew>,
    log: Arc<Log>,
    mut changed: watch::Receiver<u64>,
    stopping: watch::Receiver<bool>,
) {
    std::thread::spawn(move || {
        let mut resting = Resting::new();
        changed.mark_changed();
        while !*stopping.borrow() {
            let rested = resting.values().any(|until| *until <= now());
            if rested || changed.has_changed().unwrap_or(false) {
                changed.borrow_and_update();
                for why in fold_all(&crew, &mut resting, now) {
                    log.failed("the summary of a channel", &why);
                }
            }
            std::thread::sleep(NAP);
        }
    });
}

/// Folds until nothing is due any more, and answers with what went wrong.
pub(crate) fn fold_all(
    crew: &Weak<Crew>,
    resting: &mut Resting,
    clock: impl Fn() -> i64,
) -> Vec<String> {
    let mut wrong = Vec::new();
    loop {
        let at = clock();
        resting.retain(|_, until| *until > at);
        let skipped: Vec<i64> = resting.keys().copied().collect();
        let Some(running) = crew.upgrade() else {
            return wrong;
        };
        let due = match running.store.due_fold(&skipped) {
            Ok(Some(due)) => due,
            Ok(None) => return wrong,
            Err(why) => {
                wrong.push(why.to_string());
                return wrong;
            }
        };
        let asked = running.question(&due);
        drop(running);
        let written = asked.and_then(|ask| summary(&ask()?));
        let Some(running) = crew.upgrade() else {
            return wrong;
        };
        let kept = written.and_then(|text| {
            let kept = running.store.fold(&due, &text, clock());
            kept.map_err(|why| why.to_string())
        });
        if let Err(why) = kept {
            wrong.push(why);
            resting.insert(due.conversation, clock() + REST_MS);
        }
    }
}

impl Crew {
    /// The engine and all that it is asked, so that nothing else is held on to while it works.
    fn question(
        &self,
        due: &DueFold,
    ) -> Result<impl FnOnce() -> Result<String, String> + use<>, String> {
        // It is for the foreman, so whoever does the foreman's work writes it.
        let name = self.machine.engine_for(&due.worksite, Work::Foreman);
        let engine = self.machine.engine_afresh(&name)?.check()?.engine;
        let models = self.models(&due.worksite, (&name, engine.as_ref()), Runs::Summary)?;
        let once = Once {
            prompt: prompt(due),
            schema: json!({
                "type": "object",
                "properties": {"summary": {"type": "string"}},
                "required": ["summary"],
                "additionalProperties": false,
            }),
            cwd: None,
            limit: LIMIT,
            models,
        };
        Ok(move || {
            let answer = engine.run_once(&once).answer.map_err(|e| e.to_string())?;
            let said: Said = serde_json::from_value(answer)
                .map_err(|_| "the answer does not have the form that was asked for")?;
            Ok(said.summary)
        })
    }
}

#[derive(Deserialize)]
struct Said {
    summary: String,
}

fn prompt(due: &DueFold) -> String {
    let before = due.summary.as_ref().map(|summary| summary.text.as_str());
    let mut text = format!(
        "{RULES}\n# The summary of #{} so far\n\n{}\n\n# The posts after it\n",
        due.channel,
        before.unwrap_or("There is none yet.")
    );
    for post in &due.posts {
        write!(text, "\n{}\n", told(post)).expect("a string");
    }
    text
}

/// A post under a line of our own. Its text is indented, so that nothing in it looks like another such line.
pub(crate) fn told(post: &Post) -> String {
    let who = match &post.author {
        Person::Human => "the person",
        Person::Program => "Hopper",
        Person::Foreman { .. } => "the Foreman",
        Person::Operator { .. } => "an Operator",
    };
    let mut told = format!("[post {}, from {who}, {}]", post.number, day(post.at));
    for line in post.text.lines() {
        write!(told, "\n  {line}").expect("a string");
    }
    for file in &post.attachments {
        write!(told, "\n  (with a file: {})", json!(file.name)).expect("a string");
    }
    told
}
