//! Finds the place that words mean, for the letters of a walkthrough and for the comments of agents. The page finds them
//! by the same rules in `web/src/walkthrough`, so that an agent is told what the person sees.

use super::places::counted;
use super::{
    Code, Cut, File, FileChange, Line, Place, Range, Shown, Side, Source, Spot, Stop, Thing,
    Version, around,
};
use crate::Refusal;
use crate::text::{at_most, printable_line};

/// The most of a line that a comment keeps.
const KEPT: usize = 500;

/// A line, a row or a step.
struct Standing {
    words: String,
    /// What else stands there, for words that the first does not have.
    more: Option<String>,
    /// From 1. `None` for a line that was removed, whose number would be taken for one that is there.
    number: Option<u32>,
}

/// From the first to the last that is meant, and how many places the words fit. The first one counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Found {
    first: usize,
    last: usize,
    times: usize,
}

/// An agent writes a place from memory: spaces, quotes and backticks are not what tells two of them apart.
fn plain(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = words.replace(['`', '"', '“', '”'], "");
    words.trim().to_owned()
}

/// The ends of `12`, `12-18` or `lines 12-18`.
pub(crate) fn numbers(place: &str) -> Option<(u32, u32)> {
    let low = plain(place).to_lowercase();
    let words = ["lines", "line", "rows", "row", "steps", "step"];
    let rest = words.iter().find_map(|word| low.strip_prefix(word));
    let rest = rest.unwrap_or(&low);
    let (first, last) = rest.split_once(['-', '–']).unwrap_or((rest, rest));
    Some((first.trim().parse().ok()?, last.trim().parse().ok()?))
}

fn first_that(all: &[Standing], fits: impl Fn(&Standing) -> bool) -> Option<Found> {
    let mut found = (0..all.len()).filter(|at| fits(&all[*at]));
    let first = found.next()?;
    // A line that was removed is no second place for one that is there.
    let counts = |at: &usize| all[first].number.is_none() || all[*at].number.is_some();
    Some(Found {
        first,
        last: first,
        times: 1 + found.filter(counts).count(),
    })
}

fn by_numbers(all: &[Standing], wanted: &str) -> Option<Found> {
    let (from, to) = numbers(wanted)?;
    let is_in = |one: &Standing| {
        one.number
            .is_some_and(|number| (from..=to).contains(&number))
    };
    Some(Found {
        first: all.iter().position(is_in)?,
        last: all.iter().rposition(is_in)?,
        times: 1,
    })
}

/// Several lines that were copied out.
fn by_several(all: &[Standing], words: &str) -> Option<Found> {
    let lines: Vec<&str> = words
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let [from, .., to] = lines[..] else {
        return None;
    };
    let from = find(all, from)?;
    let to = find(&all[from.first..], to)?;
    Some(Found {
        last: from.first + to.first,
        ..from
    })
}

/// A number counts as one only where no place is called that.
fn find(all: &[Standing], words: &str) -> Option<Found> {
    let wanted = plain(words);
    if wanted.is_empty() {
        return None;
    }
    let low = wanted.to_lowercase();
    let has = |text: &str| plain(text).to_lowercase().contains(&low);
    by_several(all, words)
        .or_else(|| first_that(all, |one| plain(&one.words) == wanted))
        .or_else(|| first_that(all, |one| plain(&one.words).to_lowercase() == low))
        .or_else(|| by_numbers(all, &wanted))
        .or_else(|| first_that(all, |one| has(&one.words)))
        .or_else(|| first_that(all, |one| one.more.as_deref().is_some_and(has)))
}

fn standing(all: impl Iterator<Item = (String, Option<String>)>) -> Vec<Standing> {
    (1..)
        .zip(all)
        .map(|(number, (words, more))| Standing {
            words,
            more,
            number: Some(number),
        })
        .collect()
}

/// The rows of a table, without its head. Tabs in place of commas and a table in Markdown are read too.
fn rows(text: &str) -> Vec<Vec<String>> {
    let text = text.trim();
    let first = text.lines().next().unwrap_or_default();
    let all = if first.trim().starts_with('|') {
        let is_rule = |line: &str| {
            line.chars()
                .all(|c| c.is_whitespace() || matches!(c, '|' | ':' | '-'))
        };
        let lines = text.lines().map(str::trim).filter(|line| !is_rule(line));
        lines
            .map(|line| {
                let line = line.strip_prefix('|').unwrap_or(line);
                let line = line.strip_suffix('|').unwrap_or(line);
                line.split('|').map(|cell| cell.trim().into()).collect()
            })
            .collect()
    } else {
        separated(text, if first.contains('\t') { '\t' } else { ',' })
    };
    let mut rows: Vec<Vec<String>> = all;
    rows.drain(..rows.len().min(1));
    rows.retain(|row| row.iter().any(|cell| !cell.is_empty()));
    rows
}

/// CSV: a cell in quotes may have separators, line ends and, written twice, quotes.
fn separated(text: &str, separator: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut is_quoted = false;
    let mut signs = text.chars().peekable();
    while let Some(sign) = signs.next() {
        if is_quoted {
            if sign != '"' {
                cell.push(sign);
            } else if signs.next_if_eq(&'"').is_some() {
                cell.push('"');
            } else {
                is_quoted = false;
            }
        } else if sign == '"' && cell.trim().is_empty() {
            cell.clear();
            is_quoted = true;
        } else if sign == separator || sign == '\n' {
            row.push(std::mem::take(&mut cell).trim().to_owned());
            if sign == '\n' {
                rows.push(std::mem::take(&mut row));
            }
        } else {
            cell.push(sign);
        }
    }
    row.push(cell.trim().to_owned());
    rows.push(row);
    rows
}

pub(super) fn text_of<'a>(source: &'a Source, files: &'a [File]) -> &'a str {
    match source {
        Source::Text { text } => text,
        Source::File { file } => {
            let file = files.iter().find(|one| one.name == *file);
            let text = file.and_then(|file| std::str::from_utf8(&file.content).ok());
            text.unwrap_or_default()
        }
    }
}

/// A line of a file in the diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeLine<'a> {
    pub side: Side,
    pub number: u32,
    /// With its sign in front.
    pub signed: &'a str,
}

pub fn lines_of(change: &FileChange) -> Vec<CodeLine<'_>> {
    let lines = change
        .parts
        .iter()
        .flat_map(|part| part.numbered().zip(&part.lines));
    lines
        .map(|((side, number, _), signed)| CodeLine {
            side,
            number,
            signed,
        })
        .collect()
}

/// The lines that a stop shows of a file: those that were asked for, with what was removed just above, or what changed.
pub fn shown_lines<'a>(change: &'a FileChange, asked: Option<&str>) -> Vec<CodeLine<'a>> {
    let lines = lines_of(change);
    let mut found = Vec::new();
    for (from, to) in asked
        .into_iter()
        .flat_map(|all| all.split(','))
        .filter_map(numbers)
    {
        let is_in =
            |line: &CodeLine<'_>| line.side == Side::Now && (from..=to).contains(&line.number);
        let ends = lines
            .iter()
            .position(is_in)
            .zip(lines.iter().rposition(is_in));
        if let Some((mut first, last)) = ends {
            while first > 0 && lines[first - 1].side == Side::Before {
                first -= 1;
            }
            found.extend_from_slice(&lines[first..=last]);
        }
    }
    if !found.is_empty() {
        return found;
    }
    let changed: Vec<(Side, u32)> = change
        .parts
        .iter()
        .flat_map(around)
        .flat_map(|part| {
            let lines = part.numbered().map(|(side, number, _)| (side, number));
            lines.collect::<Vec<_>>()
        })
        .collect();
    let near = lines
        .iter()
        .filter(|line| changed.contains(&(line.side, line.number)));
    near.copied().collect()
}

/// Where words stand in lines of code. What is there now comes first, since that is what an agent reads.
fn in_lines(lines: &[CodeLine<'_>], words: &str) -> Option<(Range<Line>, usize)> {
    let of = |wanted| lines.iter().filter(move |line| line.side == wanted);
    let all: Vec<&CodeLine<'_>> = of(Side::Now).chain(of(Side::Before)).collect();
    let standing: Vec<Standing> = all
        .iter()
        .map(|line| Standing {
            words: line.signed.get(1..).unwrap_or_default().to_owned(),
            more: None,
            number: (line.side == Side::Now).then_some(line.number),
        })
        .collect();
    let found = find(&standing, words)?;
    let line = |at: usize| {
        let CodeLine { side, number, .. } = *all[at];
        Line { side, number }
    };
    let (first, last) = (line(found.first), line(found.last));
    Some((Range { first, last }, found.times))
}

/// Where words stand in a file, first among the lines that are shown of it. Numbers mean the same in all of it.
fn in_code(change: &FileChange, asked: Option<&str>, words: &str) -> Option<(Range<Line>, usize)> {
    let near = match numbers(words) {
        Some(_) => None,
        None => in_lines(&shown_lines(change, asked), words),
    };
    near.or_else(|| in_lines(&lines_of(change), words))
}

/// A thing whose places are neither lines of code nor counted, such as the boxes of a diagram.
fn is_in_text(text: &str, words: &str) -> bool {
    let words = plain(words).to_lowercase();
    !words.is_empty() && plain(text).to_lowercase().contains(&words)
}

/// What stands in one version of a thing that is counted.
fn standing_in(shown: &Shown, version: usize, files: &[File]) -> Vec<Standing> {
    let text = |versions: &[Version<Source>]| {
        let one = versions.get(version);
        one.map_or(String::new(), |one| text_of(&one.content, files).to_owned())
    };
    match shown {
        Shown::Text { versions } => {
            let text = text(versions);
            standing(text.lines().map(|line| (line.to_owned(), None)))
        }
        Shown::Table { versions } | Shown::Chart { versions, .. } => {
            let rows = rows(&text(versions)).into_iter();
            standing(rows.map(|row| {
                (
                    row.first().cloned().unwrap_or_default(),
                    Some(row.join(" ")),
                )
            }))
        }
        Shown::Pictures { versions } => {
            let steps = versions.get(version).into_iter();
            let steps = steps.flat_map(|one| &one.content.steps);
            standing(steps.map(|step| (step.text.clone(), None)))
        }
        Shown::Code { .. } | Shown::Diagram { .. } | Shown::Link { .. } | Shown::Page { .. } => {
            Vec::new()
        }
    }
}

/// How many places the words fit in one version of a thing. 0 where they are not found.
pub(super) fn times(
    shown: &Shown,
    version: usize,
    words: &str,
    (files, changes): (&[File], &[FileChange]),
) -> usize {
    match shown {
        Shown::Code { versions } => {
            let Code { file, lines } = &versions[version].content;
            let change = changes.iter().find(|one| one.path == *file);
            change.map_or(0, |change| {
                let found = in_code(change, lines.as_deref(), words);
                // Nobody knows what stands in the lines that were cut out.
                let unknown = usize::from(change.cut == Some(Cut::Parts));
                found.map_or(unknown, |(_, times)| times)
            })
        }
        Shown::Diagram { versions } | Shown::Page { versions } => {
            let text = text_of(&versions[version].content, files);
            usize::from(is_in_text(text, words))
        }
        // Nobody knows what stands at an address.
        Shown::Link { .. } => 0,
        shown => find(&standing_in(shown, version, files), words).map_or(0, |found| found.times),
    }
}

/// What an agent says that a comment is about, in the words it read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// From 1.
    pub stop: Option<u32>,
    /// The name of something that the stop shows, or the path of a changed file.
    pub thing: Option<String>,
    pub version: Option<String>,
    /// Words that stand there, or a number.
    pub place: Option<String>,
}

fn not_there() -> Refusal {
    Refusal::invalid(
        "that `place` is not there: give a few words that stand there, or the number of the line or row",
    )
}

/// The place that an agent means.
pub fn locate(
    about: &About,
    stops: &[Stop],
    (files, changes): (&[File], &[FileChange]),
) -> Result<Place, Refusal> {
    let show = |number: u32| {
        let at = usize::try_from(number)
            .ok()
            .and_then(|at| at.checked_sub(1));
        at.and_then(|at| stops.get(at)).ok_or_else(|| {
            Refusal::invalid(format!("there are {} stops, counted from 1", stops.len()))
        })
    };
    let Some(name) = &about.thing else {
        let stop = about.stop.ok_or_else(|| {
            Refusal::invalid(
                "say what it is about: `answers` for another comment, or else a `stop`, a `thing` or both",
            )
        })?;
        show(stop)?;
        if about.place.is_some() || about.version.is_some() {
            return Err(Refusal::invalid(
                "name the `thing` too, in which that place or version is",
            ));
        }
        return Ok(Place::Stop { stop });
    };

    let wanted = plain(name).to_lowercase();
    let is_it = |thing: &Thing| plain(&thing.name).to_lowercase() == wanted;
    let all = (1..).zip(stops);
    let here = all.filter(|(number, _)| about.stop.is_none_or(|stop| stop == *number));
    let here = here.flat_map(|(stop, one)| {
        (1..)
            .zip(&one.show)
            .map(move |(number, thing)| (stop, number, thing))
    });
    let mut named: Vec<(u32, u32, &Thing)> = here.filter(|(.., thing)| is_it(thing)).collect();
    if let Some(stop) = about.stop {
        let number: Option<u32> = wanted.parse().ok().filter(|_| named.is_empty());
        let counted = (1..).zip(&show(stop)?.show);
        let counted = counted.filter(|(at, _)| Some(*at) == number);
        named.extend(counted.map(|(number, thing)| (stop, number, thing)));
    }
    if named.is_empty() {
        let change = changes.iter().find(|one| one.path == name.trim());
        let change = change.ok_or_else(|| {
            Refusal::not_found(
                "no `thing` there has that name, and no changed file that path: read the walkthrough, and take the \
                 name from there",
            )
        })?;
        return in_file(change, None, about.stop, about.place.as_deref());
    }

    // What nobody named is called by its kind or its file, so several may have the name.
    let places = named
        .iter()
        .map(|one| within(*one, about, (files, changes)));
    let (found, mut refused): (Vec<_>, Vec<_>) = places.partition(Result::is_ok);
    let mut found = found.into_iter().flatten();
    let Some(first) = found.next() else {
        return refused.swap_remove(0);
    };
    // Lines of a file are the same wherever it is shown.
    let is_same = |other: Place| match (&first, other) {
        (Place::File { path: a, .. }, Place::File { path: b, .. }) => *a == b,
        _ => false,
    };
    if !found.all(is_same) {
        return Err(Refusal::invalid(
            "more than one `thing` there has that name: say at which `stop` it is, and give as `thing` its number \
             there, such as 2",
        ));
    }
    Ok(first)
}

fn in_file(
    change: &FileChange,
    asked: Option<&str>,
    stop: Option<u32>,
    words: Option<&str>,
) -> Result<Place, Refusal> {
    let at = words.map(|words| in_code(change, asked, words).ok_or_else(not_there));
    Ok(Place::File {
        path: change.path.clone(),
        stop,
        at: at.transpose()?.map(|(range, _)| range),
    })
}

fn within(
    (stop, number, thing): (u32, u32, &Thing),
    about: &About,
    (files, changes): (&[File], &[FileChange]),
) -> Result<Place, Refusal> {
    let shown = &thing.shown;
    let names = shown.version_names();
    let versions: Vec<usize> = match &about.version {
        Some(name) => {
            let wanted = plain(name).to_lowercase();
            let named = names
                .iter()
                .position(|one| plain(one).to_lowercase() == wanted);
            vec![named.ok_or_else(|| {
                Refusal::not_found("no `version` of that thing has that name: read the stop again")
            })?]
        }
        None => {
            // The page opens on what came after.
            let opened = usize::from(names.len() > 1 && names[0].eq_ignore_ascii_case("before"));
            let rest = (0..names.len()).filter(|at| *at != opened);
            std::iter::once(opened).chain(rest).collect()
        }
    };
    let words = about.place.as_deref();
    if let Shown::Code { versions: all } = shown {
        let places = versions.iter().map(|at| {
            let Code { file, lines } = &all[*at].content;
            let change = changes.iter().find(|one| one.path == *file);
            let change = change.ok_or_else(not_there)?;
            in_file(change, lines.as_deref(), Some(stop), words)
        });
        return first_good(places);
    }
    let Some(words) = words else {
        return Ok(Place::Thing {
            stop,
            thing: number,
            version: counted_from_1(versions[0]),
            at: None,
        });
    };
    first_good(versions.iter().map(|at| {
        let at = *at;
        Ok(Place::Thing {
            stop,
            thing: number,
            version: counted_from_1(at),
            at: Some(spots(shown, at, words, files)?),
        })
    }))
}

fn first_good(places: impl Iterator<Item = Result<Place, Refusal>>) -> Result<Place, Refusal> {
    let mut places = places.peekable();
    let first = places.peek().cloned().unwrap_or_else(|| Err(not_there()));
    places.find(Result::is_ok).unwrap_or(first)
}

fn counted_from_1(at: usize) -> u32 {
    u32::try_from(at + 1).unwrap_or(u32::MAX)
}

fn spots(
    shown: &Shown,
    version: usize,
    words: &str,
    files: &[File],
) -> Result<Range<Spot>, Refusal> {
    let spot = |words: &str, number| {
        let words: String = printable_line(words.trim()).chars().take(KEPT).collect();
        Spot { words, number }
    };
    if counted(shown).is_none() {
        if times(shown, version, words, (files, &[])) == 0 {
            return Err(not_there());
        }
        let words = at_most(words, KEPT, || {
            format!(
                "a `place` has at most {KEPT} characters: a few words that stand there are enough"
            )
        })?;
        let one = spot(&words, None);
        return Ok(Range {
            first: one.clone(),
            last: one,
        });
    }
    let all = standing_in(shown, version, files);
    let found = find(&all, words).ok_or_else(not_there)?;
    let at = |at: usize| spot(&all[at].words, all[at].number);
    Ok(Range {
        first: at(found.first),
        last: at(found.last),
    })
}
