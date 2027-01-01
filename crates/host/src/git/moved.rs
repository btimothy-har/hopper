//! Another folder for a worksite: which working copies belong to the repository there, and have they to be connected to
//! it again, since the person moved or renamed it. Decision 132 has the reasons.

use super::branches::ask;
use super::find::is_in_repository;
use super::leftovers::present;
use super::locks::with_worktree_lock;
use super::{Context, Git, GitError, Repository, find_repository, real};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// What the repository in a new folder has of a worksite's working copies.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// Those of the asked ones that are its own.
    pub own: Vec<PathBuf>,
    /// The main checkouts that those still name, and that are not there any more.
    pub were: Vec<PathBuf>,
}

/// Which of `copies` belong to the repository that `new` is in. Changes nothing.
pub fn recognise(ctx: &Context<'_>, new: &Path, copies: &[PathBuf]) -> Result<Found, GitError> {
    if new.is_dir() && !is_in_repository(ctx, new)? {
        return Ok(Found::default());
    }
    let repository = find_repository(ctx, new)?;
    let home = common_dir(ctx, &repository)?;
    let listed = present(ctx, &repository)?;
    let (mut own, mut were) = (Vec::new(), BTreeSet::new());
    for path in copies {
        let Some(named) = home_of(path) else { continue };
        if named == home {
            own.push(path.clone());
        } else if !named.exists() && listed.has_path(&real(path)) {
            // A copy of a folder has the same list, but the working copies belong to the first one for as long as it
            // is there.
            own.push(path.clone());
            were.extend(main_of(&named));
        }
    }
    let were = were.into_iter().collect();
    Ok(Found { own, were })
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

#[cfg(test)]
#[path = "moved_tests.rs"]
mod tests;
