//! A payload as an agent wrote it, and the tidy form that is made of it. What can be understood is taken. What cannot is
//! refused, in words that say where it is and what to do.

use super::files::file_name;
use super::places::{is_in_code, is_there};
use super::{
    Code, Draw, File, FileChange, FileType, Link, MAX_CHANGES, MAX_MADE, MAX_PAYLOAD, MAX_STEPS,
    MAX_STOPS, MAX_THINGS, MAX_VERSIONS, Pictures, Shown, Source, Step, Stop, Thing, Version,
};
use crate::text::{at_most, printable_line};
use crate::{Refusal, attachments::size_words};
use std::collections::{BTreeMap, BTreeSet};

const MAX_LINE: usize = 200;
const MAX_WORDS: usize = 8000;
const MAX_CAPTION: usize = 500;
const MAX_URL: usize = 2000;
const MAX_PLACE: usize = 500;
const MAX_LETTER: usize = 3;
const KINDS: &str = "code, text, table, chart, diagram, pictures, link or page";

/// Words that may also come as a number, or as a list of them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(untagged))]
pub enum Words {
    One(String),
    Number(i64),
    Many(Vec<Words>),
}

impl Words {
    fn joined(&self, by: &str) -> String {
        match self {
            Self::One(text) => text.clone(),
            Self::Number(n) => n.to_string(),
            Self::Many(all) => {
                let all: Vec<String> = all.iter().map(|one| one.joined(by)).collect();
                all.join(by)
            }
        }
    }
}

/// What nobody knows is passed over.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct Draft {
    pub title: Option<Words>,
    pub stops: Option<Vec<DraftStop>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct DraftStop {
    pub title: Option<Words>,
    pub words: Option<Words>,
    pub show: Option<Vec<DraftThing>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct DraftThing {
    pub kind: Option<Words>,
    pub name: Option<Words>,
    pub from: Option<Words>,
    pub draw: Option<Words>,
    pub versions: Option<Vec<DraftVersion>>,
    /// Its content, when it has no versions.
    pub text: Option<Words>,
    pub file: Option<Words>,
    pub url: Option<Words>,
    pub lines: Option<Words>,
    pub steps: Option<Vec<DraftStep>>,
    pub points: Option<BTreeMap<String, Words>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct DraftVersion {
    pub name: Option<Words>,
    pub text: Option<Words>,
    pub file: Option<Words>,
    pub url: Option<Words>,
    pub lines: Option<Words>,
    pub steps: Option<Vec<DraftStep>>,
    pub points: Option<BTreeMap<String, Words>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct DraftStep {
    pub file: Option<Words>,
    pub text: Option<Words>,
}

/// A payload that may be kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub title: String,
    pub stops: Vec<Stop>,
    /// The names of the files that it uses, each once.
    pub files: BTreeSet<String>,
}

impl DraftThing {
    fn kind(&self) -> String {
        let kind = self.kind.as_ref().map(|kind| kind.joined(" "));
        kind.unwrap_or_default().trim().to_lowercase()
    }

    /// Its versions. A thing with content of its own has one without a name.
    fn all(&self) -> Vec<DraftVersion> {
        match &self.versions {
            Some(versions) if !versions.is_empty() => versions.clone(),
            _ => vec![DraftVersion {
                name: None,
                text: self.text.clone(),
                file: self.file.clone(),
                url: self.url.clone(),
                lines: self.lines.clone(),
                steps: self.steps.clone(),
                points: None,
            }],
        }
    }
}

impl Draft {
    fn versions(&self) -> impl Iterator<Item = (bool, DraftVersion)> {
        let stops = self.stops.iter().flatten();
        let things = stops.flat_map(|stop| stop.show.iter().flatten());
        things.flat_map(|thing| {
            let is_code = thing.kind() == "code";
            thing.all().into_iter().map(move |one| (is_code, one))
        })
    }

    /// The files beside the payload that it names, for whoever fetches them. A name that [`check`] refuses is left out.
    pub fn files(&self) -> BTreeSet<String> {
        let named = self.versions().filter(|(is_code, _)| !is_code);
        let named = named.flat_map(|(_, one)| {
            let steps = one.steps.into_iter().flatten().filter_map(|step| step.file);
            let file = one.file.filter(|_| one.text.is_none());
            file.into_iter().chain(steps)
        });
        named
            .filter_map(|name| file_name(&name.joined("")))
            .collect()
    }

    /// The files of the repository that it shows.
    pub fn code(&self) -> BTreeSet<String> {
        let named = self.versions().filter(|(is_code, _)| *is_code);
        let named = named.filter_map(|(_, one)| one.file);
        named
            .filter_map(|name| file_name(&name.joined("")))
            .collect()
    }
}

/// One line, whatever breaks it has.
fn line(raw: Option<&Words>, most: usize, what: &str) -> Result<String, Refusal> {
    let text = raw.map(|raw| raw.joined(" ")).unwrap_or_default();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let long = || format!("{what} is too long: it has at most {most} characters");
    Ok(printable_line(&at_most(&text, most, long)?))
}

fn points(
    raw: Option<&BTreeMap<String, Words>>,
    at: &str,
) -> Result<BTreeMap<String, String>, Refusal> {
    let mut found = BTreeMap::new();
    for (letter, place) in raw.into_iter().flatten() {
        let letter: String = letter.chars().filter(|c| c.is_alphanumeric()).collect();
        let place = place.joined("\n");
        if letter.is_empty() || letter.chars().count() > MAX_LETTER || place.trim().is_empty() {
            continue;
        }
        let long = || {
            format!(
                "{at}: a place in `points` has at most {MAX_PLACE} characters: a few words that stand there are enough"
            )
        };
        found.insert(letter, at_most(&place, MAX_PLACE, long)?);
    }
    Ok(found)
}

struct Checking<'a> {
    files: &'a [File],
    changes: &'a [FileChange],
    /// The files that are used, each with the first thing that does.
    used: BTreeMap<String, String>,
}

impl Checking<'_> {
    fn file(&mut self, raw: &Words, at: &str, is_picture: bool) -> Result<String, Refusal> {
        let raw = raw.joined("");
        let name = file_name(&raw).ok_or_else(|| {
            Refusal::invalid(format!(
                "{at}: a `file` is a path beside walkthrough.json or in a folder below it, without `..`"
            ))
        })?;
        let shown = printable_line(&name);
        let file = self.files.iter().find(|file| file.name == name);
        let file = file.ok_or_else(|| {
            Refusal::invalid(format!(
                "{at}: the file {shown} is not beside walkthrough.json: put it there, or take it out"
            ))
        })?;
        if file.content.iter().all(u8::is_ascii_whitespace) {
            return Err(Refusal::invalid(format!(
                "{at} has no content: the file {shown} is empty"
            )));
        }
        let kind = FileType::of(&file.content);
        let fits = kind.is_some_and(|kind| {
            if is_picture {
                kind.is_picture()
            } else {
                kind.is_text()
            }
        });
        if !fits {
            let what = if is_picture {
                "no picture: use PNG, JPEG, GIF, WebP or SVG"
            } else {
                "no text in UTF-8: for a picture use the kind `pictures`"
            };
            return Err(Refusal::invalid(format!(
                "{at}: the file {shown} is {what}"
            )));
        }
        self.used
            .entry(name.clone())
            .or_insert_with(|| at.to_owned());
        Ok(name)
    }

    fn source(&mut self, raw: &DraftVersion, at: &str) -> Result<Source, Refusal> {
        if let Some(text) = &raw.text {
            let text = text.joined("\n");
            if !text.trim().is_empty() {
                return Ok(Source::Text { text });
            }
        } else if let Some(file) = &raw.file {
            let file = self.file(file, at, false)?;
            return Ok(Source::File { file });
        }
        Err(Refusal::invalid(format!(
            "{at} has no content: give it a `text`, or a `file` beside walkthrough.json"
        )))
    }

    fn code(&self, raw: &DraftVersion, lines: Option<&Words>, at: &str) -> Result<Code, Refusal> {
        let file = raw.file.as_ref().and_then(|raw| file_name(&raw.joined("")));
        let file = file.ok_or_else(|| {
            Refusal::invalid(format!(
                "{at} shows code and needs a `file`: its path in the repository. The code itself is taken from git"
            ))
        })?;
        if !self.changes.iter().any(|change| change.path == file) {
            return Err(Refusal::invalid(format!(
                "{at}: there is no file {} in the repository as it is now: write its path from the top of the \
                 repository",
                printable_line(&file)
            )));
        }
        let lines = raw.lines.as_ref().or(lines);
        let lines = lines.map(|lines| lines.joined(", ").trim().to_owned());
        let lines = lines.filter(|lines| !lines.is_empty());
        if let Some(lines) = &lines {
            at_most(lines, MAX_LINE, || {
                format!("{at}: `lines` names the lines to show, such as \"10-32\"")
            })?;
        }
        Ok(Code { file, lines })
    }

    fn pictures(&mut self, raw: &DraftVersion, at: &str) -> Result<Pictures, Refusal> {
        // One picture may come as a file.
        let alone = raw.file.iter().map(|file| DraftStep {
            file: Some(file.clone()),
            text: raw.text.clone(),
        });
        let steps: Vec<DraftStep> = match &raw.steps {
            Some(steps) if !steps.is_empty() => steps.clone(),
            _ => alone.collect(),
        };
        if steps.is_empty() || steps.len() > MAX_STEPS {
            return Err(Refusal::invalid(format!(
                "{at} shows pictures and needs `steps`: a list of 1 to {MAX_STEPS}, each with a `file` and a caption \
                 in `text`"
            )));
        }
        let mut found = Vec::new();
        for (n, step) in (1..).zip(&steps) {
            let at = format!("{at}, step {n}");
            let file = step.file.as_ref().ok_or_else(|| {
                Refusal::invalid(format!(
                    "{at} needs a `file`: a picture beside walkthrough.json"
                ))
            })?;
            found.push(Step {
                file: self.file(file, &at, true)?,
                text: line(
                    step.text.as_ref(),
                    MAX_CAPTION,
                    &format!("{at}: the caption"),
                )?,
            });
        }
        Ok(Pictures { steps: found })
    }

    fn thing(&mut self, raw: &DraftThing, at: &str) -> Result<Thing, Refusal> {
        let versions = raw.all();
        if versions.len() > MAX_VERSIONS {
            return Err(Refusal::invalid(format!(
                "{at} has more than {MAX_VERSIONS} versions: keep those that say something"
            )));
        }
        let shared = points(raw.points.as_ref(), at)?;
        let mut all = Vec::new();
        for (n, one) in (1..).zip(&versions) {
            let here = match versions.len() {
                1 => at.to_owned(),
                _ => format!("{at}, version {n}"),
            };
            let mut name = line(one.name.as_ref(), MAX_LINE, &format!("{here}: its name"))?;
            if name.is_empty() && versions.len() > 1 {
                name = format!("Version {n}");
            }
            let mut points_here = shared.clone();
            points_here.extend(points(one.points.as_ref(), &here)?);
            all.push((here, one, name, points_here));
        }
        /// The versions with the content that `each` makes of every one.
        fn made<T>(
            all: Vec<(String, &DraftVersion, String, BTreeMap<String, String>)>,
            mut each: impl FnMut(&DraftVersion, &str) -> Result<T, Refusal>,
        ) -> Result<Vec<Version<T>>, Refusal> {
            let version = |(at, raw, name, points): (String, &DraftVersion, _, _)| {
                Ok(Version {
                    name,
                    content: each(raw, &at)?,
                    points,
                })
            };
            all.into_iter().map(version).collect()
        }
        let kind = raw.kind();
        let shown = match kind.as_str() {
            "code" => Shown::Code {
                versions: made(all, |one, at| self.code(one, raw.lines.as_ref(), at))?,
            },
            "text" => Shown::Text {
                versions: made(all, |one, at| self.source(one, at))?,
            },
            "table" => Shown::Table {
                versions: made(all, |one, at| self.source(one, at))?,
            },
            "chart" => Shown::Chart {
                draw: match raw.draw.as_ref().map(|draw| draw.joined("")) {
                    Some(draw) if draw.trim() == "lines" => Draw::Lines,
                    _ => Draw::Bars,
                },
                versions: made(all, |one, at| self.source(one, at))?,
            },
            "diagram" => Shown::Diagram {
                versions: made(all, |one, at| self.source(one, at))?,
            },
            "pictures" => Shown::Pictures {
                versions: made(all, |one, at| self.pictures(one, at))?,
            },
            "link" => Shown::Link {
                versions: made(all, link)?,
            },
            "page" => Shown::Page {
                versions: made(all, |one, at| self.source(one, at))?,
            },
            _ => {
                return Err(Refusal::invalid(format!(
                    "{at} needs a `kind` that is there: {KINDS}"
                )));
            }
        };
        let mut name = line(raw.name.as_ref(), MAX_LINE, &format!("{at}: its `name`"))?;
        if name.is_empty() {
            name = match shown.code().next() {
                Some(code) => name_of(&code.file),
                None => {
                    let (first, rest) = kind.split_at(1);
                    first.to_uppercase() + rest
                }
            };
        }
        let from = line(raw.from.as_ref(), MAX_LINE, &format!("{at}: its `from`"))?;
        Ok(Thing { name, from, shown })
    }
}

fn link(raw: &DraftVersion, at: &str) -> Result<Link, Refusal> {
    let url = raw.url.as_ref().map(|url| url.joined("").trim().to_owned());
    let url = url.unwrap_or_default();
    let low = url.to_ascii_lowercase();
    let is_web = low.starts_with("http://") || low.starts_with("https://");
    let is_plain = !url.chars().any(|c| c.is_whitespace() || c.is_control());
    if !is_web || !is_plain || url.len() > MAX_URL {
        return Err(Refusal::invalid(format!(
            "{at} needs a `url` that begins with http:// or https://, with at most {MAX_URL} characters"
        )));
    }
    Ok(Link { url })
}

/// What a path is called where a thing has no name of its own: the end of it, when it is long.
fn name_of(path: &str) -> String {
    let words = path.split_whitespace().collect::<Vec<_>>().join(" ");
    let over = words.chars().count().saturating_sub(MAX_LINE);
    let end: String = words.chars().skip(over).collect();
    printable_line(end.trim())
}

/// What a thing, a version, a step or a place costs beside its texts.
const EACH_COSTS: usize = 64;

/// What is kept of a thing, in bytes.
fn size_of(thing: &Thing) -> usize {
    fn all<T>(versions: &[Version<T>], content: impl Fn(&T) -> usize) -> usize {
        let size = |one: &Version<T>| {
            let points = one
                .points
                .iter()
                .map(|(a, b)| a.len() + b.len() + EACH_COSTS);
            one.name.len() + points.sum::<usize>() + content(&one.content) + EACH_COSTS
        };
        versions.iter().map(size).sum()
    }
    let shown = match &thing.shown {
        Shown::Text { versions }
        | Shown::Table { versions }
        | Shown::Chart { versions, .. }
        | Shown::Diagram { versions }
        | Shown::Page { versions } => all(versions, |source| match source {
            Source::Text { text } => text.len(),
            Source::File { file } => file.len(),
        }),
        Shown::Code { versions } => all(versions, |code| {
            code.file.len() + code.lines.as_ref().map_or(0, String::len)
        }),
        Shown::Pictures { versions } => all(versions, |pictures| {
            let steps = pictures.steps.iter();
            steps
                .map(|step| step.file.len() + step.text.len() + EACH_COSTS)
                .sum()
        }),
        Shown::Link { versions } => all(versions, |link| link.url.len()),
    };
    thing.name.len() + thing.from.len() + shown + EACH_COSTS
}

/// Refuses what is more than a walkthrough may have, and names what takes the most of it.
fn check_sizes(
    title: &str,
    stops: &[Stop],
    files: &[File],
    used: &BTreeMap<String, String>,
) -> Result<(), Refusal> {
    let words = |bytes: usize| size_words(bytes as u64);
    let things = || {
        (1..).zip(stops).flat_map(|(n, stop)| {
            let things = (1..).zip(&stop.show);
            things.map(move |(m, thing)| (size_of(thing), format!("stop {n}, thing {m}")))
        })
    };
    let stops = stops
        .iter()
        .map(|stop| stop.title.len() + stop.words.len() + EACH_COSTS);
    let payload =
        title.len() + stops.sum::<usize>() + things().map(|(size, _)| size).sum::<usize>();
    if payload > MAX_PAYLOAD {
        let largest = things().max_by_key(|(size, _)| *size);
        let largest = largest.map_or(String::new(), |(size, at)| {
            format!(", and {at} has the most of it, {}", words(size))
        });
        return Err(Refusal::invalid(format!(
            "walkthrough.json holds {}{largest}. At most {} may stand in it: put long content into files beside it",
            words(payload),
            words(MAX_PAYLOAD)
        )));
    }
    let used = files
        .iter()
        .filter_map(|file| Some((file, used.get(&file.name)?)));
    let all = payload
        + used
            .clone()
            .map(|(file, _)| file.content.len())
            .sum::<usize>();
    if all > MAX_MADE {
        let largest = used.max_by_key(|(file, _)| file.content.len());
        let largest = largest.map_or(String::new(), |(file, at)| {
            let size = words(file.content.len());
            let name = printable_line(&file.name);
            format!(", and the file {name} of {at} has the most of it, {size}")
        });
        return Err(Refusal::invalid(format!(
            "the walkthrough and its files have {} together{largest}. At most {} are kept: show a part of it, or make \
             a picture smaller",
            words(all),
            words(MAX_MADE)
        )));
    }
    Ok(())
}

/// Makes the tidy form of a payload, or says what has to be put right. `changes` has the files of the repository that it
/// shows, whether or not they changed.
pub fn check(draft: &Draft, files: &[File], changes: &[FileChange]) -> Result<Checked, Refusal> {
    let title = line(draft.title.as_ref(), MAX_LINE, "the walkthrough's `title`")?;
    if title.is_empty() {
        return Err(Refusal::invalid(
            "a walkthrough needs a `title`: one line that says what the work does",
        ));
    }
    let drafts = draft.stops.as_deref().unwrap_or_default();
    if drafts.is_empty() || drafts.len() > MAX_STOPS {
        return Err(Refusal::invalid(format!(
            "a walkthrough needs `stops`: a list of 1 to {MAX_STOPS}. Three to six are usual"
        )));
    }
    let mut checking = Checking {
        files,
        changes,
        used: BTreeMap::new(),
    };
    let mut stops = Vec::new();
    for (n, raw) in (1..).zip(drafts) {
        let title = line(
            raw.title.as_ref(),
            MAX_LINE,
            &format!("stop {n}: its `title`"),
        )?;
        if title.is_empty() {
            return Err(Refusal::invalid(format!(
                "stop {n} needs a `title`: one line that says what is so"
            )));
        }
        let words = raw.words.as_ref().map(|words| words.joined("\n\n"));
        let words = at_most(&words.unwrap_or_default(), MAX_WORDS, || {
            format!(
                "stop {n}: its `words` have at most {MAX_WORDS} characters: make another stop of some"
            )
        })?;
        let things = raw.show.as_deref().unwrap_or_default();
        if things.len() > MAX_THINGS {
            return Err(Refusal::invalid(format!(
                "stop {n} shows more than {MAX_THINGS} things: keep the one or two that explain best"
            )));
        }
        let show = (1..).zip(things);
        let show = show.map(|(m, raw)| checking.thing(raw, &format!("stop {n}, thing {m}")));
        let show = show.collect::<Result<_, _>>()?;
        stops.push(Stop { title, words, show });
    }
    let used = checking.used;
    check_sizes(&title, &stops, files, &used)?;
    let diff: usize = changes.iter().map(FileChange::size).sum();
    if diff > MAX_CHANGES {
        return Err(Refusal::invalid(format!(
            "the change touches {} files, which are too many for a walkthrough",
            changes.len()
        )));
    }
    Ok(Checked {
        title,
        stops,
        files: used.into_keys().collect(),
    })
}

/// The letters that stand in front of a paragraph, such as `(A)`.
fn letters(words: &str) -> BTreeSet<String> {
    let letter = |line: &str| {
        let (letter, _) = line.trim_start().strip_prefix('(')?.split_once(')')?;
        let is_letter = letter.len() == 1 && letter.bytes().all(|b| b.is_ascii_uppercase());
        is_letter.then(|| letter.to_owned())
    };
    words.lines().filter_map(letter).collect()
}

/// The letters that point into a thing, each with whether its place was found in any of the versions.
fn pointed(thing: &Thing, files: &[File], changes: &[FileChange]) -> BTreeMap<String, bool> {
    let mut found: BTreeMap<String, bool> = BTreeMap::new();
    let mut note = |points: &BTreeMap<String, String>, is_in: &dyn Fn(&str) -> bool| {
        for (letter, place) in points {
            *found.entry(letter.clone()).or_default() |= is_in(place);
        }
    };
    match &thing.shown {
        Shown::Code { versions } => versions.iter().for_each(|one| {
            let change = changes.iter().find(|it| it.path == one.content.file);
            note(&one.points, &|place| {
                change.is_some_and(|it| is_in_code(it, place))
            });
        }),
        Shown::Text { versions }
        | Shown::Table { versions }
        | Shown::Chart { versions, .. }
        | Shown::Diagram { versions }
        | Shown::Page { versions } => versions.iter().for_each(|one| {
            let text = text_of(&one.content, files);
            note(&one.points, &|place| is_there(text, place));
        }),
        Shown::Pictures { versions } => versions.iter().for_each(|one| {
            let captions = one.content.steps.iter().map(|step| step.text.as_str());
            let captions = captions.collect::<Vec<_>>().join("\n");
            note(&one.points, &|place| is_there(&captions, place));
        }),
        // Nobody knows what stands at an address.
        Shown::Link { versions } => versions
            .iter()
            .for_each(|one| note(&one.points, &|_| false)),
    }
    found
}

/// What whoever made a walkthrough may want to put right in another one. None of it keeps this one from being kept.
pub fn told(checked: &Checked, files: &[File], changes: &[FileChange]) -> Vec<String> {
    let mut said = Vec::new();
    for (n, stop) in (1..).zip(&checked.stops) {
        let letters = letters(&stop.words);
        let mut placed = BTreeSet::new();
        for (m, thing) in (1..).zip(&stop.show) {
            for (letter, is_found) in pointed(thing, files, changes) {
                if !is_found {
                    said.push(format!(
                        "stop {n}, thing {m}: the place of ({letter}) was not found there, so the letter may point \
                         nowhere"
                    ));
                }
                placed.insert(letter);
            }
        }
        for letter in letters.difference(&placed) {
            said.push(format!(
                "stop {n}: ({letter}) has no place in the `points` of anything there, so it stands as plain words"
            ));
        }
        for letter in placed.difference(&letters) {
            said.push(format!(
                "stop {n}: ({letter}) has a place and stands in front of no paragraph of the words"
            ));
        }
    }
    said
}

fn text_of<'a>(source: &'a Source, files: &'a [File]) -> &'a str {
    match source {
        Source::Text { text } => text,
        Source::File { file } => {
            let file = files.iter().find(|one| one.name == *file);
            let text = file.and_then(|file| std::str::from_utf8(&file.content).ok());
            text.unwrap_or_default()
        }
    }
}
