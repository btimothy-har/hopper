//! The outbox: texts that an agent wrote for others in the person's name, and that wait there until the person has seen
//! them (decision 140).
//!
//! What an agent wrote is read loosely, as a [`Draft`], and [`check`] makes the one tidy form of it that is kept. Each
//! version of a text stays as it was filed. What may happen to the text next is in [`decide`] alone.

mod draft;
mod going_out;
mod places;
mod reading;
mod seen;
mod standing;

pub use draft::{
    Draft, DraftAnswered, DraftRemark, Found, Missing, Wanted, check, edited, is_sound,
};
pub use going_out::{AFTER_EDITS, AFTER_REVIEW, GoingOut, going_out};
pub use places::{Place, check_place, label};
pub use reading::lines_of;
pub use standing::{
    Action, By, LATE, NOT_KNOWN, Outcome, STOP_FOR, Stage, Standing, Told, Unsure, by, decide,
    told_maker,
};

use crate::walkthroughs::{Side, comments_on};
use crate::{Caller, Refusal};
use std::fmt;

/// The most that a text has, in characters. GitHub takes 65,536.
pub const MAX_TEXT: usize = 60_000;
pub const MAX_CONTEXT: usize = 8000;
pub const MAX_EVIDENCE: usize = 4000;
/// A command may be a whole script, so that the person sees what runs.
pub const MAX_COMMAND: usize = 6000;
pub const MAX_REMARKS: usize = 50;
pub const MAX_REMARK: usize = 8000;
/// The lines of code that a remark is at.
pub const MAX_CODE: u32 = 3;
/// The most that all of one version has, in bytes.
pub const MAX_ALL: usize = 512 * 1024;
/// How much of a context a list shows.
const MAX_PURPOSE: usize = 300;

/// A text's number within its worksite, as people say it: `O12`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
pub struct OutboxNumber(pub u32);

impl fmt::Display for OutboxNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "O{}", self.0)
    }
}

/// One version of a text, with all that the person judges it by.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Content {
    /// Such as `Review of pull request 63`.
    pub title: String,
    /// The person whom it is for if there is one, and else the place, such as `GitHub, issue 57`.
    pub to: String,
    /// Markdown. Its first sentence says what the text is for.
    pub context: String,
    /// Markdown. Empty only where there are remarks.
    pub text: String,
    pub remarks: Vec<Remark>,
    /// Markdown that backs the text.
    pub evidence: Option<String>,
    /// What a shell runs to send it.
    pub command: String,
    /// Whether Hopper ends the text with a line that says who has seen it.
    pub last_line: bool,
}

/// What a text says at some lines of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Remark {
    /// The file in the repository.
    pub path: String,
    pub side: Side,
    /// The numbers of its first and its last line on that side. For one line they are the same.
    pub first: u32,
    pub last: u32,
    /// The full id of the commit whose change has these lines.
    pub commit: String,
    /// The lines as Hopper read them, each with its sign in front, as in a diff. A very long one is cut.
    pub code: Vec<String>,
    pub text: String,
    /// What somebody wrote there, where this answers it.
    pub answers: Option<Answered>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Answered {
    /// What the command knows it by. To Hopper it is only a word.
    pub id: String,
    pub who: String,
    pub text: String,
}

/// Agents file texts, each in its own worksite.
pub fn may_file(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Err(Refusal::forbidden(
            "only an agent puts a text into the outbox",
        )),
        Caller::Foreman { .. } | Caller::Operator { .. } => Ok(()),
    }
}

/// What the post says that brings comments into the ticket. Their words stay with the text.
pub fn sent_words(text: OutboxNumber, comments: &[u32]) -> String {
    comments_on(&text, comments)
}

/// What a text is for, as a list shows it: the first sentence of its context, without the marks of Markdown.
pub fn purpose(context: &str) -> String {
    let first = context
        .lines()
        .map(|line| line.trim_start_matches(['#', '>', '-', '*', ' ', '\t']))
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| !line.trim().is_empty());
    let words = without_links(&first.collect::<Vec<_>>().join(" "));
    let words = words.replace("**", "").replace('`', "");
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = words
        .match_indices(['.', '!', '?'])
        .map(|(at, sign)| at + sign.len())
        .find(|end| words[*end..].is_empty() || words[*end..].starts_with(' '));
    shortened(&words[..end.unwrap_or(words.len())], MAX_PURPOSE)
}

/// `[words](address)` is its words.
fn without_links(text: &str) -> String {
    let (mut said, mut rest) = (String::new(), text);
    while let Some(open) = rest.find('[') {
        let link = rest[open + 1..].split_once("](").and_then(|(words, more)| {
            let (_, after) = more.split_once(')')?;
            (!words.contains('[')).then_some((words, after))
        });
        said.push_str(&rest[..open]);
        match link {
            Some((words, after)) => {
                said.push_str(words);
                rest = after;
            }
            None => {
                said.push('[');
                rest = &rest[open + 1..];
            }
        }
    }
    said + rest
}

/// At most so many characters, and the last is `…` where some are left out.
fn shortened(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let kept: String = text.chars().take(most - 1).collect();
    kept + "…"
}

#[cfg(test)]
#[path = "outbox_tests.rs"]
mod tests;
