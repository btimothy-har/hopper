//! Walkthroughs for the web app, and the making of one from what an agent wrote and what git says.

use crate::answer::{ApiError, Asked, Body, Number};
use crate::attachments::{harmless, named};
use crate::machine::{Machine, NoComparison};
use crate::sign_in::Human;
use crate::{App, now};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{MethodRouter, get, patch, post};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::walkthroughs::{
    ChangeKind, Compared, File, FileType, MAX_MADE, WalkthroughNumber,
};
use hopper_domain::{Caller, Refusal, WorksiteKey, attachments::size_words, printable_line};
use hopper_protocol::{
    Comment, CommentsResponse, DiffResponse, EditComment, KeepComment, ReadComments, Walkthrough,
    WalkthroughDetail, WalkthroughsResponse, read_draft,
};
use hopper_store::{Brought, NewWalkthrough, Store, WalkthroughFilter};
use serde::Deserialize;
use std::fmt::Display;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

type Answer<T> = Result<Json<T>, ApiError>;

pub(crate) fn routes() -> [(&'static str, MethodRouter<App>); 8] {
    [
        ("/walkthroughs", get(list)),
        ("/walkthroughs/{number}", get(one)),
        ("/walkthroughs/{number}/file", get(file)),
        ("/walkthroughs/{number}/diff", get(diff)),
        ("/walkthroughs/{number}/comments", post(keep)),
        (
            "/walkthroughs/{number}/comments/{comment}",
            patch(edit).delete(take_back),
        ),
        ("/walkthroughs/{number}/send", post(send)),
        ("/walkthroughs/{number}/read", post(read)),
    ]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Which {
    worksite: Option<WorksiteKey>,
    ticket: Option<TicketNumber>,
    search: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InWorksite {
    worksite: WorksiteKey,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhichFile {
    worksite: WorksiteKey,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhichPath {
    worksite: WorksiteKey,
    path: Option<String>,
}

async fn list(
    State(app): State<App>,
    Human(who): Human,
    Asked(asked): Asked<Which>,
) -> Answer<WalkthroughsResponse> {
    let filter = WalkthroughFilter {
        worksite: asked.worksite,
        ticket: asked.ticket,
        search: asked.search,
        limit: asked.limit,
    };
    app.store(move |store| store.walkthroughs(&who.caller, &filter))
        .await
        .map(Json)
}

async fn one(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<WalkthroughNumber>,
    Asked(asked): Asked<InWorksite>,
) -> Answer<WalkthroughDetail> {
    app.store(move |store| store.walkthrough(&who.caller, &asked.worksite, number))
        .await
        .map(Json)
}

/// An agent wrote it, so nothing in it may run as a page of ours, and a browser that opens its address saves it. A
/// picture can still be shown in an `<img>`, where no script of an SVG runs.
async fn file(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<WalkthroughNumber>,
    Asked(asked): Asked<WhichFile>,
) -> Result<Response, ApiError> {
    let last = asked.name.rsplit('/').next().unwrap_or_default();
    let disposition = named("attachment", last)?;
    let (kind, content) = app
        .store(move |store| {
            store.walkthrough_file(&who.caller, &asked.worksite, number, &asked.name)
        })
        .await?;
    let kind = match kind {
        FileType::Text => "text/plain; charset=utf-8",
        kind => kind.as_str(),
    };
    Ok(harmless(kind, disposition, content))
}

async fn diff(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<WalkthroughNumber>,
    Asked(asked): Asked<WhichPath>,
) -> Answer<DiffResponse> {
    app.store(move |store| {
        store.walkthrough_diff(&who.caller, &asked.worksite, number, asked.path.as_deref())
    })
    .await
    .map(Json)
}

async fn keep(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<WalkthroughNumber>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<KeepComment>,
) -> Answer<Comment> {
    app.store(move |store| {
        store.write_comment(&who.caller, &asked.worksite, number, &wanted, now())
    })
    .await
    .map(Json)
}

async fn edit(
    State(app): State<App>,
    Human(who): Human,
    Number(which): Number<(WalkthroughNumber, u32)>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<EditComment>,
) -> Answer<Comment> {
    app.store(move |store| {
        store.edit_comment(&who.caller, &asked.worksite, which, &wanted.text, now())
    })
    .await
    .map(Json)
}

async fn take_back(
    State(app): State<App>,
    Human(who): Human,
    Number(which): Number<(WalkthroughNumber, u32)>,
    Asked(asked): Asked<InWorksite>,
) -> Result<StatusCode, ApiError> {
    app.store(move |store| store.take_back_comment(&who.caller, &asked.worksite, which, now()))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn send(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<WalkthroughNumber>,
    Asked(asked): Asked<InWorksite>,
) -> Answer<CommentsResponse> {
    app.store(move |store| store.send_comments(&who.caller, &asked.worksite, number, now()))
        .await
        .map(Json)
}

async fn read(
    State(app): State<App>,
    Human(who): Human,
    Number(number): Number<WalkthroughNumber>,
    Asked(asked): Asked<InWorksite>,
    Body(wanted): Body<ReadComments>,
) -> Result<StatusCode, ApiError> {
    app.store(move |store| {
        store.mark_comments_read(&who.caller, &asked.worksite, number, wanted.through, now())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What an agent is told of the comments that a post brought, or nothing. The post itself only says their numbers.
pub(crate) fn told(brought: Option<&Brought>) -> String {
    let Some(brought) = brought else {
        return String::new();
    };
    let comments = brought.comments.iter();
    let comments = comments.map(|one| (one.number, one.label.as_str(), one.text.as_str()));
    comments_on(&brought.walkthrough, &brought.title, comments)
}

/// Comments as an agent is told of them: each with its number, its place and its words.
pub(crate) fn comments_on<'a>(
    what: &impl Display,
    title: &str,
    comments: impl Iterator<Item = (u32, &'a str, &'a str)>,
) -> String {
    let mut said = format!("\n\nOn {what}, \"{title}\":");
    for (number, label, text) in comments {
        let text = text.replace('\n', "\n   ");
        said.push_str(&format!("\n{number}. {label}: {text}"));
    }
    said
}

/// A walkthrough that was just made.
#[derive(Debug)]
pub(crate) struct Made {
    pub walkthrough: Walkthrough,
    /// What does not fit in it.
    pub told: Vec<String>,
    /// How many files the change has.
    pub changed: usize,
    pub commits: u32,
    /// The newest of them, each with its id and its title.
    pub newest: Vec<(String, String)>,
    pub shows: Option<Compared>,
}

/// Makes a walkthrough of a payload, the files beside it, and the diff of the change that it names, or else of the
/// caller's work as it is now.
pub(crate) fn make(
    store: &Store,
    machine: &dyn Machine,
    caller: &Caller,
    (ticket, payload, key): (TicketNumber, &Path, Option<&str>),
) -> Result<Made, ApiError> {
    let raw = read_beside(payload, "walkthrough.json", MAX_MADE, too_large)?.ok_or_else(|| {
        Refusal::invalid("there is no walkthrough.json in that folder: write it first, or give the folder that it is in")
    })?;
    let raw = String::from_utf8(raw)
        .map_err(|_| Refusal::invalid("walkthrough.json is not text in UTF-8: write it again"))?;
    let draft = read_draft(&raw)?;
    let named = draft.change()?;

    let folder = payload.parent().unwrap_or(Path::new("/"));
    let mut files = Vec::new();
    let mut left = MAX_MADE;
    for name in draft.files() {
        // The rules say what is missing, and where it is named.
        if let Some(content) = read_beside(&folder.join(&name), &name, left, too_large)? {
            left -= content.len();
            files.push(File { name, content });
        }
    }

    let (Caller::Foreman { agent, .. } | Caller::Operator { agent, .. }) = caller else {
        return Err(Refusal::forbidden("only an agent makes a walkthrough").into());
    };
    let record = store.agent(agent)?;
    let found = machine.compare(&record, named.as_ref(), &draft.code());
    let found = found.map_err(|why| match why {
        NoComparison::Refused(refusal) => refusal.into(),
        NoComparison::Git(why) => ApiError::invalid(format!("git did not give the diff: {why}")),
    })?;
    let changed = found.files.iter();
    let changed = changed.filter(|file| file.kind != ChangeKind::Unchanged);
    let changed = changed.count();
    let new = NewWalkthrough {
        ticket,
        draft: &draft,
        files: &files,
        changes: found.files,
        shows: found.shows.clone(),
        key,
    };
    let (walkthrough, told) = store.make_walkthrough(caller, new, now())?;
    Ok(Made {
        walkthrough,
        told,
        changed,
        commits: found.commits,
        newest: found.newest,
        shows: found.shows,
    })
}

fn too_large(name: &str, size: u64) -> String {
    format!(
        "the files are too large together: {name} has {}, and at most {} are kept of all. Show a part of it, or make a \
         picture smaller",
        size_words(size),
        size_words(MAX_MADE as u64)
    )
}

/// What is in a file that an agent wrote, or nothing when there is none. `left` is how much there is room for.
/// `too_large` says what to do about one that has more, by its name and its size.
pub(crate) fn read_beside(
    path: &Path,
    name: &str,
    left: usize,
    too_large: impl FnOnce(&str, u64) -> String,
) -> Result<Option<Vec<u8>>, ApiError> {
    let name = printable_line(name);
    let unread = |e: std::io::Error| match e.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => Ok(None),
        kind => Err(ApiError::invalid(format!(
            "{name} could not be read: {kind}"
        ))),
    };
    let about = match fs::metadata(path) {
        Ok(about) => about,
        Err(e) => return unread(e),
    };
    // Reading anything else may never end.
    if !about.is_file() {
        return Ok(None);
    }
    if about.len() > left as u64 {
        return Err(ApiError::invalid(too_large(&name, about.len())));
    }
    fs::read(path).map(Some).or_else(unread)
}
