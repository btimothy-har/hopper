//! Places in a walkthrough: where a letter points, and what a comment is about. A place is words that stand there, and
//! where things are counted, their number.

use super::{Cut, FileChange, Shown, Side, Stop};
use crate::text::{breaks_a_line, printable_line};
use crate::{Refusal, text::at_most};

const MAX_SPOT: usize = 500;
/// How much of a spot's words an agent is told.
const TOLD: usize = 80;

/// What a comment is about.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "on", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum Place {
    Stop {
        /// Stops, things and versions are counted from 1.
        stop: u32,
    },
    /// Something that a stop shows, as a whole or at a place in it. Code is a `File`.
    Thing {
        stop: u32,
        thing: u32,
        version: u32,
        at: Option<Range<Spot>>,
    },
    /// A file of the repository, as a whole or at some of its lines.
    File {
        path: String,
        /// The stop where the person saw it. `None` in the diff.
        stop: Option<u32>,
        at: Option<Range<Line>>,
    },
    /// Another comment, which this one answers.
    Comment { number: u32 },
}

/// The first and the last of what is meant. For one alone they are the same.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Range<T> {
    pub first: T,
    pub last: T,
}

/// A line, a row, a step, a box or a part of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Spot {
    /// What stands there. May be empty where a number says which one it is.
    pub words: String,
    /// From 1, in a thing whose lines, rows or steps are counted.
    pub number: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Line {
    pub side: Side,
    pub number: u32,
}

fn nth<T>(all: &[T], number: u32) -> Option<&T> {
    all.get(usize::try_from(number).ok()?.checked_sub(1)?)
}

/// What the places of a thing are called, where they are counted.
fn counted(shown: &Shown) -> Option<&'static str> {
    match shown {
        Shown::Text { .. } => Some("line"),
        Shown::Table { .. } | Shown::Chart { .. } => Some("row"),
        Shown::Pictures { .. } => Some("step"),
        Shown::Code { .. } | Shown::Diagram { .. } | Shown::Link { .. } | Shown::Page { .. } => {
            None
        }
    }
}

fn nowhere() -> Refusal {
    Refusal::invalid(
        "that place is not in this walkthrough: read it again, and choose the place there",
    )
}

fn check_spot(spot: Spot, is_counted: bool) -> Result<Spot, Refusal> {
    let plain: String = spot
        .words
        .chars()
        .map(|c| if breaks_a_line(c) { ' ' } else { c })
        .collect();
    let words = at_most(&printable_line(&plain), MAX_SPOT, || {
        format!("the words of a place have at most {MAX_SPOT} characters")
    })?;
    let number = spot.number.filter(|_| is_counted);
    if number == Some(0) || (number.is_none() && words.is_empty()) {
        return Err(nowhere());
    }
    Ok(Spot { words, number })
}

/// Where a line stands among those that are there of a file.
fn order_of(change: &FileChange, line: Line) -> Option<usize> {
    let mut lines = change.parts.iter().flat_map(super::Part::numbered);
    lines.position(|(side, number, _)| (side, number) == (line.side, line.number))
}

/// Holds a place against the walkthrough and gives its tidy form. For a comment that answers another one, see
/// [`check_answer`].
pub fn check_place(place: Place, stops: &[Stop], changes: &[FileChange]) -> Result<Place, Refusal> {
    match place {
        Place::Stop { stop } => {
            nth(stops, stop).ok_or_else(nowhere)?;
            Ok(Place::Stop { stop })
        }
        Place::Thing {
            stop,
            thing,
            version,
            at,
        } => {
            let shown = nth(stops, stop).and_then(|stop| nth(&stop.show, thing));
            let shown = &shown.ok_or_else(nowhere)?.shown;
            nth(&shown.version_names(), version).ok_or_else(nowhere)?;
            if at.is_some() && matches!(shown, Shown::Code { .. } | Shown::Link { .. }) {
                return Err(nowhere());
            }
            let is_counted = counted(shown).is_some();
            let at = at.map(|Range { first, last }| {
                let first = check_spot(first, is_counted)?;
                let last = check_spot(last, is_counted)?;
                // Only what is counted has an order.
                match (first.number, last.number) {
                    (Some(a), Some(b)) if a <= b => Ok(Range { first, last }),
                    (None, None) if first == last => Ok(Range { first, last }),
                    _ => Err(nowhere()),
                }
            });
            Ok(Place::Thing {
                stop,
                thing,
                version,
                at: at.transpose()?,
            })
        }
        Place::File { path, stop, at } => {
            let change = changes.iter().find(|change| change.path == path);
            let change = change.ok_or_else(nowhere)?;
            if let Some(stop) = stop {
                nth(stops, stop).ok_or_else(nowhere)?;
            }
            if let Some(Range { first, last }) = &at {
                let order = order_of(change, *first).zip(order_of(change, *last));
                order.filter(|(a, b)| a <= b).ok_or_else(nowhere)?;
            }
            Ok(Place::File { path, stop, at })
        }
        Place::Comment { .. } => Err(nowhere()),
    }
}

/// The comment that an answer to `number` stands under. `known` says of a comment that the caller can see whether it
/// was sent, and which one it answers itself.
pub fn check_answer(number: u32, known: Option<(bool, Option<u32>)>) -> Result<Place, Refusal> {
    match known {
        None => Err(Refusal::not_found(
            "there is no comment with that number on this walkthrough",
        )),
        Some((false, _)) => Err(Refusal::conflict(
            "that comment was not sent yet: change it, in place of an answer",
        )),
        // An answer to an answer stands under the same comment.
        Some((true, over)) => Ok(Place::Comment {
            number: over.unwrap_or(number),
        }),
    }
}

/// A place in words, for the person and for agents alike.
pub fn label(place: &Place, stops: &[Stop]) -> String {
    match place {
        Place::Stop { stop } => format!("Stop {stop}"),
        Place::Thing {
            stop,
            thing,
            version,
            at,
        } => {
            let mut said = vec![format!("Stop {stop}")];
            let shown = nth(stops, *stop).and_then(|stop| nth(&stop.show, *thing));
            if let Some(thing) = shown {
                said.push(format!("\"{}\"", thing.name));
                let names = thing.shown.version_names();
                let name = nth(&names, *version).filter(|name| !name.is_empty());
                said.extend(name.map(|name| (*name).to_owned()));
                said.extend(at.as_ref().map(|at| spots(at, counted(&thing.shown))));
            }
            said.join(", ")
        }
        Place::File { path, stop, at } => {
            let stop = stop.map(|stop| format!("Stop {stop}"));
            let at = at.as_ref().map(lines);
            let said = stop.into_iter().chain([printable_line(path)]).chain(at);
            said.collect::<Vec<_>>().join(", ")
        }
        Place::Comment { number } => format!("Answer to comment {number}"),
    }
}

fn quoted(words: &str) -> String {
    match words.char_indices().nth(TOLD) {
        Some((end, _)) => format!("\"{}…\"", &words[..end]),
        None => format!("\"{words}\""),
    }
}

fn spots(Range { first, last }: &Range<Spot>, counted: Option<&str>) -> String {
    let words = |spot: &Spot| match spot.words.as_str() {
        "" => String::new(),
        words => format!(" {}", quoted(words)),
    };
    match (counted, first.number, last.number) {
        (Some(what), Some(a), Some(b)) if a == b => format!("{what} {a}{}", words(first)),
        (Some(what), Some(a), Some(b)) => {
            let (from, to) = (words(first), words(last));
            let between = if from.is_empty() || to.is_empty() {
                ""
            } else {
                " to"
            };
            format!("{what}s {a}-{b}{from}{between}{to}")
        }
        _ => quoted(&first.words),
    }
}

fn lines(Range { first, last }: &Range<Line>) -> String {
    let removed = |line: &Line| match line.side {
        Side::Now => "",
        Side::Before => "removed ",
    };
    let (a, b) = (first.number, last.number);
    if first == last {
        format!("{}line {a}", removed(first))
    } else if first.side == last.side {
        format!("{}lines {a}-{b}", removed(first))
    } else {
        format!("{}line {a} to {}line {b}", removed(first), removed(last))
    }
}

/// Words as they are compared: without case, quotes and the breaks between them.
fn plain(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words.replace(['`', '"', '“', '”'], "");
    words.trim().to_lowercase()
}

/// The numbers in a place such as `12-18`, `line 12` or `row 2`.
fn numbers(place: &str) -> Option<(u32, u32)> {
    let low = plain(place);
    let words = ["lines", "line", "rows", "row", "steps", "step"];
    let rest = words.iter().find_map(|word| low.strip_prefix(word));
    let rest = rest.unwrap_or(&low);
    let (first, last) = rest.split_once(['-', '–']).unwrap_or((rest, rest));
    Some((first.trim().parse().ok()?, last.trim().parse().ok()?))
}

/// Whether the words of a place stand in a text, or the lines that it names are there. Whoever draws it knows more of
/// what the lines mean, so this is wrong only in letting something pass.
pub(super) fn is_there(text: &str, place: &str) -> bool {
    let all = plain(text);
    let mut wanted = place.lines().map(plain).filter(|line| !line.is_empty());
    if wanted.all(|line| all.contains(&line)) {
        return true;
    }
    let count = text.lines().count();
    numbers(place).is_some_and(|(first, last)| {
        first >= 1 && first <= last && usize::try_from(last).is_ok_and(|last| last <= count)
    })
}

/// The same for code, where the lines have the numbers of the file as it is now.
pub(super) fn is_in_code(change: &FileChange, place: &str) -> bool {
    if change.cut == Some(Cut::Parts) {
        return true;
    }
    let lines = || change.parts.iter().flat_map(super::Part::numbered);
    let text: Vec<&str> = lines().map(|(_, _, text)| text).collect();
    if let Some((first, last)) = numbers(place) {
        let now = lines().filter(|(side, ..)| *side == Side::Now);
        let most = now.map(|(_, number, _)| number).max().unwrap_or(0);
        if first >= 1 && first <= last && last <= most {
            return true;
        }
    }
    let all = plain(&text.join("\n"));
    let mut wanted = place.lines().map(plain).filter(|line| !line.is_empty());
    wanted.all(|line| all.contains(&line))
}
