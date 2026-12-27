//! What a running session says to the server, and what it is told. `docs/engines.md` describes the exchange.
//!
//! A session repeats a request until it is answered, so each of these can come twice. Nothing here answers with a
//! refusal that asking again would not change, except that the session was ended.

mod posts;
mod recap;
mod tools;

pub(crate) use tools::Calls;

use crate::answer::{ApiError, Body};
use crate::sign_in::SignedIn;
use crate::{App, attachments, blocking, now, random};
use axum::Json;
use axum::extract::{DefaultBodyLimit, FromRequestParts, State};
use axum::http::request::Parts;
use axum::routing::{MethodRouter, post};
use hopper_domain::blueprints::Stage;
use hopper_domain::scratchpad::MAX_STANDING;
use hopper_domain::tickets::UpdateKind;
use hopper_domain::{Caller, FloorId, SessionId, TokenId, deliveries, fleet};
use hopper_engine::wire::{
    self, Ask, Brief, Delivery, Ending, Guard, LONGEST_WAIT_SECONDS, Mark, Next, Opened, Reminder,
    Taken, ToolCall, ToolResult, TurnEnded,
};
use hopper_engine::{Role, tools as offered};
use hopper_protocol::{ConversationKind, Person};
use hopper_store::{Ended, EntrySearch, Handed, Next as Due, Store, StoreError, TokenKind};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

/// A report has the last words of a turn whole, and refusing long ones would make the session send them
/// for ever.
const MAX_REPORT: usize = 8 * 1024 * 1024;

pub(crate) fn routes() -> [(&'static str, MethodRouter<App>); 6] {
    [
        (wire::SESSION, post(session)),
        (wire::NEXT, post(next)),
        (wire::TAKEN, post(taken)),
        (
            wire::TURN_ENDED,
            post(turn_ended).layer(DefaultBodyLimit::max(MAX_REPORT)),
        ),
        (wire::COMPACTED, post(compacted)),
        (wire::TOOL, post(tool)),
    ]
}

/// A running session, by its key.
pub(crate) struct Running {
    token: TokenId,
    session: SessionId,
    caller: Caller,
}

impl Running {
    fn role(&self) -> Role {
        match self.caller {
            Caller::Operator { .. } => Role::Operator,
            Caller::Human | Caller::Foreman { .. } => Role::Foreman,
        }
    }
}

impl FromRequestParts<App> for Running {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self, ApiError> {
        let SignedIn(credential) = SignedIn::from_request_parts(parts, app).await?;
        match credential.kind {
            TokenKind::Session(session) => Ok(Self {
                token: credential.token,
                session,
                caller: credential.caller,
            }),
            TokenKind::Key | TokenKind::Browser => Err(ApiError::forbidden(
                "only an agent's session may use this route",
            )),
        }
    }
}

/// What the person wants to hold from now on, to stand in the prompt at every turn.
fn standing_rules(
    store: &Store,
    caller: &Caller,
    floor: &FloorId,
) -> Result<Option<String>, StoreError> {
    let search = EntrySearch {
        standing_rules_only: true,
        limit: Some(MAX_STANDING),
        ..EntrySearch::default()
    };
    let found = store.search_entries(caller, floor, &search)?.entries;
    if found.is_empty() {
        return Ok(None);
    }
    let mut said =
        "The standing rules of this worksite, by their number in the scratchpad:\n".to_owned();
    for entry in found.iter().rev() {
        let text = entry.text.replace('\n', "\n  ");
        said.push_str(&format!("\n- [{}] {text}", entry.id));
    }
    said.push('\n');
    Ok(Some(said))
}

/// Or an agent takes what it does not see for something that the repository does not have.
const ONLY_SOME_FOLDERS: &str = "\
Your checkout may have only some of the repository's folders. `git ls-tree -r --name-only HEAD` lists all files, and
`git sparse-checkout add FOLDER` brings a folder in.";

async fn session(
    State(app): State<App>,
    running: Running,
    Body(opened): Body<Opened>,
) -> Result<Json<Brief>, ApiError> {
    let role = running.role();
    let (caller, session) = (running.caller.clone(), running.session.clone());
    let machine = std::sync::Arc::clone(&app.crew.machine);
    let (copy, rules, goes_on) = app
        .store(move |store| {
            let goes_on = store.open_session(&session, &opened.conversation.0, now())?;
            // The engine has the foreman's prompt itself. An operator is told by the first message and its tools.
            let (copy, rules) = match &caller {
                Caller::Operator { agent, .. } => (store.agent(agent)?.copy, None),
                Caller::Foreman { agent, floor } => {
                    let some = machine.has_only_some_folders(&store.agent(agent)?.worksite);
                    let folders = some.then(|| format!("{ONLY_SOME_FOLDERS}\n"));
                    let standing = standing_rules(store, &caller, floor)?;
                    let rules: Vec<String> = folders.into_iter().chain(standing).collect();
                    (None, (!rules.is_empty()).then(|| rules.join("\n")))
                }
                Caller::Human => (None, None),
            };
            Ok((copy, rules, goes_on))
        })
        .await?;
    let state = match goes_on {
        true => where_it_stands(app, running).await?,
        false => None,
    };
    Ok(Json(Brief {
        rules,
        tools: offered::of(role),
        guards: match role {
            Role::Operator => vec![only_its_own(copy.map(|copy| copy.path.into()))],
            // Its prompt says that it changes no files, and nothing refuses it.
            Role::Foreman => vec![],
        },
        state,
    }))
}

/// Keeps an operator's stray write out of the person's folder and the copies of other jobs. It may write what it throws
/// away again.
fn only_its_own(copy: Option<PathBuf>) -> Guard {
    let temporary = [std::env::temp_dir(), PathBuf::from("/tmp")];
    Guard::WritesOnlyIn {
        folders: copy.into_iter().chain(temporary).collect(),
        reason: "You change files only in your own working copy, or in the temporary folder."
            .to_owned(),
    }
}

async fn next(
    State(app): State<App>,
    running: Running,
    Body(ask): Body<Ask>,
) -> Result<Json<Next>, ApiError> {
    let holding: Vec<String> = ask.holding.into_iter().map(String::from).collect();
    let deadline = tokio::time::sleep(Duration::from_secs(LONGEST_WAIT_SECONDS));
    tokio::pin!(deadline);
    // Watching starts before reading, so a post in between is seen by one of the two.
    let mut changed = app.changed.subscribe();
    let mut signed_out = app.signed_out.subscribe();
    let mut stopping = app.stopping.clone();
    loop {
        changed.borrow_and_update();
        let (token, session, holding) = (
            running.token.clone(),
            running.session.clone(),
            holding.clone(),
        );
        let found = app
            .store(move |store| {
                if !store.still_valid(&token, now())? {
                    return Ok(None);
                }
                let mark = Mark::mint(random());
                store
                    .next_post(&session, &holding, mark.as_str(), now())
                    .map(Some)
            })
            .await?
            .ok_or_else(|| ApiError::unauthorized("this session was ended"))?;
        let look_again = match found {
            Due::Post(handed) => {
                return delivery(&app, &running.caller, &handed).map(|post| Json(Next::Post(post)));
            }
            Due::Waiting { mark, about } => {
                let mark = Mark::try_from(mark).map_err(ApiError::internal)?;
                let mut line = deliveries::count_line(&about);
                if let Some(jobs) = jobs_line(app.clone(), running.caller.clone()).await? {
                    line = format!("{line}. {jobs}");
                }
                let line = format!("{line}. {}", deliveries::read_later(&about));
                let line = Delivery::new(mark, "from Hopper", &line);
                return Ok(Json(Next::Post(line)));
            }
            Due::At(at) => u64::try_from(at - now()).unwrap_or(0),
            Due::Nothing => LONGEST_WAIT_SECONDS * 1000,
        };
        let waited = tokio::select! {
            () = tokio::time::sleep(Duration::from_millis(look_again)) => true,
            () = &mut deadline => false,
            _ = stopping.wait_for(|stop| *stop) => false,
            seen = changed.changed() => seen.is_ok(),
            seen = signed_out.changed() => seen.is_ok(),
        };
        if !waited {
            return Ok(Json(Next::Nothing));
        }
    }
}

/// How many jobs of a foreman are how, as they are when it is told.
async fn jobs_line(app: App, caller: Caller) -> Result<Option<String>, ApiError> {
    let Caller::Foreman { agent, .. } = caller else {
        return Ok(None);
    };
    blocking(move || {
        let jobs = app.crew.jobs(&app.store.agent(&agent)?.worksite)?;
        Ok(fleet::jobs_line(
            jobs.into_iter().map(|(_, how)| how).collect(),
        ))
    })
    .await
}

fn delivery(app: &App, caller: &Caller, handed: &Handed) -> Result<Delivery, ApiError> {
    let mark = Mark::try_from(handed.mark.clone()).map_err(ApiError::internal)?;
    let hint = posts::with_handed(caller, handed);
    let words = format!("{}{hint}", with_files(app, handed));
    Ok(Delivery::new(mark, &heading(handed), &words))
}

/// The words of a post, and after them what files came with it.
fn with_files(app: &App, handed: &Handed) -> String {
    let files = attachments::told(&app.attachments, &handed.attachments);
    format!("{}{files}", handed.text)
}

/// Who wrote a post and where, on one line and in our own words.
fn heading(handed: &Handed) -> String {
    let from = name(&handed.author);
    let at = match &handed.about {
        ConversationKind::Channel { name, .. } => format!("in #{name}"),
        ConversationKind::Ticket { number, .. } => format!("in ticket {number}"),
        ConversationKind::Direct { .. } => "in your direct line".to_owned(),
    };
    let what = handed.change.map_or("", doing);
    format!("from {from}, {at}{what}")
}

fn name(person: &Person) -> String {
    match person {
        Person::Human => "the person".to_owned(),
        Person::Program => "Hopper".to_owned(),
        Person::Foreman { .. } => "the Foreman".to_owned(),
        // An agent may have chosen the name, and this line has to stay one line.
        Person::Operator { job, .. } => {
            let plain = job.name.chars().filter(|c| !c.is_control());
            format!("the Operator of {}", plain.collect::<String>())
        }
    }
}

/// What the author did with these words, when they were more than words.
fn doing(change: UpdateKind) -> &'static str {
    match change {
        UpdateKind::Filed => ", filing it",
        UpdateKind::Promote => ", putting it into the queue",
        UpdateKind::Rerank => ", moving it in the queue",
        UpdateKind::Claim => ", claiming it",
        UpdateKind::Takeover => ", claiming it from its holder",
        UpdateKind::Block => ", marking it as blocked",
        UpdateKind::Done => ", finishing it",
        UpdateKind::Release | UpdateKind::ReleaseSessionEnd => ", releasing it to the queue",
        UpdateKind::Return => ", returning it to the queue",
        UpdateKind::Close => ", closing it",
    }
}

async fn taken(
    State(app): State<App>,
    running: Running,
    Body(taken): Body<Taken>,
) -> Result<Json<Value>, ApiError> {
    app.store(move |store| store.take(&running.session, taken.mark.as_str(), now()))
        .await?;
    Ok(Json(json!({})))
}

async fn turn_ended(
    State(app): State<App>,
    running: Running,
    Body(report): Body<TurnEnded>,
) -> Result<Json<Value>, ApiError> {
    // Its turn is over, so no call of it waits any more, whatever its connection says.
    if let Caller::Operator { agent, .. } = &running.caller
        && crate::waits::ends_with_turn()
    {
        app.crew.waits.leave(agent);
    }
    app.store(move |store| {
        let posts: Vec<&str> = report.posts.iter().map(Mark::as_str).collect();
        let ended = Ended {
            posts: &posts,
            how: match report.how {
                Ending::Finished => deliveries::Ending::Finished,
                Ending::Stopped => deliveries::Ending::Stopped,
                Ending::Failed => deliveries::Ending::Failed,
            },
        };
        store.end_turn(&running.session, &ended, now())
    })
    .await?;
    Ok(Json(json!({})))
}

#[derive(Deserialize)]
struct Nothing {}

async fn compacted(
    State(app): State<App>,
    running: Running,
    Body(Nothing {}): Body<Nothing>,
) -> Result<Json<Reminder>, ApiError> {
    let text = where_it_stands(app, running).await?;
    Ok(Json(Reminder { text }))
}

async fn where_it_stands(app: App, running: Running) -> Result<Option<String>, ApiError> {
    blocking(move || recap::of(&app, &running)).await
}

/// Stays open until the step was checked. A server that stops hangs up, and the session asks again.
async fn end_step(
    app: App,
    running: Running,
    (wanted, call): (offered::StepResult, String),
) -> Result<Json<ToolResult>, ApiError> {
    let Caller::Operator { agent, .. } = running.caller.clone() else {
        return Err(ApiError::forbidden("only an Operator has a blueprint"));
    };
    let mut changed = app.changed.subscribe();
    let mut stopping = app.stopping.clone();
    let _waits = app.crew.waits.enter(&agent, &call);
    let (crew, who, key) = (
        std::sync::Arc::clone(&app.crew),
        running.caller.clone(),
        hopper_store::call_key(&running.session, &call),
    );
    let handed = blocking(move || {
        let done = crew.hand_in_step(&who, (wanted.step, &wanted.result, &key));
        done.map(Ok).or_else(|error| error.into_words().map(Err))
    })
    .await?;
    let handed = match handed {
        Ok(handed) => handed,
        Err(text) => {
            crate::waits::say!("{call} is refused: {text}");
            return Ok(Json(ToolResult { text, failed: true }));
        }
    };
    let id = handed.blueprint.id;
    loop {
        changed.borrow_and_update();
        let who = running.caller.clone();
        let now = app.store(move |store| store.blueprint(&who, id)).await?;
        let waits = matches!(now.blueprint.stage, Stage::Checking { .. })
            && now.blueprint.steps[handed.step].ended.is_none();
        if !waits {
            let text = tools::came_of(&now, handed.step);
            crate::waits::dies_here();
            crate::waits::say!("{call} is answered: {text}");
            return Ok(Json(ToolResult {
                text,
                failed: false,
            }));
        }
        tokio::select! {
            _ = changed.changed() => {}
            _ = stopping.wait_for(|stop| *stop) => {
                crate::waits::say!("{call} is hung up on, since the server stops");
                return Err(ApiError::unavailable("Hopper stops: ask again"));
            }
        }
    }
}

async fn tool(
    State(app): State<App>,
    running: Running,
    Body(call): Body<ToolCall>,
) -> Result<Json<ToolResult>, ApiError> {
    let read = offered::read(running.role(), &call);
    crate::waits::say!("{} {} arrives", call.name, call.call);
    if let (Ok(offered::Call::EndStep(wanted)), "wait") = (&read, crate::waits::mode()) {
        return end_step(app, running, (wanted.clone(), call.call)).await;
    }
    let is_end = call.name == "end_step";
    let result = match read {
        Err(text) => ToolResult { text, failed: true },
        Ok(wanted) => {
            blocking(move || {
                let from = tools::From {
                    session: &running.session,
                    caller: &running.caller,
                    call: &call.call,
                    by_subagent: call.by_subagent,
                };
                tools::run(&app, &from, wanted)
            })
            .await?
        }
    };
    if is_end && !result.failed {
        crate::waits::dies_here();
    }
    Ok(Json(result))
}
