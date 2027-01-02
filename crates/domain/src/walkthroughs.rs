//! Walkthroughs: an agent leads somebody through its work, one stop at a time, and they comment on any part of it.
//!
//! What an agent wrote is read loosely, as a [`Draft`], and [`check`] makes the one tidy form of it that is kept. A
//! walkthrough never changes after that.

mod changes;
mod draft;
mod files;
mod finding;
mod places;
mod shows;

pub use changes::{
    AROUND, ChangeKind, Cut, FileChange, MAX_CHANGES, MAX_WHOLE, Part, Side, around, fit,
};
pub(crate) use draft::line;
pub use draft::{
    Checked, Draft, DraftStep, DraftStop, DraftThing, DraftVersion, Words, check, told,
};
pub use files::{File, FileType, file_name};
pub(crate) use finding::numbers;
pub use finding::{About, CodeLine, lines_of, locate, shown_lines};
pub(crate) use places::quoted;
pub use places::{Line, Place, Range, Spot, check_answer, check_place, label};
pub use shows::{CommitId, Compared, DraftChange, NamedChange};

use crate::tickets::words;
use crate::{Caller, Refusal, text};
use std::collections::BTreeMap;
use std::fmt;

/// The most that all of one walkthrough has, in bytes.
pub const MAX_ALL: usize = 10 * 1024 * 1024;
/// The most of it that an agent made: its words and its files. The diff has the rest.
pub const MAX_MADE: usize = MAX_ALL - MAX_CHANGES;
/// The most that stands in the payload itself and not in files beside it, in bytes.
pub const MAX_PAYLOAD: usize = 1024 * 1024;
pub const MAX_STOPS: usize = 30;
pub const MAX_THINGS: usize = 10;
pub const MAX_VERSIONS: usize = 10;
pub const MAX_STEPS: usize = 30;
pub const MAX_COMMENT: usize = 2000;
/// How many comments wait to be sent at most. All of them go into one post.
pub const MAX_UNSENT: usize = 50;
pub const DEFAULT_LIST: usize = 100;
pub const MAX_LIST: usize = 500;

/// A walkthrough's number within its worksite, as people say it: `W12`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(transparent)
)]
pub struct WalkthroughNumber(pub u32);

impl fmt::Display for WalkthroughNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "W{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Stop {
    /// One line that says what is so.
    pub title: String,
    /// Markdown. A letter such as `(A)` in front of a paragraph points at a place in one of the things.
    pub words: String,
    pub show: Vec<Thing>,
}

/// Something that a stop shows.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Thing {
    /// Never empty: what its maker left unnamed is called by its file or its kind.
    pub name: String,
    /// Where it comes from, in a few words. May be empty.
    pub from: String,
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub shown: Shown,
}

/// What a thing shows, in one version or several. There is always at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "snake_case")
)]
pub enum Shown {
    /// A part of a file in the repository, which is in the diff that Hopper took.
    Code {
        versions: Vec<Version<Code>>,
    },
    /// What a program printed, or any other lines.
    Text {
        versions: Vec<Version<Source>>,
    },
    /// CSV with a head line. The first column names the row.
    Table {
        versions: Vec<Version<Source>>,
    },
    /// CSV as for a table. The first column goes along the bottom, and each other one is a series.
    Chart {
        draw: Draw,
        versions: Vec<Version<Source>>,
    },
    /// Mermaid.
    Diagram {
        versions: Vec<Version<Source>>,
    },
    Pictures {
        versions: Vec<Version<Pictures>>,
    },
    /// Something that runs now.
    Link {
        versions: Vec<Version<Link>>,
    },
    /// HTML of the agent's own.
    Page {
        versions: Vec<Version<Source>>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Version<T> {
    /// Empty when there is only one and nobody named it.
    pub name: String,
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub content: T,
    /// The place that each letter points at, in words that stand there, or a number.
    pub points: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Code {
    /// Its path in the repository.
    pub file: String,
    /// The part to show, such as `10-32`, in the numbers of the file as it is now. Without it, what changed.
    pub lines: Option<String>,
}

/// A text, in the payload itself or in a file of the walkthrough.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(untagged)
)]
pub enum Source {
    Text { text: String },
    File { file: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Pictures {
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Step {
    /// A file of the walkthrough.
    pub file: String,
    /// The caption. May be empty.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Link {
    /// Begins with `http://` or `https://`.
    pub url: String,
}

words!(Draw {
    Bars = "bars",
    Lines = "lines",
});

impl Shown {
    pub const KINDS: [&str; 8] = [
        "code", "text", "table", "chart", "diagram", "pictures", "link", "page",
    ];

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Code { .. } => "code",
            Self::Text { .. } => "text",
            Self::Table { .. } => "table",
            Self::Chart { .. } => "chart",
            Self::Diagram { .. } => "diagram",
            Self::Pictures { .. } => "pictures",
            Self::Link { .. } => "link",
            Self::Page { .. } => "page",
        }
    }

    /// The names of its versions, in their order.
    pub fn version_names(&self) -> Vec<&str> {
        fn names<T>(versions: &[Version<T>]) -> Vec<&str> {
            versions.iter().map(|one| one.name.as_str()).collect()
        }
        match self {
            Self::Code { versions } => names(versions),
            Self::Text { versions }
            | Self::Table { versions }
            | Self::Chart { versions, .. }
            | Self::Diagram { versions }
            | Self::Page { versions } => names(versions),
            Self::Pictures { versions } => names(versions),
            Self::Link { versions } => names(versions),
        }
    }

    /// The letters of each version, with the place that each points at.
    fn points(&self) -> Vec<&BTreeMap<String, String>> {
        fn points<T>(versions: &[Version<T>]) -> Vec<&BTreeMap<String, String>> {
            versions.iter().map(|one| &one.points).collect()
        }
        match self {
            Self::Code { versions } => points(versions),
            Self::Text { versions }
            | Self::Table { versions }
            | Self::Chart { versions, .. }
            | Self::Diagram { versions }
            | Self::Page { versions } => points(versions),
            Self::Pictures { versions } => points(versions),
            Self::Link { versions } => points(versions),
        }
    }

    /// The files of the repository that it shows.
    fn code(&self) -> impl Iterator<Item = &Code> {
        let versions: &[Version<Code>] = match self {
            Self::Code { versions } => versions,
            _ => &[],
        };
        versions.iter().map(|one| &one.content)
    }
}

/// The number of the first stop that shows a file of the repository, from 1.
pub fn stop_of(stops: &[Stop], path: &str) -> Option<u32> {
    let shows = |stop: &Stop| {
        let mut code = stop.show.iter().flat_map(|thing| thing.shown.code());
        code.any(|code| code.file == path)
    };
    (1..)
        .zip(stops)
        .find(|(_, stop)| shows(stop))
        .map(|(n, _)| n)
}

/// Agents make walkthroughs, each in its own worksite.
pub fn may_make(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Err(Refusal::forbidden("only an agent makes a walkthrough")),
        Caller::Foreman { .. } | Caller::Operator { .. } => Ok(()),
    }
}

/// What an agent says counts as sent. Only the person's comments wait.
pub fn may_keep(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Ok(()),
        _ => Err(Refusal::forbidden(
            "only the person keeps comments before they are sent",
        )),
    }
}

pub fn check_not_sent(sent: bool) -> Result<(), Refusal> {
    if sent {
        return Err(Refusal::conflict(
            "that comment was sent, and stays as it is: answer it with another one",
        ));
    }
    Ok(())
}

pub fn check_unsent(waiting: usize) -> Result<(), Refusal> {
    if waiting >= MAX_UNSENT {
        return Err(Refusal::conflict(format!(
            "{MAX_UNSENT} comments wait to be sent: send those first"
        )));
    }
    Ok(())
}

/// The words of a comment.
pub fn comment(raw: &str) -> Result<String, Refusal> {
    text::filled(raw, MAX_COMMENT, || {
        format!("a comment has 1 to {MAX_COMMENT} characters")
    })
}

/// What the post says that brings comments into the ticket. Their words stay with the walkthrough.
pub fn sent_words(walkthrough: WalkthroughNumber, comments: &[u32]) -> String {
    comments_on(&walkthrough, comments)
}

/// `Comments 1, 2 and 3 on W12.`
pub(crate) fn comments_on(what: &impl fmt::Display, comments: &[u32]) -> String {
    let all: Vec<String> = comments.iter().map(u32::to_string).collect();
    match all.split_last() {
        Some((last, [])) => format!("Comment {last} on {what}."),
        Some((last, others)) => {
            format!("Comments {} and {last} on {what}.", others.join(", "))
        }
        None => String::new(),
    }
}

pub fn list_limit(limit: Option<usize>) -> Result<usize, Refusal> {
    match limit.unwrap_or(DEFAULT_LIST) {
        limit @ 1..=MAX_LIST => Ok(limit),
        _ => Err(Refusal::invalid(format!("a limit is 1 to {MAX_LIST}"))),
    }
}

#[cfg(test)]
#[path = "walkthroughs_tests.rs"]
mod tests;
