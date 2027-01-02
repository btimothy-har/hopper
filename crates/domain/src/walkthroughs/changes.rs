//! The diff of a walkthrough, as Hopper took it from git. Nobody can make a change smaller for it, so lines that do not
//! fit are left out, and the file says so. Every file is named.

use crate::tickets::words;

/// The most that the diff of one walkthrough has, in bytes.
pub const MAX_CHANGES: usize = 4 * 1024 * 1024;
/// The most that one file of it has.
pub const MAX_WHOLE: usize = 512 * 1024;
/// The lines that stand around a change where a file is not there as a whole.
pub const AROUND: usize = 3;
/// What a line costs beside its text. So a file of empty lines counts too.
const LINE_COSTS: usize = 4;
/// What a file costs beside its lines and its paths.
const FILE_COSTS: usize = 100;

words!(
    ChangeKind {
        New = "new",
        /// Also one that only moved.
        Changed = "changed",
        Removed = "removed",
        /// A stop shows it, and the change left it alone.
        Unchanged = "unchanged",
    }
);

words!(
    /// Why some of a file is not there.
    Cut {
        /// It is large, so it has what changed and a few lines around that.
        Parts = "parts",
        /// It is no text. It has no lines.
        Binary = "binary",
        /// Even what changed in it is too much. It has no lines.
        TooLarge = "too_large",
    }
);

words!(
    /// On which side of a change a line is.
    Side {
        /// As the file is now.
        Now = "now",
        /// Among what was removed, in the numbers of the file as it was.
        Before = "before",
    }
);

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FileChange {
    pub path: String,
    /// Where it was before, when it moved.
    pub was: Option<String>,
    pub kind: ChangeKind,
    pub added: u32,
    pub removed: u32,
    /// `None` when the file is there as a whole, in one part.
    pub cut: Option<Cut>,
    pub parts: Vec<Part>,
}

/// Lines that follow each other.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Part {
    /// The number that its first line has now, or would have if it was removed.
    pub now: u32,
    /// The same, of the file before.
    pub before: u32,
    /// Each with its sign in front: `+` for a new line, `-` for a removed one and a space for one that stayed.
    pub lines: Vec<String>,
}

impl Part {
    /// Each line with its side, its number there and its text.
    pub fn numbered(&self) -> impl Iterator<Item = (Side, u32, &str)> {
        let (mut now, mut before) = (self.now, self.before);
        self.lines.iter().map(move |line| {
            let text = line.get(1..).unwrap_or_default();
            match line.as_bytes().first() {
                Some(b'-') => {
                    before += 1;
                    (Side::Before, before - 1, text)
                }
                sign => {
                    now += 1;
                    before += u32::from(sign != Some(&b'+'));
                    (Side::Now, now - 1, text)
                }
            }
        })
    }

    fn size(&self) -> usize {
        self.lines.iter().map(|line| line.len() + LINE_COSTS).sum()
    }
}

/// The highest number that a line is given. No file that is kept comes near it.
const MAX_LINES: u32 = 1_000_000_000;

impl FileChange {
    /// Whether it can be what [`fit`] leaves of a file: every line has its sign, and the counts are those of its lines.
    pub fn is_sound(&self) -> bool {
        let lines = || self.parts.iter().flat_map(|part| &part.lines);
        let count = |sign| lines().filter(|line| line.starts_with(sign)).count();
        let (added, removed) = (count('+'), count('-'));
        if matches!(self.cut, Some(Cut::Binary | Cut::TooLarge)) {
            return self.parts.is_empty();
        }
        added + removed + count(' ') == lines().count()
            && (Ok(added), Ok(removed)) == (self.added.try_into(), self.removed.try_into())
            && self
                .parts
                .iter()
                .all(|part| part.now.max(part.before) <= MAX_LINES)
    }

    /// What it takes of the limit.
    pub fn size(&self) -> usize {
        self.name_size() + self.lines_size()
    }

    fn name_size(&self) -> usize {
        self.path.len() + self.was.as_ref().map_or(0, String::len) + FILE_COSTS
    }

    fn lines_size(&self) -> usize {
        self.parts.iter().map(Part::size).sum()
    }

    fn without_lines(mut self, why: Cut) -> Self {
        self.cut = Some(why);
        self.parts.clear();
        self
    }
}

/// What changed in a part, with a few lines around it.
pub fn around(part: &Part) -> Vec<Part> {
    let changed: Vec<usize> = (0..part.lines.len())
        .filter(|at| !part.lines[*at].starts_with(' '))
        .collect();
    let mut found: Vec<(usize, usize)> = Vec::new();
    for at in changed {
        let (from, to) = (
            at.saturating_sub(AROUND),
            (at + AROUND + 1).min(part.lines.len()),
        );
        match found.last_mut() {
            Some(last) if from <= last.1 => last.1 = to,
            _ => found.push((from, to)),
        }
    }
    // How many lines there were until then, on each side.
    let until = |to: usize, other: char| {
        let lines = part.lines[..to].iter();
        u32::try_from(lines.filter(|line| !line.starts_with(other)).count()).unwrap_or(u32::MAX)
    };
    found
        .into_iter()
        .map(|(from, to)| Part {
            now: part.now.saturating_add(until(from, '-')),
            before: part.before.saturating_add(until(from, '+')),
            lines: part.lines[from..to].to_vec(),
        })
        .collect()
}

/// Cuts a diff to what a walkthrough may have. The files that a stop shows are served first, as `is_shown` says.
pub fn fit(mut files: Vec<FileChange>, is_shown: impl Fn(&str) -> bool) -> Vec<FileChange> {
    let names: usize = files.iter().map(FileChange::name_size).sum();
    let mut left = MAX_CHANGES.saturating_sub(names);
    let mut order: Vec<usize> = (0..files.len()).collect();
    order.sort_by_key(|at| !is_shown(&files[*at].path));
    for at in order {
        let most = left.min(MAX_WHOLE);
        let file = &mut files[at];
        if file.lines_size() > most && file.cut.is_none() {
            file.parts = file.parts.iter().flat_map(around).collect();
            file.cut = Some(Cut::Parts);
        }
        if file.lines_size() > most {
            *file = file.clone().without_lines(Cut::TooLarge);
        }
        left -= file.lines_size();
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(now: u32, before: u32, lines: &[&str]) -> Part {
        let lines = lines.iter().map(|line| (*line).to_owned()).collect();
        Part { now, before, lines }
    }

    fn file(path: &str, parts: Vec<Part>) -> FileChange {
        FileChange {
            path: path.into(),
            was: None,
            kind: ChangeKind::Changed,
            added: 1,
            removed: 1,
            cut: None,
            parts,
        }
    }

    #[test]
    fn each_line_has_the_number_of_its_side() {
        let lines = part(10, 9, &[" a", "-b", "-c", "+d", " e", ""]);
        let found: Vec<_> = lines.numbered().collect();
        use Side::{Before, Now};
        let wanted = [
            (Now, 10, "a"),
            (Before, 10, "b"),
            (Before, 11, "c"),
            (Now, 11, "d"),
            (Now, 12, "e"),
            (Now, 13, ""),
        ];
        assert_eq!(found, wanted);
    }

    #[test]
    fn what_is_around_a_change_keeps_its_numbers() {
        let mut lines: Vec<String> = (1..=30).map(|n| format!(" {n}")).collect();
        lines[9] = "-ten".into();
        lines.insert(10, "+10".into());
        lines[25] = "+new".into();
        let whole = Part {
            now: 1,
            before: 1,
            lines,
        };
        let parts = around(&whole);
        assert_eq!(parts.len(), 2);
        assert_eq!((parts[0].now, parts[0].before), (7, 7));
        assert_eq!(parts[0].lines.len(), 8);
        // Every line says the same as in the whole.
        let all: Vec<_> = whole.numbered().collect();
        for part in &parts {
            assert!(part.numbered().all(|line| all.contains(&line)), "{part:?}");
        }
    }

    #[test]
    fn what_does_not_fit_is_cut_and_what_a_stop_shows_comes_first() {
        let long = |n: usize| -> Vec<Part> {
            let mut lines = vec![format!(" {}", "x".repeat(1000)); n];
            lines[n / 2] = "+changed".into();
            vec![Part {
                now: 1,
                before: 1,
                lines,
            }]
        };
        let all_new = vec![Part {
            now: 1,
            before: 1,
            lines: vec![format!("+{}", "x".repeat(1000)); 600],
        }];
        let mut files = vec![file("large", long(600)), file("generated", all_new)];
        files.extend((0..10).map(|n| file(&format!("f{n}"), long(500))));
        let fitted = fit(files, |path| path == "f9");
        let cut_of = |path: &str| {
            let file = fitted.iter().find(|file| file.path == path).expect("there");
            (file.cut, file.parts.is_empty())
        };
        assert_eq!(cut_of("large"), (Some(Cut::Parts), false));
        assert_eq!(cut_of("generated"), (Some(Cut::TooLarge), true));
        assert_eq!(cut_of("f9"), (None, false));
        assert_eq!(cut_of("f8"), (Some(Cut::Parts), false));
        let all: usize = fitted.iter().map(FileChange::size).sum();
        assert!(all <= MAX_CHANGES, "{all}");
        let paths: Vec<_> = fitted.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths[..3], ["large", "generated", "f0"]);
    }
}
