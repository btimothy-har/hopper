//! Which lines of a file a remark can be at: those that the diff of its change shows, as GitHub takes a remark nowhere
//! else.

use super::{Missing, Wanted};
use crate::walkthroughs::{AROUND, Cut, FileChange, Part, Side};
use std::collections::BTreeMap;

/// The lines of one part that are in the diff on a side, each by its number with its sign in front: every changed line,
/// and the unchanged ones that are close to one.
fn shown(part: &Part, side: Side) -> impl Iterator<Item = (u32, String)> {
    let changed: Vec<bool> = part.lines.iter().map(|one| !one.starts_with(' ')).collect();
    let near = move |at: usize| {
        let around = at.saturating_sub(AROUND)..changed.len().min(at + AROUND + 1);
        changed[around].contains(&true)
    };
    let all = part.lines.iter().zip(part.numbered()).enumerate();
    all.filter_map(move |(at, (line, (its, number, _)))| {
        // A line that stayed is the file after the change.
        let is_wanted = its == side && near(at);
        is_wanted.then(|| (number, line.strip_suffix('\r').unwrap_or(line).to_owned()))
    })
}

/// The first and last number of each run of numbers that follow each other.
fn runs(numbers: impl Iterator<Item = u32>) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for number in numbers {
        match runs.last_mut() {
            Some((_, last)) if number == *last + 1 => *last = number,
            _ => runs.push((number, number)),
        }
    }
    runs
}

/// The lines that a remark is at, out of the files of its change. A file that the change leaves alone is there too, as
/// [`ChangeKind::Unchanged`](crate::walkthroughs::ChangeKind), or it is taken not to exist.
pub fn lines_of(files: &[FileChange], wanted: &Wanted) -> Result<Vec<String>, Missing> {
    let file = files.iter().find(|file| file.path == wanted.path);
    let file = file.ok_or(Missing::File)?;
    if matches!(file.cut, Some(Cut::Binary | Cut::TooLarge)) {
        return Err(Missing::Unread);
    }
    let parts = file.parts.iter();
    let there: BTreeMap<u32, String> = parts.flat_map(|part| shown(part, wanted.side)).collect();
    let code: Option<Vec<String>> = (wanted.first..=wanted.last)
        .map(|number| there.get(&number).cloned())
        .collect();
    code.ok_or_else(|| match file.cut {
        // Nobody read it as a whole.
        Some(Cut::Parts) => Missing::Unread,
        _ => Missing::Line {
            there: runs(there.keys().copied()),
        },
    })
}
