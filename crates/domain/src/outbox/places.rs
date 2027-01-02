//! What a comment of the person is about: some lines of a text, or one of its remarks. It belongs to one version, which
//! never changes, so a place stays where it is.

use super::Content;
use crate::Refusal;
use crate::text::printable_line;
use crate::walkthroughs::quoted;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "on", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum Place {
    /// Lines of the Markdown, from 1. For one line they are the same.
    Text { first: u32, last: u32 },
    /// From 1.
    Remark { number: u32 },
}

fn from_1<T>(mut all: impl Iterator<Item = T>, number: u32) -> Option<T> {
    all.nth(usize::try_from(number).ok()?.checked_sub(1)?)
}

/// The first line that says something between two that are there.
fn words_at(text: &str, first: u32, last: u32) -> Option<&str> {
    from_1(text.lines(), last)?;
    let (from, to) = (usize::try_from(first).ok()?, usize::try_from(last).ok()?);
    let lines = text.lines().take(to).skip(from.checked_sub(1)?);
    lines.map(str::trim).find(|line| !line.is_empty())
}

pub fn check_place(place: Place, content: &Content) -> Result<(), Refusal> {
    let is_there = match place {
        Place::Text { first, last } => words_at(&content.text, first, last).is_some(),
        Place::Remark { number } => from_1(content.remarks.iter(), number).is_some(),
    };
    if !is_there {
        return Err(Refusal::invalid(
            "that place is not in this version: read it again, and choose the place there",
        ));
    }
    Ok(())
}

/// A place in words, for the person and for agents alike.
pub fn label(place: Place, version: u32, content: &Content) -> String {
    let at = match place {
        Place::Text { first, last } => {
            let lines = lines(first, last);
            match words_at(&content.text, first, last) {
                Some(words) => format!("{lines} {}", quoted(&printable_line(words))),
                None => lines,
            }
        }
        Place::Remark { number } => match from_1(content.remarks.iter(), number) {
            Some(remark) => format!(
                "remark {number} at {}, {}",
                printable_line(&remark.path),
                lines(remark.first, remark.last)
            ),
            None => format!("remark {number}"),
        },
    };
    format!("Version {version}, {at}")
}

fn lines(first: u32, last: u32) -> String {
    if first == last {
        format!("line {first}")
    } else {
        format!("lines {first}-{last}")
    }
}
