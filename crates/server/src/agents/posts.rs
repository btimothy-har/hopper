//! Shows an agent posts: the new ones, a conversation, or one of them whole.

use super::tools::{From, conversation, text};
use super::{heading, with_what_came};
use crate::answer::ApiError;
use crate::{App, attachments, now};
use hopper_domain::summaries::{self, CUT_TO};
use hopper_domain::tickets::UpdateKind;
use hopper_domain::{Caller, WorksiteKey};
use hopper_engine::tools::{ReadPosts, Where};
use hopper_protocol::{ConversationKind, Person, Post};
use hopper_store::{BroughtText, Handed, Store};
use serde_json::{Map, Value, json};

/// Added to the news that a ticket is finished. A report is what somebody else says about their own work.
const LOOK_YOURSELF: &str = "\n(Look at the change itself, and not only at this report. When something is \
                             missing, assign the ticket to the same Job again and say what.)";

/// Added to what the person wrote to a foreman. It talks to them in its own chat, and answered there in a real run.
const ANSWER_THERE: &str = "\n(Answer it there with post, and not in this chat.)";

/// Added in its place where the person's post brought comments on a walkthrough, which they read at the comment.
const ANSWER_AT_COMMENT: &str =
    "\n(Answer each comment with comment_on_walkthrough, and not with post or in this chat.)";

/// The same for comments on a text in the outbox.
const ANSWER_WITH_VERSION: &str = "\n(Answer them with the next version, filed with file_outbox_text, and not with post or in this chat.)";

/// The same for a post in a ticket whose operator got it as well. In real runs both answered.
const OPERATOR_ANSWERS: &str =
    "\n(The Operator that holds the ticket has it too, and answers it without you.)";

/// The same for comments on an operator's walkthrough. It may have finished the ticket and hold it no longer.
const MAKER_ANSWERS: &str = "\n(The Operator that made the walkthrough has the comments too, and answers them without you.)";

/// The same for comments on an operator's text.
const FILER_ANSWERS: &str =
    "\n(The Operator that filed the text has the comments too, and answers them without you.)";

/// The comments that a post brought and that still need an answer, which is given in another way for each.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Brought {
    Nothing,
    OnWalkthrough,
    OnText,
}

impl Brought {
    fn of(has_comments: bool, on_text: Option<&BroughtText>) -> Self {
        match on_text {
            _ if has_comments => Self::OnWalkthrough,
            // After a no, and once the next version is there, nothing more is wanted.
            Some(text) if text.is_returned => Self::OnText,
            _ => Self::Nothing,
        }
    }
}

/// What an agent is told with a post that it has just read, where it is needed.
fn reminder(
    caller: &Caller,
    author: &Person,
    change: Option<UpdateKind>,
    brought: Brought,
    operator_answers: bool,
) -> &'static str {
    match (caller, author, change) {
        (Caller::Foreman { .. }, _, Some(UpdateKind::Done)) => LOOK_YOURSELF,
        (Caller::Foreman { .. }, Person::Human, None) if operator_answers => match brought {
            Brought::Nothing => OPERATOR_ANSWERS,
            Brought::OnWalkthrough => MAKER_ANSWERS,
            Brought::OnText => FILER_ANSWERS,
        },
        (_, Person::Human, None) => answer(caller, brought),
        _ => "",
    }
}

/// Where to answer what the person wrote.
fn answer(caller: &Caller, brought: Brought) -> &'static str {
    match (brought, caller) {
        (Brought::OnWalkthrough, _) => ANSWER_AT_COMMENT,
        (Brought::OnText, _) => ANSWER_WITH_VERSION,
        (Brought::Nothing, Caller::Foreman { .. }) => ANSWER_THERE,
        (Brought::Nothing, _) => "",
    }
}

/// What an agent is told with a post that is handed to it whole.
pub(super) fn with_handed(caller: &Caller, handed: &Handed) -> &'static str {
    match (caller, &handed.author, &handed.about) {
        // Its direct line is that chat.
        (_, _, ConversationKind::Direct { .. }) => "",
        (_, Person::Human, _) => answer(caller, brought_by(handed)),
        _ => "",
    }
}

fn brought_by(handed: &Handed) -> Brought {
    Brought::of(handed.comments.is_some(), handed.text_comments.as_ref())
}

/// Said below the summary of a channel.
const SUMMARY: &str =
    "\n(Before you act on what the summary says, open the post behind it with `post`.)";

fn comments_on_text(app: &App, post: &Post) -> Result<Option<BroughtText>, ApiError> {
    Ok(match post.text_comments {
        Some(_) => app.store.text_comments_of_post(post.id)?,
        None => None,
    })
}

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

    /// With the comments that it brought, and with where its files are. Without a word when it has none.
    fn words(&self, app: &App) -> Result<Value, ApiError> {
        let post = self.post;
        let mut shown = json!(post);
        // An agent knows a post by its number alone, and calls that its id.
        shown["id"] = json!(post.number);
        if let Some(shown) = shown.as_object_mut() {
            shown.remove("number");
            if post.attachments.is_empty() {
                shown.remove("attachments");
            }
        }
        for (at, file) in post.attachments.iter().enumerate() {
            if file.removed_at.is_none() {
                shown["attachments"][at]["path"] = json!(app.attachments.path(file));
            }
        }
        if post.comments.is_some()
            && let Some(brought) = app.store.comments_of_post(post.id)?
        {
            let comments = brought.comments.iter();
            let comments = comments
                .map(|one| json!({"number": one.number, "place": one.label, "text": one.text}));
            shown["comments"] = json!({
                "walkthrough": brought.walkthrough.to_string(),
                "title": brought.title,
                "comments": comments.collect::<Vec<_>>(),
            });
        }
        if let Some(brought) = comments_on_text(app, post)? {
            let comments = brought.comments.iter();
            let comments = comments
                .map(|one| json!({"number": one.number, "place": one.label, "text": one.text}));
            shown["text_comments"] = json!({
                "text": brought.text.to_string(),
                "title": brought.title,
                "comments": comments.collect::<Vec<_>>(),
            });
        }
        if !self.is_whole {
            let start: String = post.text.chars().take(CUT_TO).collect();
            shown["text"] = json!(format!("{start}…"));
            shown["cut"] = json!(true);
        }
        Ok(shown)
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
    let new = all().filter(|post| news.contains(&post.id));
    let mut reminders = Vec::new();
    for post in new {
        let operator_answers = app.store.operator_answers(post.id)?;
        let on_text = comments_on_text(app, post)?;
        reminders.push(reminder(
            from.caller,
            &post.author,
            post.change,
            Brought::of(post.comments.is_some(), on_text.as_ref()),
            operator_answers,
        ));
    }
    reminders.sort_unstable();
    reminders.dedup();
    let shown = posts.iter().map(|post| post.words(app));
    let shown = shown.collect::<Result<Vec<_>, _>>()?;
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
    said.push_str(&reminders.concat());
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
                    let remind = match post.about {
                        ConversationKind::Direct { .. } => "",
                        _ => reminder(
                            caller,
                            &post.author,
                            post.change,
                            brought_by(post),
                            post.operator_answers,
                        ),
                    };
                    format!("[{}]\n{}{remind}", heading(post), with_what_came(app, post))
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
                    let has_summary = found.summary.is_some();
                    let mut page = Map::new();
                    if let Some(summary) = found.summary {
                        page.insert("summary".into(), json!(summary.text));
                        page.insert("summary_through".into(), json!(summary.through_number));
                    }
                    let older = has_summary || found.missing > 0;
                    let first = found.posts.first().map(|post| post.number);
                    let mut said = in_place(app, from, &cut, older, page)?;
                    if has_summary {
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
                    let page = store.posts_before_number(caller, id, before, most)?;
                    let posts = if is_channel {
                        Shown::with_cuts(&page.posts)
                    } else {
                        page.posts.iter().map(Shown::whole).collect()
                    };
                    in_place(app, from, &posts, page.older, Map::new())
                }
            }
        }
        ReadPosts::One(number) => {
            let post = store.post(caller, worksite, number)?;
            in_place(app, from, &[Shown::whole(&post)], false, Map::new())
        }
    }
}
