//! A repository that the person moved or renamed: is it the same one, and are its working copies connected to it again.
//! Decision 132 has the reasons.

use super::branches::ask;
use super::find::is_in_repository;
use super::leftovers::present;
use super::locks::with_worktree_lock;
use super::{Context, Git, GitError, Repository, find_repository, real};
use hopper_domain::worksite::Kin;
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The working copies by which a repository is known again.
#[derive(Debug, Clone, Copy)]
pub struct Ours<'a> {
    /// Those of open jobs. Each of them has to be there.
    pub open: &'a [PathBuf],
    /// Every other one that Hopper knows of, such as the foreman's. One of them is enough.
    pub known: &'a [PathBuf],
}

/// What a new folder is to a worksite, and where the repository of its working copies was until now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub kin: Kin,
    /// The main checkouts that the working copies still name, and that are not there any more.
    pub were: Vec<PathBuf>,
}

/// Whether `new` is the repository that the worksite at `old` is in. Changes nothing.
pub fn recognise(
    ctx: &Context<'_>,
    old: &Path,
    new: &Path,
    ours: Ours<'_>,
) -> Result<Found, GitError> {
    let found = |kin| {
        Ok(Found {
            kin,
            were: Vec::new(),
        })
    };
    // Nothing at the old place says nothing about it: it was moved, or its disk is not there.
    let before = (old.is_dir() && is_in_repository(ctx, old)?)
        .then(|| find_repository(ctx, old))
        .transpose()?;
    if new.is_dir() && !is_in_repository(ctx, new)? {
        return found(if before.is_some() {
            Kin::Stranger
        } else {
            Kin::Unknown
        });
    }
    let now = find_repository(ctx, new)?;
    if before.as_ref().is_some_and(|it| it.main == now.main) {
        return found(Kin::Same);
    }
    let listed = present(ctx, &now)?;
    let has = |path: &&PathBuf| listed.has_path(&real(path));
    let all_open = ours.open.iter().all(|path| has(&path));
    let some = ours.open.iter().chain(ours.known).filter(has);
    let some: Vec<&PathBuf> = some.collect();
    if all_open && !some.is_empty() {
        let own = common_dir(ctx, &now)?;
        let homes: Vec<PathBuf> = some.iter().filter_map(|path| home_of(path)).collect();
        // A copy of a folder has the same list, but the working copies belong to the first one for as long as it is
        // there.
        if homes.iter().all(|home| *home == own || !home.exists()) {
            let gone = homes.iter().filter(|home| **home != own);
            let were: BTreeSet<PathBuf> = gone.filter_map(|home| main_of(home)).collect();
            return Ok(Found {
                kin: Kin::Same,
                were: were.into_iter().collect(),
            });
        }
    }
    let Some(before) = before else {
        return found(Kin::Unknown);
    };
    found(match share_history(ctx, &before, &now)? {
        Some(true) => Kin::Clone,
        Some(false) => Kin::Stranger,
        None => Kin::Unknown,
    })
}

/// Connects the working copies of the repository that `folder` is in to where it is now, and makes sure that git works
/// in each of `open`. Doing it again changes nothing.
///
/// `git worktree repair` would do it for all that the repository lists. In a copied folder that takes the working
/// copies of the first repository away from it, so here only those follow whose repository is not where they say.
pub fn reconnect(ctx: &Context<'_>, folder: &Path, open: &[PathBuf]) -> Result<(), GitError> {
    if !is_in_repository(ctx, folder)? {
        return Ok(());
    }
    let repository = find_repository(ctx, folder)?;
    let own = common_dir(ctx, &repository)?;
    if let Some(gone) = open.iter().find(|path| !path.is_dir()) {
        return Err(GitError::new(format!(
            "the working copy {} is not there. Put it back, or close its Job",
            gone.display()
        )));
    }
    // One that cannot be written to keeps no other from its repository. Of the open ones it is told below.
    let mut trouble = None;
    with_worktree_lock(&repository.main, || {
        for entry in entries_of(&own)? {
            if let Err(e) = connect(&entry, &own) {
                trouble = Some(e);
            }
        }
        Ok(())
    })
    .map_err(|e: io::Error| {
        GitError::new(format!(
            "the working copies of {} could not be listed: {e}",
            repository.main.display()
        ))
    })?;
    for path in open {
        if !belongs_to(path, &own) {
            let why = match &trouble {
                Some(e) => format!("it could not be written to: {e}"),
                None => "it belongs to another repository".to_owned(),
            };
            return Err(GitError::new(format!(
                "the working copy {} could not be connected to {}: {why}",
                path.display(),
                repository.main.display()
            )));
        }
        ask(&Git { ctx, dir: path }, &["rev-parse", "--verify", "HEAD"])?;
    }
    Ok(())
}

/// What a repository keeps of each of its working copies. It has no folder for that before the first one.
fn entries_of(own: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read_dir(own.join("worktrees")) {
        Ok(entries) => entries.map(|entry| Ok(entry?.path())).collect(),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Has the working copy that a repository lists under `entry` name that place, unless it names a repository that is
/// there.
fn connect(entry: &Path, own: &Path) -> io::Result<()> {
    let Ok(listed) = fs::read_to_string(entry.join("gitdir")) else {
        return Ok(());
    };
    // The `.git` file of the working copy.
    let file = entry.join(listed.trim_end_matches('\n'));
    let Some(copy) = file.parent() else {
        return Ok(());
    };
    let Some(named) = named_by(copy) else {
        return Ok(());
    };
    let is_lost = home_of(copy).is_some_and(|home| home != own && !home.exists());
    if !is_lost || named.file_name() != entry.file_name() {
        return Ok(());
    }
    // In one move, since a working copy whose file is cut off belongs to nobody.
    let new = copy.join(".git.hopper-new");
    let line = format!("gitdir: {}\n", entry.display());
    match fs::write(&new, &line).and_then(|()| fs::rename(&new, &file)) {
        // Nothing new can be made in that folder. The file itself may still be written to.
        Err(e) if e.kind() == ErrorKind::PermissionDenied => fs::write(&file, &line),
        done => done,
    }
}

/// Whether a working copy says that it is of the repository with its files there. Being listed by it is not enough, as
/// a copied folder lists those of the first one too.
pub(super) fn belongs_to(copy: &Path, home: &Path) -> bool {
    home_of(copy).as_deref() == Some(home)
}

/// Where a repository keeps its files.
pub(super) fn common_dir(ctx: &Context<'_>, repository: &Repository) -> Result<PathBuf, GitError> {
    let git = Git {
        ctx,
        dir: &repository.main,
    };
    let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    Ok(real(Path::new(&ask(&git, &args)?)))
}

/// The place in its repository that a working copy names.
fn named_by(copy: &Path) -> Option<PathBuf> {
    let said = fs::read_to_string(copy.join(".git")).ok()?;
    Some(copy.join(said.strip_prefix("gitdir: ")?.trim_end_matches('\n')))
}

/// Where the repository of a working copy keeps its files, as the working copy itself says. It may not be there any
/// more.
pub(super) fn home_of(copy: &Path) -> Option<PathBuf> {
    // `HOME/worktrees/NAME`
    let named = named_by(copy)?;
    let worktrees = named.parent()?;
    let is_linked = worktrees.file_name()? == "worktrees";
    is_linked.then(|| real(worktrees.parent().unwrap_or(worktrees)))
}

/// The main checkout by the place of its files, where that is the usual one.
fn main_of(home: &Path) -> Option<PathBuf> {
    (home.file_name()? == ".git").then(|| home.parent().map(Path::to_owned))?
}

/// Whether two repositories have a commit in common. `None` while one of them has no commit.
fn share_history(
    ctx: &Context<'_>,
    one: &Repository,
    other: &Repository,
) -> Result<Option<bool>, GitError> {
    // The first commits, and the newest one for a clone that was cut short and has other first ones.
    let marks = |repository: &Repository| -> Result<Vec<String>, GitError> {
        let git = Git {
            ctx,
            dir: &repository.main,
        };
        if git.run(&["rev-parse", "--verify", "--quiet", "HEAD"]).code != 0 {
            return Ok(Vec::new());
        }
        let first = ask(&git, &["rev-list", "--max-parents=0", "HEAD"])?;
        let newest = ask(&git, &["rev-parse", "HEAD"])?;
        Ok(first.lines().map(str::to_owned).chain([newest]).collect())
    };
    let (of_one, of_other) = (marks(one)?, marks(other)?);
    if of_one.is_empty() || of_other.is_empty() {
        return Ok(None);
    }
    let knows = |repository: &Repository, marks: &[String]| {
        let git = Git {
            ctx,
            dir: &repository.main,
        };
        let has = |mark: &String| {
            let commit = format!("{mark}^{{commit}}");
            git.run(&["cat-file", "-e", &commit]).code == 0
        };
        marks.iter().any(has)
    };
    Ok(Some(knows(one, &of_other) || knows(other, &of_one)))
}

#[cfg(test)]
#[path = "moved_tests.rs"]
mod tests;
