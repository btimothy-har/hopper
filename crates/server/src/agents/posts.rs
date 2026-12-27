//! Shows an agent posts: the new ones, a conversation, or one of them whole.

use super::tools::{From, conversation, text};
use super::{heading, with_files};
use crate::answer::ApiError;
use crate::{App, attachments, now};
use hopper_domain::summaries::{self, CUT_TO};
use hopper_domain::tickets::UpdateKind;
use hopper_domain::{Caller, WorksiteKey};
use hopper_engine::tools::{ReadPosts, Where};
use hopper_protocol::Post;
use hopper_store::Store;
use serde_json::{Map, Value, json};

/// Added to the news that a ticket is finished. A report is what somebody else says about their own work.
const LOOK_YOURSELF: &str = "\n(Look at the change itself, and not only at this report. When something is \
                             missing, assign the ticket to the same job again and say what.)";

/// What a foreman is told with a post that it has just read, where it is needed.
fn reminder(caller: &Caller, change: Option<UpdateKind>) -> &'static str {
    match (caller, change) {
        (Caller::Foreman { .. }, Some(UpdateKind::Done)) => LOOK_YOURSELF,
        _ => "",
    }
}

/// Said below the summary of a channel.
const SUMMARY: &str = "\n(A model wrote the summary from the posts up to `summary_through`. Before you act on what it says, open the \
     post behind it with `post`.)";

/// A post in the conversation that an agent reads.
struct Shown<'a> {
    post: &'a Post,
    is_whole: bool,
}

impl<'a> Shown<'a> {
    fn whole(post: &'a Post) -> Self {
        let is_whole = true;
        Self { post, is_whole }
    }

    /// The posts of a channel, where only so many long ones are shown whole.
    fn with_cuts(posts: &'a [Post]) -> Vec<Self> {
        let lengths: Vec<usize> = posts.iter().map(|post| post.text.chars().count()).collect();
        let whole = summaries::whole(&lengths).into_iter();
        let posts = posts.iter().zip(whole);
        posts
            .map(|(post, is_whole)| Self { post, is_whole })
            .collect()
    }

    /// With where its files are, and without a word when it has none.
    fn words(&self, app: &App) -> Value {
        let post = self.post;
        let mut shown = json!(post);
        if post.attachments.is_empty() {
            shown.as_object_mut().map(|post| post.remove("attachments"));
        }
        for (at, file) in post.attachments.iter().enumerate() {
            if file.removed_at.is_none() {
                shown["attachments"][at]["path"] = json!(app.attachments.path(file));
            }
        }
        if !self.is_whole {
            let start: String = post.text.chars().take(CUT_TO).collect();
            shown["text"] = json!(format!("{start}…"));
            shown["cut"] = json!(true);
        }
        shown
    }
}

/// Posts where they stand, which the agent has read by that. One that is cut it has not read, and neither has a foreman
/// what only its subagent saw.
fn in_place(
    app: &App,
    from: &From<'_>,
    posts: &[Shown<'_>],
    older: bool,
    mut page: Map<String, Value>,
) -> Result<String, ApiError> {
    let whole = posts.iter().filter(|shown| shown.is_whole);
    let ids: Vec<i64> = whole.map(|shown| shown.post.id).collect();
    let news = match from.by_subagent {
        true => Vec::new(),
        false => app.store.read_in_place(from.session, &ids, now())?,
    };
    let all = || posts.iter().map(|shown| shown.post);
    // Once, however many of the new ones call for it.
    let remind = all()
        .filter(|post| news.contains(&post.id))
        .map(|post| reminder(from.caller, post.change))
        .find(|reminder| !reminder.is_empty());
    let shown: Vec<_> = posts.iter().map(|post| post.words(app)).collect();
    page.insert("posts".into(), json!(shown));
    page.insert("older".into(), json!(older));
    let mut said = text(&page);
    let open = attachments::how_to_open(all().flat_map(|post| &post.attachments));
    if !open.is_empty() {
        said.push_str(&format!("\n({open})"));
    }
    if ids.len() < posts.len() {
        said.push_str(
            "\n(Of a post with `cut` you see only the beginning. `post` opens it whole.)",
        );
    }
    said.push_str(remind.unwrap_or_default());
    Ok(said)
}

/// What a foreman is told of posts in a channel that it still has not read after it looked there.
fn waits_there(store: &Store, caller: &Caller, id: i64) -> Result<String, ApiError> {
    let Caller::Foreman { agent, .. } = caller else {
        return Ok(String::new());
    };
    Ok(match store.unread_in(agent, id)? {
        0 => String::new(),
        n => format!(
            "\n({n} of the posts for you there you have not read whole. `read_posts` without a channel shows them.)"
        ),
    })
}

/// Does what a call of `read_posts` says.
pub(super) fn read(
    app: &App,
    from: &From<'_>,
    worksite: &WorksiteKey,
    wanted: ReadPosts,
) -> Result<String, ApiError> {
    let From {
        session,
        caller,
        call,
        ..
    } = *from;
    let store: &Store = &app.store;
    match wanted {
        ReadPosts::New => {
            let (posts, left) = store.take_new(session, call, now())?;
            if posts.is_empty() {
                return Ok("There are no new posts for you.".to_owned());
            }
            let mut said: Vec<String> = posts
                .iter()
                .map(|post| {
                    let remind = reminder(caller, post.change);
                    format!("[{}]\n{}{remind}", heading(post), with_files(app, post))
                })
                .collect();
            if left > 0 {
                said.push(format!("{left} more: call read_posts again."));
            }
            Ok(said.join("\n\n"))
        }
        ReadPosts::In { at, before } => {
            let id = conversation(store, caller, worksite, &at)?;
            let is_channel = matches!(at, Where::Channel(_));
            match before {
                None if is_channel => {
                    let found = store.read_channel(caller, id)?;
                    let cut = Shown::with_cuts(&found.posts);
                    let through = found.summary.as_ref().map(|summary| summary.through);
                    let mut page = Map::new();
                    if let Some(summary) = found.summary {
                        page.insert("summary".into(), json!(summary.text));
                        page.insert("summary_through".into(), json!(summary.through));
                    }
                    let older = through.is_some() || found.missing > 0;
                    let first = found.posts.first().map(|post| post.id);
                    let mut said = in_place(app, from, &cut, older, page)?;
                    if through.is_some() {
                        said.push_str(SUMMARY);
                    }
                    if let (Some(first), 1..) = (first, found.missing) {
                        said.push_str(&format!(
                            "\n({} older posts are missing here, and no summary has them yet. Read them with before \
                             {first}.)",
                            found.missing
                        ));
                    }
                    Ok(said + &waits_there(store, caller, id)?)
                }
                before => {
                    let most = is_channel.then_some(summaries::KEPT);
                    let page = store.posts(caller, id, before, most)?;
                    let posts = if is_channel {
                        Shown::with_cuts(&page.posts)
                    } else {
                        page.posts.iter().map(Shown::whole).collect()
                    };
                    in_place(app, from, &posts, page.older, Map::new())
                }
            }
        }
        ReadPosts::One(id) => {
            let post = store.post(caller, id)?;
            in_place(app, from, &[Shown::whole(&post)], false, Map::new())
        }
    }
}
