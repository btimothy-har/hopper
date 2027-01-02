//! What agents do with walkthroughs: make one, find some, read one and comment on it. They read it as plain text, in the
//! names that a comment's place is said in.

use super::name;
use super::tools::text;
use crate::answer::ApiError;
use crate::clock::day;
use crate::machine::Machine;
use crate::now;
use crate::walkthroughs::{self, Made};
use hopper_domain::attachments::size_words;
use hopper_domain::walkthroughs::{
    About, Compared, Cut, File, FileChange, FileType, Place, Shown, Side, Source, Stop, Version,
    WalkthroughNumber, lines_of, locate, shown_lines,
};
use hopper_domain::{Caller, Refusal, WorksiteKey};
use hopper_engine::tools::{
    CommentOnWalkthrough, FindWalkthroughs, MakeWalkthrough, ReadWalkthrough,
};
use hopper_protocol::{ChangedFile, KeepComment, WalkthroughDetail};
use hopper_store::{Store, WalkthroughFilter};
use serde_json::{Value, json};

/// How many are found when nobody says how many.
const FOUND: usize = 20;
/// The most of one answer, in characters. An engine may cut what is much longer, and not say so.
const PAGE: usize = 30_000;

pub(super) fn make(
    store: &Store,
    machine: &dyn Machine,
    caller: &Caller,
    wanted: &MakeWalkthrough,
    key: &str,
) -> Result<String, ApiError> {
    if !wanted.folder.is_absolute() {
        return Err(ApiError::invalid(
            "give the full path of the folder, from the root",
        ));
    }
    let payload = wanted.folder.join("walkthrough.json");
    let made = walkthroughs::make(store, machine, caller, (wanted.ticket, &payload, Some(key)))?;
    let (number, told) = (made.walkthrough.number, &made.told);
    let mut said = format!(
        "Made as {number}. Nobody is told of it, so name {number} where you tell of the work."
    );
    if let Some(compared) = compared(&made) {
        said.push_str(&format!("\n\n{compared}"));
    }
    if !told.is_empty() {
        said.push_str("\n\nThis does not fit in it:");
        for one in told {
            said.push_str(&format!("\n- {one}"));
        }
        said.push_str(&format!(
            "\n\nTo put that right, change the files and make another one: it takes the place of {number}."
        ));
    }
    Ok(said)
}

/// What its diff was taken from, so that an agent sees when it named another change than it meant.
fn compared(made: &Made) -> Option<String> {
    let counted = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let files = counted(made.changed, "file");
    Some(match (made.shows.as_ref()?, made.changed) {
        (Compared::Work { .. }, 0) => "The diff is empty: your working copy has nothing that the main branch lacks. To \
             show a change that is merged, or one from elsewhere, name it in `change`, as the walkthrough skill says, \
             and make another one."
            .to_owned(),
        (Compared::Work { .. }, _) => format!("The diff has {files}: your work in progress."),
        (Compared::Commits { to, .. }, 0) => format!(
            "It has no diff and shows the code as it is at {}. If you meant a change, give as `from` a commit from \
             before it.",
            short(to)
        ),
        (Compared::Commits { .. }, _) => {
            let all = made.commits as usize;
            let mut said = format!("The diff has {files}, {}:", counted(all, "commit"));
            for (id, title) in &made.newest {
                said.push_str(&format!("\n- {} {title}", short(id)));
            }
            if all > made.newest.len() {
                said.push_str(&format!("\n- and {} before these", all - made.newest.len()));
            }
            if all > 1 {
                said.push_str(
                    "\nWhere the first or the last of them does not belong to what you show, name a narrower range \
                     and make another one.",
                );
            }
            said
        }
    })
}

/// A commit's id, as long as people write it.
fn short(id: &str) -> &str {
    id.get(..7).unwrap_or(id)
}

pub(super) fn find(
    store: &Store,
    caller: &Caller,
    worksite: &WorksiteKey,
    wanted: FindWalkthroughs,
) -> Result<String, ApiError> {
    let filter = WalkthroughFilter {
        worksite: Some(worksite.clone()),
        ticket: wanted.ticket,
        search: wanted.words,
        limit: Some(wanted.limit.unwrap_or(FOUND)),
    };
    let found = store.walkthroughs(caller, &filter)?;
    if found.walkthroughs.is_empty() {
        return Ok(match (&filter.search, filter.ticket) {
            (None, None) => "There is no walkthrough here yet.",
            _ => "No walkthrough here matches that. Try other words, or none for the newest.",
        }
        .to_owned());
    }
    let all = found.walkthroughs.iter().map(|one| {
        let mut line = json!({
            "walkthrough": one.number.to_string(),
            "title": one.title,
            "ticket": format!("{} {}", one.ticket.number, one.ticket.title),
            "made_by": name(&one.author),
            "on": day(one.at),
            "stops": one.stop_count,
            "comments": one.sent,
        });
        if let Some(newer) = one.newer {
            line["newer"] = json!(newer.to_string());
        }
        line
    });
    let mut said = json!({"walkthroughs": all.collect::<Vec<Value>>()});
    if found.more {
        said["more"] = json!("There are more: raise limit, or use other words");
    }
    Ok(text(&said))
}

pub(super) fn read(
    store: &Store,
    caller: &Caller,
    worksite: &WorksiteKey,
    wanted: &ReadWalkthrough,
) -> Result<String, ApiError> {
    let number = wanted.number;
    let whole = store.walkthrough(caller, worksite, number)?;
    let mut said = String::new();
    if let Some(stop) = wanted.stop {
        let content = Content {
            store,
            caller,
            worksite,
            number,
        };
        said.push_str(&content.stop(&whole, stop)?);
    }
    if let Some(path) = &wanted.file {
        let diff = store.walkthrough_diff(caller, worksite, number, Some(path))?;
        for file in &diff.files {
            said.push_str(&format!("{}:\n{}", file.path, lines(file, None)));
        }
    }
    if said.is_empty() {
        said = overview(&whole);
    }
    page(&said, wanted.page.unwrap_or(1))
}

/// One part of a long text. It ends with a line where it can.
fn page(all: &str, wanted: usize) -> Result<String, ApiError> {
    let mut pages = Vec::new();
    let mut left = all.trim_end();
    while let Some((end, _)) = left.char_indices().nth(PAGE) {
        let end = left[..end].rfind('\n').map_or(end, |at| at + 1);
        let (one, rest) = left.split_at(end);
        pages.push(one);
        left = rest;
    }
    pages.push(left);
    let count = pages.len();
    let one = wanted.checked_sub(1).and_then(|at| pages.get(at));
    let one =
        one.ok_or_else(|| Refusal::invalid(format!("it has {count} pages, counted from 1")))?;
    Ok(match count {
        1 => (*one).to_owned(),
        _ if wanted < count => format!(
            "{}\n\n(Page {wanted} of {count}. Read on with `page` {}.)",
            one.trim_end_matches('\n'),
            wanted + 1
        ),
        _ => format!("{one}\n\n(Page {wanted} of {count}, the last.)"),
    })
}

/// Everything but the contents, with their sizes.
fn overview(whole: &WalkthroughDetail) -> String {
    let about = &whole.walkthrough;
    let mut said = format!(
        "{} \"{}\"\nFor ticket {} \"{}\", made by {} on {}.",
        about.number,
        about.title,
        about.ticket.number,
        about.ticket.title,
        name(&about.author),
        day(about.at)
    );
    if let Some(newer) = about.newer {
        said.push_str(&format!(" {newer} is the newest one for that ticket."));
    }
    match &whole.shows {
        Some(Compared::Work { .. }) => said.push_str("\nIt shows work in progress."),
        Some(Compared::Commits {
            name,
            pulls,
            from,
            to,
        }) => {
            let pulls = pulls.iter().map(|pull| format!(", {pull}"));
            let pulls = pulls.collect::<String>();
            let from = from.as_deref().map_or("the beginning", short);
            let between = format!("compared from {from} to {}", short(to));
            said.push_str(&format!("\nIt shows: {name}{pulls} ({between})."));
        }
        None => {}
    }
    for (n, stop) in (1..).zip(&whole.stops) {
        said.push_str(&format!("\n\n## Stop {n}: {}", stop.title));
        if !stop.words.trim().is_empty() {
            said.push_str(&format!("\n{}", stop.words.trim()));
        }
        if !stop.show.is_empty() {
            said.push_str("\nShows:");
        }
        for thing in &stop.show {
            said.push_str(&format!("\n- \"{}\", {}", thing.name, thing.shown.kind()));
            if !thing.from.is_empty() {
                said.push_str(&format!(" (from: {})", thing.from));
            }
            let versions = in_short(&thing.shown, whole).into_iter();
            let versions = versions.filter(|one| !one.is_empty());
            let versions = versions.collect::<Vec<_>>().join("; ");
            said.push_str(&format!(": {versions}"));
        }
    }
    if !whole.changes.is_empty() {
        said.push_str("\n\n## Files of the change");
        for file in &whole.changes {
            said.push_str(&format!("\n- {}", changed(file)));
        }
    }
    if !whole.comments.is_empty() {
        said.push_str("\n\n## Comments");
        for one in &whole.comments {
            let text = one.text.replace('\n', "\n   ");
            let (by, at) = (name(&one.author), &one.label);
            said.push_str(&format!("\n{}. {by}, {at}: {text}", one.number));
        }
    }
    said.push_str(&format!(
        "\n\n(The contents come with `stop`, such as {{\"number\": {}, \"stop\": 1}}.)",
        about.number.0
    ));
    said
}

fn changed(file: &ChangedFile) -> String {
    let mut said = format!("{}, {}", file.path, file.kind.as_str());
    if let Some(was) = &file.was {
        said.push_str(&format!(", was {was}"));
    }
    if file.added + file.removed > 0 {
        said.push_str(&format!(", +{} -{}", file.added, file.removed));
    }
    match file.stop {
        Some(stop) => said.push_str(&format!(", shown at stop {stop}")),
        None => said.push_str(", shown at no stop"),
    }
    said
}

/// Each version in a few words: its name, and how much there is of it.
fn in_short(shown: &Shown, whole: &WalkthroughDetail) -> Vec<String> {
    fn each<T>(versions: &[Version<T>], about: impl Fn(&T) -> String) -> Vec<String> {
        let one = |one: &Version<T>| match one.name.as_str() {
            "" => about(&one.content),
            name => format!("{name}, {}", about(&one.content)),
        };
        versions.iter().map(one).collect()
    }
    match shown {
        Shown::Code { versions } => each(versions, |code| match &code.lines {
            Some(lines) => format!("{} lines {lines}", code.file),
            None => code.file.clone(),
        }),
        Shown::Text { versions }
        | Shown::Table { versions }
        | Shown::Chart { versions, .. }
        | Shown::Diagram { versions }
        | Shown::Page { versions } => each(versions, |source| {
            size_words(match source {
                Source::Text { text } => text.len() as u64,
                Source::File { file } => {
                    let file = whole.files.iter().find(|one| one.name == *file);
                    file.map_or(0, |file| file.size)
                }
            })
        }),
        Shown::Pictures { versions } => each(versions, |pictures| match pictures.steps.len() {
            1 => "1 picture".to_owned(),
            count => format!("{count} pictures"),
        }),
        Shown::Link { versions } => each(versions, |link| link.url.clone()),
    }
}

/// The lines of a file, each with the number that it has now. One that was removed has none, and a `-`.
fn lines(file: &FileChange, asked: Option<&str>) -> String {
    match file.cut {
        Some(Cut::Binary) => return "It is no text.\n".to_owned(),
        Some(Cut::TooLarge) => return "It was too large to be kept.\n".to_owned(),
        Some(Cut::Parts) | None => {}
    }
    let lines = match asked {
        Some(asked) => shown_lines(file, Some(asked)),
        None => lines_of(file),
    };
    let mut said = String::new();
    let mut next = None;
    for line in lines {
        let number = match line.side {
            Side::Now => {
                if next.is_some_and(|next| next != line.number) {
                    said.push_str("    …\n");
                }
                next = Some(line.number + 1);
                line.number.to_string()
            }
            Side::Before => String::new(),
        };
        said.push_str(&format!("{number:>5} {}\n", line.signed));
    }
    said
}

/// Reads what is not in a walkthrough's detail.
struct Content<'a> {
    store: &'a Store,
    caller: &'a Caller,
    worksite: &'a WorksiteKey,
    number: WalkthroughNumber,
}

impl Content<'_> {
    fn file(&self, name: &str) -> Result<Vec<u8>, ApiError> {
        let Self {
            store,
            caller,
            worksite,
            number,
        } = self;
        Ok(store.walkthrough_file(caller, worksite, *number, name)?.1)
    }

    fn source(&self, source: &Source) -> Result<String, ApiError> {
        Ok(match source {
            Source::Text { text } => text.clone(),
            Source::File { file } => String::from_utf8_lossy(&self.file(file)?).into_owned(),
        })
    }

    fn code(&self, path: &str, lines_asked: Option<&str>) -> Result<String, ApiError> {
        let diff =
            (self.store).walkthrough_diff(self.caller, self.worksite, self.number, Some(path))?;
        let shown = diff.files.iter().map(|file| lines(file, lines_asked));
        Ok(shown.collect())
    }

    /// Everything that a stop shows, whole.
    fn stop(&self, whole: &WalkthroughDetail, number: u32) -> Result<String, ApiError> {
        let at = usize::try_from(number)
            .ok()
            .and_then(|at| at.checked_sub(1));
        let stop: Option<&Stop> = at.and_then(|at| whole.stops.get(at));
        let count = whole.stops.len();
        let stop = stop
            .ok_or_else(|| Refusal::not_found(format!("it has {count} stops, counted from 1")))?;
        let mut said = format!("Stop {number} of {}: {}\n", self.number, stop.title);
        for thing in &stop.show {
            said.push_str(&format!("\n## \"{}\", {}", thing.name, thing.shown.kind()));
            if !thing.from.is_empty() {
                said.push_str(&format!(" (from: {})", thing.from));
            }
            said.push('\n');
            let contents = self.contents(&thing.shown)?;
            for (name, content) in thing.shown.version_names().into_iter().zip(contents) {
                if !name.is_empty() {
                    said.push_str(&format!("### {name}\n"));
                }
                said.push_str(content.trim_end_matches('\n'));
                said.push('\n');
            }
        }
        if stop.show.is_empty() {
            said.push_str("It shows nothing beside its words.\n");
        }
        Ok(said)
    }

    /// What each version of a thing holds.
    fn contents(&self, shown: &Shown) -> Result<Vec<String>, ApiError> {
        match shown {
            Shown::Code { versions } => {
                let code = versions.iter().map(|one| &one.content);
                code.map(|code| {
                    let lines = self.code(&code.file, code.lines.as_deref())?;
                    Ok(format!("{}:\n{lines}", code.file))
                })
                .collect()
            }
            Shown::Text { versions }
            | Shown::Table { versions }
            | Shown::Chart { versions, .. }
            | Shown::Diagram { versions }
            | Shown::Page { versions } => versions
                .iter()
                .map(|one| self.source(&one.content))
                .collect(),
            Shown::Pictures { versions } => Ok(versions
                .iter()
                .map(|one| {
                    let steps = (1..).zip(&one.content.steps);
                    let steps =
                        steps.map(|(n, step)| format!("{n}. {} ({})\n", step.text, step.file));
                    format!(
                        "Pictures, of which only the words are here:\n{}",
                        steps.collect::<String>()
                    )
                })
                .collect()),
            Shown::Link { versions } => {
                Ok(versions.iter().map(|one| one.content.url.clone()).collect())
            }
        }
    }
}

pub(super) fn comment(
    store: &Store,
    caller: &Caller,
    worksite: &WorksiteKey,
    wanted: CommentOnWalkthrough,
    key: String,
) -> Result<String, ApiError> {
    let number = wanted.number;
    let about = About {
        stop: wanted.stop,
        thing: wanted.thing,
        version: wanted.version,
        place: wanted.place,
    };
    let place = match wanted.answers {
        // It stands where that one does, whatever else was filled in.
        Some(number) => Place::Comment { number },
        None => {
            let whole = store.walkthrough(caller, worksite, number)?;
            let texts = whole
                .files
                .iter()
                .filter(|file| file.kind == FileType::Text);
            let content = |file: &hopper_protocol::WalkthroughFile| {
                let (_, content) = store.walkthrough_file(caller, worksite, number, &file.name)?;
                let name = file.name.clone();
                Ok::<_, ApiError>(File { name, content })
            };
            let (files, changes) = match about.thing {
                Some(_) => (
                    texts.map(content).collect::<Result<Vec<_>, _>>()?,
                    store
                        .walkthrough_diff(caller, worksite, number, None)?
                        .files,
                ),
                None => (Vec::new(), Vec::new()),
            };
            locate(&about, &whole.stops, (&files, &changes))?
        }
    };
    let text = wanted.text;
    let key = Some(key);
    let keep = KeepComment { place, text, key };
    let written = store.write_comment(caller, worksite, number, &keep, now())?;
    Ok(format!(
        "Written as comment {} on {number}: {}.",
        written.number, written.label
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_answer_is_read_page_by_page_and_loses_nothing() {
        let line = "é".repeat(99) + "\n";
        for all in [line.repeat(700), "é".repeat(70_000)] {
            let pages: Vec<String> = (1..=3).map(|n| page(&all, n).expect("a page")).collect();
            assert!(pages[0].ends_with("(Page 1 of 3. Read on with `page` 2.)"));
            assert!(pages[2].ends_with("(Page 3 of 3, the last.)"));
            let count = |text: &str| text.chars().filter(|c| *c == 'é').count();
            let read: usize = pages.iter().map(|one| count(one)).sum();
            assert_eq!(read, count(&all));
            assert!(pages.iter().all(|one| one.chars().count() < PAGE + 100));
            assert!(page(&all, 4).is_err() && page(&all, 0).is_err());
        }
        assert_eq!(page("short\n", 1).expect("a page"), "short");
    }
}
