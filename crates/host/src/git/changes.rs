//! What changed between two trees, line by line.

use super::trees::{PLAIN, TempDir, git_ok};
use super::{GitError, TREE_TIMEOUT, io_error_code};
use crate::run::{CommandRunner, RunOptions};
use hopper_domain::walkthroughs::{ChangeKind, Cut, FileChange, MAX_CHANGES, MAX_WHOLE, Part};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::Path;

/// The largest file, in bytes, that is looked into for what changed.
const MAX_FILE: u64 = 8 * 1024 * 1024;
/// The most, in bytes, that all files together have which are looked into without being read whole.
const MAX_LOOKED_AT: u64 = 64 * 1024 * 1024;
/// More lines than a file has that is read whole.
const ALL_LINES: usize = 1_000_000;
/// The mode of a repository inside the repository.
const INSIDE: &str = "160000";
/// How many paths one command is given.
const PATHS: usize = 500;

/// Whatever the person's settings are, git compares in the same way.
const COMPARE: &[&str] = &[
    "-c",
    "diff.suppressBlankEmpty=false",
    "diff",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-relative",
    "--ignore-submodules=none",
];

/// What a path was or is: its mode and the id of its content.
#[derive(Clone, PartialEq, Eq)]
struct Side {
    mode: String,
    id: String,
}

struct Entry {
    path: String,
    was: Option<String>,
    kind: ChangeKind,
    before: Option<Side>,
    now: Option<Side>,
}

impl Entry {
    fn sides(&self) -> impl Iterator<Item = &Side> {
        self.before.iter().chain(&self.now)
    }

    /// Whether its content is what it was. Then it moved, or only its mode is another, or a stop shows it.
    fn is_same(&self) -> bool {
        let id = |side: &Option<Side>| side.as_ref().map(|side| side.id.clone());
        self.kind == ChangeKind::Unchanged || id(&self.before) == id(&self.now)
    }
}

/// What git says of a file's lines.
enum Lines {
    Binary,
    Parts(Vec<Part>),
}

struct Repo<'a> {
    dir: &'a Path,
    runner: &'a dyn CommandRunner,
    tmp: TempDir,
}

/// The files that differ between two trees, with their lines, and those of `shown` that do not differ. What is too large
/// to be kept is not read: such a file has only what is around its changes, or no lines. It says so.
pub fn changes(
    worktree: &Path,
    (from, to): (&str, &str),
    shown: &BTreeSet<String>,
    runner: &dyn CommandRunner,
) -> Result<Vec<FileChange>, GitError> {
    let repo = Repo {
        dir: worktree,
        runner,
        tmp: TempDir::new()?,
    };
    let mut entries = repo.changed(from, to)?;
    let known: HashSet<&str> = entries.iter().map(|entry| entry.path.as_str()).collect();
    let others: Vec<&str> = shown
        .iter()
        .map(String::as_str)
        .filter(|path| !known.contains(path))
        .collect();
    let others = repo.unchanged(to, &others)?;
    entries.extend(others);

    let counts = repo.counts(from, to)?;
    let sizes = repo.sizes(&entries)?;
    let mut files: Vec<FileChange> = entries
        .iter()
        .map(|entry| {
            let count = counts.get(&entry.path).copied().unwrap_or(Some((0, 0)));
            let (added, removed) = count.unwrap_or_default();
            FileChange {
                path: entry.path.clone(),
                was: entry.was.clone(),
                kind: entry.kind,
                added,
                removed,
                cut: count.is_none().then_some(Cut::Binary),
                parts: Vec::new(),
            }
        })
        .collect();

    // The files that a stop shows come first, as they do when the diff is cut to what a walkthrough may have.
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|at| !shown.contains(&entries[*at].path));
    let (mut whole, mut around) = (Vec::new(), Vec::new());
    let (mut whole_left, mut around_left) = (MAX_CHANGES as u64, MAX_LOOKED_AT);
    for at in order {
        let (entry, file) = (&entries[at], &mut files[at]);
        if file.cut.is_some() {
            continue;
        }
        if entry.sides().any(|side| side.mode == INSIDE) {
            set_lines(file, entry, Lines::Parts(vec![inside(entry)]));
            continue;
        }
        let size = |side: &Side| sizes.get(&side.id).copied().unwrap_or(u64::MAX);
        let largest = entry.sides().map(size).max().unwrap_or(0);
        let both = entry.sides().map(size).fold(0, u64::saturating_add);
        if largest <= MAX_WHOLE as u64 && both <= whole_left {
            whole_left -= both;
            whole.push(at);
        } else if entry.is_same() {
            file.cut = Some(Cut::Parts);
        } else if largest <= MAX_FILE && both <= around_left {
            around_left -= both;
            around.push(at);
        } else {
            file.cut = Some(Cut::TooLarge);
        }
    }
    for (picked, context) in [
        (whole, ALL_LINES),
        (around, hopper_domain::walkthroughs::AROUND),
    ] {
        for (at, lines) in repo.lines(&entries, &picked, context)? {
            set_lines(&mut files[at], &entries[at], lines);
            let is_whole = context == ALL_LINES || entries[at].kind != ChangeKind::Changed;
            if !is_whole && files[at].cut.is_none() {
                files[at].cut = Some(Cut::Parts);
            }
        }
    }
    Ok(files)
}

fn set_lines(file: &mut FileChange, entry: &Entry, lines: Lines) {
    let mut parts = match lines {
        Lines::Binary => {
            file.cut = Some(Cut::Binary);
            return;
        }
        Lines::Parts(parts) => parts,
    };
    if entry.is_same() {
        // It was read as if it were new.
        for part in &mut parts {
            part.before = part.now;
            for line in &mut part.lines {
                line.replace_range(..1, " ");
            }
        }
    }
    let count = |sign| {
        let lines = parts.iter().flat_map(|part| &part.lines);
        let count = lines.filter(|line| line.starts_with(sign)).count();
        u32::try_from(count).unwrap_or(u32::MAX)
    };
    (file.added, file.removed) = (count('+'), count('-'));
    file.parts = parts;
}

/// The commits that a repository inside this one was and is at, as git shows them.
fn inside(entry: &Entry) -> Part {
    let line = |sign: char, side: &Option<Side>| {
        let side = side.as_ref().filter(|side| side.mode == INSIDE)?;
        Some(format!("{sign}Subproject commit {}", side.id))
    };
    let lines = if entry.is_same() {
        vec![line('+', &entry.now)]
    } else {
        vec![line('-', &entry.before), line('+', &entry.now)]
    };
    Part {
        now: 1,
        before: 1,
        lines: lines.into_iter().flatten().collect(),
    }
}

impl Repo<'_> {
    fn git(&self, args: &[&str]) -> Result<String, GitError> {
        // It would change how many lines are around a change.
        let env = [("GIT_DIFF_OPTS", String::new())];
        let args = [PLAIN, args].concat();
        git_ok(self.runner, self.dir, &args, Some(TREE_TIMEOUT), &env)
    }

    /// Runs git with something to read.
    fn git_reading(&self, args: &[&str], input: &str) -> Result<String, GitError> {
        let file = self.tmp.0.join("input");
        fs::write(&file, input)
            .map_err(|e| GitError::new(format!("write for git: {}", io_error_code(&e))))?;
        let dir = self.dir.to_string_lossy();
        let args = [&["-C", dir.as_ref()], args].concat();
        let options = RunOptions {
            env: &[("LC_ALL", "C".to_owned())],
            timeout: Some(TREE_TIMEOUT),
            stdin_file: Some(&file),
            ..Default::default()
        };
        let out = self.runner.run("git", &args, options);
        if out.code != 0 {
            let why = super::first_line(&out.stderr);
            return Err(GitError::new(format!("git {} failed: {why}", args[2])));
        }
        Ok(out.stdout)
    }

    fn compare(&self, args: &[&str]) -> Result<String, GitError> {
        self.git(&[COMPARE, args].concat())
    }

    fn changed(&self, from: &str, to: &str) -> Result<Vec<Entry>, GitError> {
        let out = self.compare(&["--raw", "--no-abbrev", "-M", "-z", from, to, "--"])?;
        let mut words = out.split('\0');
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        // `:<mode before> <mode now> <id before> <id now> <what>`, then the path, or both when it moved.
        while let Some(head) = words.next().and_then(|word| word.strip_prefix(':')) {
            let odd =
                || GitError::new("git names the changed files in a way that Hopper does not know");
            let [mode_before, mode, id_before, id, what] = head.split(' ').collect::<Vec<_>>()[..]
            else {
                return Err(odd());
            };
            let side = |mode: &str, id: &str| Side {
                mode: mode.to_owned(),
                id: id.to_owned(),
            };
            let first = words.next().ok_or_else(odd)?.to_owned();
            let (was, mut path) = if what.starts_with('R') {
                (Some(first), words.next().ok_or_else(odd)?.to_owned())
            } else {
                (None, first)
            };
            // Two names that are no text can look the same here.
            while !seen.insert(path.clone()) {
                path.push(char::REPLACEMENT_CHARACTER);
            }
            let (before, now) = (side(mode_before, id_before), side(mode, id));
            let (kind, before, now) = match what {
                "A" => (ChangeKind::New, None, Some(now)),
                "D" => (ChangeKind::Removed, Some(before), None),
                _ => (ChangeKind::Changed, Some(before), Some(now)),
            };
            entries.push(Entry {
                path,
                was,
                kind,
                before,
                now,
            });
        }
        Ok(entries)
    }

    /// Those of `paths` that are files in a tree.
    fn unchanged(&self, tree: &str, paths: &[&str]) -> Result<Vec<Entry>, GitError> {
        let mut entries = Vec::new();
        for paths in paths.chunks(PATHS) {
            let args = [&["ls-tree", "--full-tree", "-z", tree, "--"], paths].concat();
            // `<mode> <type> <id>\t<path>`
            for line in self.git(&args)?.split('\0') {
                let Some((head, path)) = line.split_once('\t') else {
                    continue;
                };
                if let [mode, "blob" | "commit", id] = head.split(' ').collect::<Vec<_>>()[..] {
                    entries.push(Entry {
                        path: path.to_owned(),
                        was: None,
                        kind: ChangeKind::Unchanged,
                        before: None,
                        now: Some(Side {
                            mode: mode.to_owned(),
                            id: id.to_owned(),
                        }),
                    });
                }
            }
        }
        Ok(entries)
    }

    /// How many lines of each file are new and how many are gone, or nothing for one that is no text.
    fn counts(
        &self,
        from: &str,
        to: &str,
    ) -> Result<HashMap<String, Option<(u32, u32)>>, GitError> {
        let out = self.compare(&["--numstat", "-M", "-z", from, to, "--"])?;
        let mut words = out.split('\0');
        let mut counts = HashMap::new();
        // `<new>\t<gone>\t<path>`, or without the path when it moved, and then both paths.
        while let Some(head) = words.next() {
            let [added, removed, path] = head.splitn(3, '\t').collect::<Vec<_>>()[..] else {
                break;
            };
            let path = if path.is_empty() {
                words.nth(1).unwrap_or_default()
            } else {
                path
            };
            let count = added.parse().ok().zip(removed.parse().ok());
            counts.insert(path.to_owned(), count);
        }
        Ok(counts)
    }

    /// How large each content is.
    fn sizes(&self, entries: &[Entry]) -> Result<HashMap<String, u64>, GitError> {
        let files = entries.iter().flat_map(Entry::sides);
        let ids: BTreeSet<&str> = files
            .filter(|side| side.mode != INSIDE)
            .map(|side| side.id.as_str())
            .collect();
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let input: String = ids.iter().map(|id| format!("{id}\n")).collect();
        let args = ["cat-file", "--batch-check=%(objectname) %(objectsize)"];
        let out = self.git_reading(&args, &input)?;
        let sizes = out.lines().filter_map(|line| {
            let (id, size) = line.split_once(' ')?;
            Some((id.to_owned(), size.parse().ok()?))
        });
        Ok(sizes.collect())
    }

    /// The lines of some of the files, with so many around each change.
    ///
    /// Git compares two trees made for this, in which each file is named by its place in the list. So no path has to be
    /// read out of a patch, and git cannot pair files in another way than it did before.
    fn lines(
        &self,
        entries: &[Entry],
        picked: &[usize],
        context: usize,
    ) -> Result<BTreeMap<usize, Lines>, GitError> {
        if picked.is_empty() {
            return Ok(BTreeMap::new());
        }
        let tree = |side: fn(&Entry) -> Option<&Side>| {
            let files = picked.iter().filter_map(|at| {
                let side = side(&entries[*at])?;
                Some(format!("100644 blob {}\t{at:08}\0", side.id))
            });
            let made = self.git_reading(&["mktree", "-z"], &files.collect::<String>())?;
            Ok::<_, GitError>(made.trim().to_owned())
        };
        let before = tree(|entry| entry.before.as_ref().filter(|_| !entry.is_same()))?;
        let now = tree(|entry| entry.now.as_ref())?;
        let around = format!("--unified={context}");
        let out = self.compare(&[
            "--patch",
            &around,
            "--inter-hunk-context=0",
            "--no-renames",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            &before,
            &now,
            "--",
        ])?;
        let found = read_patch(&out);
        match picked.iter().find(|at| !found.contains_key(at)) {
            Some(_) => Err(GitError::new("git did not give the lines of every file")),
            None => Ok(found),
        }
    }
}

/// Reads a patch in which each file is called by a number.
fn read_patch(patch: &str) -> BTreeMap<usize, Lines> {
    let mut found = BTreeMap::new();
    let mut at = None;
    let mut lines = patch.split('\n');
    while let Some(line) = lines.next() {
        if let Some(names) = line.strip_prefix("diff --git ") {
            at = names.rsplit('/').next().and_then(|name| name.parse().ok());
            if let Some(at) = at {
                found.insert(at, Lines::Parts(Vec::new()));
            }
        } else if let Some(at) = at {
            if line.starts_with("Binary files ") {
                found.insert(at, Lines::Binary);
            } else if let Some((mut part, mut before, mut now)) = part_of(line)
                && let Some(Lines::Parts(parts)) = found.get_mut(&at)
            {
                // By their count, since a line of a file can look like anything.
                while before + now > 0 {
                    let Some(line) = lines.next() else { break };
                    match line.as_bytes().first() {
                        Some(b'-') => before = before.saturating_sub(1),
                        Some(b'+') => now = now.saturating_sub(1),
                        Some(b' ') => {
                            before = before.saturating_sub(1);
                            now = now.saturating_sub(1);
                        }
                        // `\ No newline at end of file`
                        _ => continue,
                    }
                    part.lines.push(line.to_owned());
                }
                parts.push(part);
            }
        }
    }
    found
}

/// Reads `@@ -<first>,<count> +<first>,<count> @@`, where a count of 1 is left out.
fn part_of(head: &str) -> Option<(Part, u32, u32)> {
    let side = |word: &str| -> Option<(u32, u32)> {
        let (first, count) = word.split_once(',').unwrap_or((word, "1"));
        let (first, count): (u32, u32) = (first.parse().ok()?, count.parse().ok()?);
        // Without a line, git names the one before.
        Some((first + u32::from(count == 0), count))
    };
    let (before, rest) = head.strip_prefix("@@ -")?.split_once(" +")?;
    let (now, _) = rest.split_once(" @@")?;
    let ((before, lines_before), (now, lines_now)) = (side(before)?, side(now)?);
    let part = Part {
        now,
        before,
        lines: Vec::new(),
    };
    Some((part, lines_before, lines_now))
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;
