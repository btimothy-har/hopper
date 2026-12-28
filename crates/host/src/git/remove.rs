use super::branches::{Standing, delete_branch, standing};
use super::leftovers::worktree_inside;
use super::locks::with_worktree_lock;
use super::subagents::{PutAway, Subagents, put_away, said, why_it_stays};
use super::{
    Context, Git, Repository, TREE_TIMEOUT, WorkingCopy, first_line, io_error_code, private_dir,
    real,
};
use hopper_domain::attachments::size_words;
use hopper_domain::printable_line;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const PATCH_DAYS: u64 = 30;
const PATCH_EXPIRY: Duration = Duration::from_secs(PATCH_DAYS * 86_400);

/// Makes a patch that applies anywhere, whatever the person's own git settings say.
pub(super) const PATCH_FLAGS: &[&str] = &[
    "--binary",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--src-prefix=a/",
    "--dst-prefix=b/",
    "--no-relative",
];

/// What became of a working copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    pub path: PathBuf,
    /// One sentence for the person or the foreman.
    pub line: String,
    /// Whether the copy is still there.
    pub kept: bool,
    pub patch_path: Option<PathBuf>,
    /// The branch the copy was on, which stays in the repository.
    pub branch: Option<String>,
    /// The branch that was made for commits which no other had.
    pub new_branch: Option<String>,
    /// The branches that hold what subagents had not finished.
    pub subagents: Vec<String>,
    /// How many files and folders that git ignores went with it.
    pub ignored: usize,
}

fn unix_ms(now: SystemTime) -> u128 {
    now.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

/// Whether `copy_path` is one of this repository's linked worktrees. The main checkout, another repository's worktree, a
/// plain folder and a symlink are not, and nothing here may stage or remove files in them.
pub(super) fn is_linked_worktree(
    ctx: &Context<'_>,
    repository: &Repository,
    copy_path: &Path,
) -> Result<bool, String> {
    match fs::symlink_metadata(copy_path) {
        Ok(meta) if meta.file_type().is_dir() => {}
        Ok(_) => return Ok(false),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => {
            return Err(format!(
                "cannot inspect {}: {}",
                copy_path.display(),
                io_error_code(&e)
            ));
        }
    }
    let dot_git = copy_path.join(".git");
    match fs::symlink_metadata(&dot_git) {
        Ok(meta) if meta.file_type().is_file() => {}
        Ok(_) => return Ok(false),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => {
            return Err(format!(
                "cannot inspect {}: {}",
                dot_git.display(),
                io_error_code(&e)
            ));
        }
    }
    let listed = Git {
        ctx,
        dir: &repository.main,
    }
    .timed(&["worktree", "list", "--porcelain"], TREE_TIMEOUT);
    if listed.code != 0 {
        return Err(format!(
            "git worktree list failed: {}",
            first_line(&listed.stderr)
        ));
    }
    let target = real(copy_path);
    if target == real(&repository.main) {
        return Ok(false);
    }
    Ok(listed
        .stdout
        .lines()
        .filter_map(|l| l.strip_prefix("worktree "))
        .skip(1)
        .any(|wt| real(Path::new(wt)) == target))
}

/// Why a repository inside the copy, such as a submodule, holds work that would be lost with it. A patch has only the
/// commit that such a repository is at, and removing the copy removes its commits too. The copy's files are staged.
fn work_inside(ctx: &Context<'_>, copy_path: &Path) -> Result<(), String> {
    let ask = |dir: &Path, args: &[&str]| {
        let out = Git { ctx, dir }.timed(args, TREE_TIMEOUT);
        if out.code == 0 {
            Ok(out.stdout)
        } else {
            Err(format!(
                "git {} failed: {}",
                args[0],
                first_line(&out.stderr)
            ))
        }
    };
    let staged = ask(copy_path, &["ls-files", "--stage", "-z"])?;
    let inner = staged
        .split('\0')
        .filter(|entry| entry.starts_with("160000 "))
        .filter_map(|entry| Some(entry.split_once('\t')?.1));
    for name in inner {
        let dir = copy_path.join(name);
        // A submodule that was never fetched is an empty folder, where git would answer for the copy.
        if fs::symlink_metadata(dir.join(".git")).is_err() {
            continue;
        }
        let edits = [
            "status",
            "--porcelain",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ];
        // `--all` has its stash too.
        let commits = ["rev-list", "-n1", "HEAD", "--all", "--not", "--remotes"];
        let why = if !ask(&dir, &edits)?.is_empty() {
            "files that are not committed"
        } else if !ask(&dir, &commits)?.is_empty() {
            "commits that are not pushed"
        } else {
            continue;
        };
        return Err(format!(
            "the repository in {} inside it has {why}, and nothing else holds them",
            printable_line(name)
        ));
    }
    Ok(())
}

/// Removes a working copy, after saving what was not committed as a patch beside it. It keeps the copy, and says why,
/// whenever a step fails. It leaves the branch, and it gives commits that no branch holds a branch of their own.
///
/// Patches older than [`PATCH_DAYS`] days are deleted along the way.
pub fn remove_copy(ctx: &Context<'_>, repository: &Repository, copy: &WorkingCopy) -> Removed {
    remove_with_subagents(ctx, repository, copy, &|_| None)
}

/// The same for a copy that an agent worked in, whose subagents may have left copies inside it.
pub(super) fn remove_with_subagents(
    ctx: &Context<'_>,
    repository: &Repository,
    copy: &WorkingCopy,
    subagents: Subagents<'_>,
) -> Removed {
    let patch_dir = ctx.folder_for(repository);
    let (mut done, inside) = save_and_remove(ctx, repository, copy, subagents, &patch_dir);
    if let Some(branch) = &done.branch {
        let stays = format!("; its branch {branch} stays in the repository");
        done.line.push_str(&stays);
    }
    done.line.push_str(&said(&inside.unfinished));
    expire(ctx, &patch_dir, done)
}

/// Removes the copy of a job that closes, as [`remove_copy`] does. Its branch goes too when all of its work is on the
/// default branch. `is_ours` says whether Hopper or an agent made a branch, since the copy may be on another.
///
/// Answers with the refs that keep the last commit of each deleted branch, by the branch.
pub fn close_copy(
    ctx: &Context<'_>,
    repository: &Repository,
    copy: &WorkingCopy,
    is_ours: &dyn Fn(&str) -> bool,
    subagents: Subagents<'_>,
) -> (Removed, Vec<(String, String)>) {
    let patch_dir = ctx.folder_for(repository);
    let (mut done, inside) = save_and_remove(ctx, repository, copy, subagents, &patch_dir);
    let mut deleted = Vec::new();
    if !done.kept {
        let on = done.branch.iter().filter(|on| **on != copy.branch);
        let on = on.filter(|on| is_ours(on)).cloned();
        let own = std::iter::once(copy.branch.clone());
        for branch in own.chain(on).chain(inside.made) {
            // Without an answer from the remote it stays, until its days are over.
            if let Ok(Standing::Landed { tip }) = standing(ctx, repository, &branch)
                && let Ok(kept) = delete_branch(ctx, repository, &branch, &tip)
            {
                deleted.push((branch, kept));
            }
        }
        let gone = |name: &String| deleted.iter().any(|(branch, _)| branch == name);
        let stays = done.branch.iter().filter(|name| !gone(name));
        let is_its = |name: &&String| **name == copy.branch || done.branch.as_ref() == Some(name);
        let went = deleted.iter().map(|(name, _)| name).filter(is_its);
        let names: Vec<&String> = went.chain(stays).collect();
        let mut text = String::new();
        for name in names {
            text.push_str(&if gone(name) {
                format!("; its branch {name} was deleted, since its work has landed")
            } else {
                format!("; its branch {name} stays in the repository")
            });
        }
        done.line.push_str(&text);
        // What the job's own history does not have can have landed all the same.
        done.subagents.retain(|name| !gone(name));
    }
    let unfinished = said(&done.subagents);
    done.line.push_str(&unfinished);
    (expire(ctx, &patch_dir, done), deleted)
}

fn expire(ctx: &Context<'_>, patch_dir: &Path, mut done: Removed) -> Removed {
    let expired = expire_patches(ctx, patch_dir);
    if expired > 0 {
        done.line.push_str(&format!(
            "; {expired} patch file(s) older than {PATCH_DAYS} days were deleted"
        ));
    }
    done
}

/// Why a copy is still there, and where the patch is when one was saved before that.
pub(super) struct Kept {
    pub why: String,
    patch_path: Option<PathBuf>,
}

/// Puts the copies of its subagents away first. While one of them has to stay, so does this.
fn save_and_remove(
    ctx: &Context<'_>,
    repository: &Repository,
    copy: &WorkingCopy,
    subagents: Subagents<'_>,
    patch_dir: &Path,
) -> (Removed, PutAway) {
    // Nothing is touched in a folder that is not ours to remove, such as the person's own.
    let is_ours = is_linked_worktree(ctx, repository, &copy.path) == Ok(true);
    let inside = if is_ours {
        put_away(ctx, repository, &copy.path, subagents, patch_dir)
    } else {
        PutAway::default()
    };
    let removed = match &inside.stays {
        Some((path, why)) => Err(Kept {
            why: why_it_stays(path, why),
            patch_path: None,
        }),
        None => try_remove(ctx, repository, copy, patch_dir),
    };
    let removed = removed.unwrap_or_else(|kept| Removed {
        path: copy.path.clone(),
        line: format!(
            "Its working copy stays at {}: {}",
            copy.path.display(),
            kept.why
        ),
        kept: true,
        patch_path: kept.patch_path,
        branch: None,
        new_branch: None,
        subagents: Vec::new(),
        ignored: 0,
    });
    let removed = Removed {
        line: format!("{}{}", removed.line, inside.ignored_words()),
        subagents: inside.unfinished.clone(),
        ..removed
    };
    (removed, inside)
}

pub(super) fn try_remove(
    ctx: &Context<'_>,
    repository: &Repository,
    copy: &WorkingCopy,
    patch_dir: &Path,
) -> Result<Removed, Kept> {
    if !copy.path.exists() {
        return Ok(Removed {
            path: copy.path.clone(),
            line: format!("Its working copy {} was gone already", copy.path.display()),
            kept: false,
            patch_path: None,
            branch: None,
            new_branch: None,
            subagents: Vec::new(),
            ignored: 0,
        });
    }
    let stays = |why: String| {
        Err(Kept {
            why,
            patch_path: None,
        })
    };
    match is_linked_worktree(ctx, repository, &copy.path) {
        Ok(true) => {}
        Ok(false) => return stays("it is not a linked working copy of this repository".into()),
        Err(why) => return stays(why),
    }
    match worktree_inside(ctx, repository, &copy.path) {
        Ok(None) => {}
        Ok(Some(other)) => {
            let other = printable_line(&other.to_string_lossy());
            return stays(format!("the worktree {other} is inside it"));
        }
        Err(why) => return stays(why.message),
    }
    if hides_work(&copy.path, false) {
        return stays(
            "a folder in it cannot be read, so no patch can save what is in it: make it readable (`chmod -R u+rwX`, or \
             undo what else closes it, such as an access list), save what you want to keep, and remove it by hand"
                .into(),
        );
    }
    let inside = Git {
        ctx,
        dir: &copy.path,
    };
    let step = |args: &[&str]| {
        let out = inside.timed(args, TREE_TIMEOUT);
        if out.code == 0 {
            Ok(())
        } else {
            Err(format!(
                "git {} failed: {}",
                args[0],
                first_line(&out.stderr)
            ))
        }
    };
    let mut branch = inside
        .run(&["symbolic-ref", "--short", "-q", "HEAD"])
        .stdout
        .trim()
        .to_string();
    let mut new_branch = None;
    if branch.is_empty() {
        let reachable = inside.timed(
            &[
                "for-each-ref",
                "--contains",
                "HEAD",
                "refs/heads",
                "refs/remotes",
            ],
            TREE_TIMEOUT,
        );
        if reachable.code != 0 {
            return stays(format!(
                "git for-each-ref failed: {}",
                first_line(&reachable.stderr)
            ));
        }
        if reachable.stdout.trim().is_empty() {
            branch = format!("{}-head-{}", copy.branch, unix_ms(ctx.now));
            if let Err(why) = step(&["branch", &branch, "HEAD"]) {
                return stays(why);
            }
            new_branch = Some(branch.clone());
        }
    }
    inside.wait_for_index();
    if let Err(why) = step(&["add", "--sparse", "-A"]).and_then(|()| work_inside(ctx, &copy.path)) {
        return stays(why);
    }
    let _ = private_dir(patch_dir);
    let mut base_name = copy
        .path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "copy".into());
    // An agent may give several worktrees the same name, one after the other.
    if copy.path.parent().map(real) != Some(real(patch_dir)) {
        base_name.push_str(&format!("-{}", unix_ms(ctx.now)));
    }
    let patch_file = patch_dir.join(format!("{base_name}.patch"));
    match fs::symlink_metadata(&patch_file) {
        Ok(_) => {
            return stays(format!(
                "patch file {} already exists",
                patch_file.display()
            ));
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => {
            return stays(format!(
                "cannot inspect patch file {}: {}",
                patch_file.display(),
                io_error_code(&e)
            ));
        }
    }
    // A hard link fails if the name is taken, so nothing already there is overwritten, not even through a symlink.
    let temp = patch_dir.join(format!(
        ".{base_name}.patch.{}-{:016x}.tmp",
        std::process::id(),
        ctx.random.bits()
    ));
    let out_arg = format!("--output={}", temp.display());
    let mut diff_args = vec!["diff", "--cached"];
    diff_args.extend_from_slice(PATCH_FLAGS);
    diff_args.extend_from_slice(&[out_arg.as_str(), "HEAD"]);
    if let Err(why) = step(&diff_args) {
        let _ = fs::remove_file(&temp);
        return stays(why);
    }
    let saving = fs::metadata(&temp).map(|m| m.len() > 0).unwrap_or(false);
    if saving && let Err(e) = fs::hard_link(&temp, &patch_file) {
        let _ = fs::remove_file(&temp);
        return stays(if e.kind() == ErrorKind::AlreadyExists {
            format!("patch file {} already exists", patch_file.display())
        } else {
            format!(
                "could not save patch file {}: {}",
                patch_file.display(),
                io_error_code(&e)
            )
        });
    }
    let _ = fs::remove_file(&temp);
    let patched = if saving {
        format!(
            "; what was not committed is in {}, kept for {PATCH_DAYS} days",
            patch_file.display()
        )
    } else {
        String::new()
    };
    let ignored = inside
        .run(&["status", "--porcelain", "--ignored"])
        .stdout
        .lines()
        .filter(|l| l.starts_with("!!"))
        .count();
    let _ = inside.timed(&["fsmonitor--daemon", "stop"], TREE_TIMEOUT);
    let copy_s = copy.path.to_string_lossy();
    let removed = with_worktree_lock(&repository.main, || {
        Git {
            ctx,
            dir: &repository.main,
        }
        .timed(&["worktree", "remove", "--force", &copy_s], TREE_TIMEOUT)
    });
    if removed.code != 0 {
        // git forgets a copy once it starts to delete it, also when it cannot finish. Then nothing else would clear it.
        let why = match is_linked_worktree(ctx, repository, &copy.path) {
            Ok(false) => remove_rest(&copy.path).err(),
            _ => Some(format!(
                "git worktree remove failed: {}",
                first_line(&removed.stderr)
            )),
        };
        if let Some(why) = why {
            return Err(Kept {
                why: why + &patched,
                patch_path: saving.then_some(patch_file),
            });
        }
    }
    let ignored_part = if ignored > 0 {
        format!("; {ignored} ignored file(s) or folder(s) went with it")
    } else {
        String::new()
    };
    Ok(Removed {
        path: copy.path.clone(),
        line: format!(
            "Its working copy {} was removed{patched}{ignored_part}",
            copy.path.display()
        ),
        kept: false,
        patch_path: saving.then_some(patch_file),
        branch: (!branch.is_empty()).then_some(branch),
        new_branch,
        subagents: Vec::new(),
        ignored,
    })
}

/// Whether `path` has files that git cannot read. It passes over them without failing, so no patch has them. A folder
/// closed to its owner is opened to see whether it has any, and closed again before this answers: nothing is changed.
/// What is gone is not hidden, and a link is not followed. `closed` says that a folder around `path` is closed.
fn hides_work(path: &Path, closed: bool) -> bool {
    let denied = |e: std::io::Error| e.kind() == ErrorKind::PermissionDenied;
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) => return denied(e),
    };
    if !meta.is_dir() {
        return closed;
    }
    // Listing a folder needs one permission, and reaching what is in it another.
    let shut = fs::read_dir(path).is_err_and(denied)
        || fs::symlink_metadata(path.join(".")).is_err_and(denied);
    let mode = meta.permissions();
    let open = fs::Permissions::from_mode(mode.mode() | 0o700);
    if shut && fs::set_permissions(path, open).is_err() {
        return true;
    }
    let hides = match fs::read_dir(path) {
        Ok(inside) => inside
            .flatten()
            .any(|entry| hides_work(&entry.path(), closed || shut)),
        Err(e) => denied(e),
    };
    if shut {
        let _ = fs::set_permissions(path, mode);
    }
    hides
}

/// Removes what git left of a copy, after making the folders in it writable.
fn remove_rest(copy: &Path) -> Result<(), String> {
    open_up(copy);
    match fs::remove_dir_all(copy) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "not all of it could be removed ({}), and git no longer knows it. {} of files are left there: remove that \
             folder by hand, for example with `chmod -R u+w` on it and then `rm -rf`. If that is refused too, something \
             in it or around it is locked or belongs to another user",
            io_error_code(&e),
            size_words(open_up(copy))
        )),
    }
}

/// Makes every folder at and under `path` writable, and answers with the bytes of the files there. A link is never
/// followed, so nothing outside `path` is touched.
fn open_up(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() {
        return meta.len();
    }
    let mut mode = meta.permissions();
    if mode.mode() & 0o700 != 0o700 {
        mode.set_mode(mode.mode() | 0o700);
        let _ = fs::set_permissions(path, mode);
    }
    let inside = fs::read_dir(path).into_iter().flatten().flatten();
    inside.map(|entry| open_up(&entry.path())).sum()
}

fn expire_patches(ctx: &Context<'_>, dir: &Path) -> usize {
    let now = ctx.now;
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| {
            let p = e.path();
            e.file_type().is_ok_and(|t| t.is_file())
                && p.extension().and_then(|x| x.to_str()) == Some("patch")
                && fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|mt| now.duration_since(mt).ok())
                    .is_some_and(|age| age > PATCH_EXPIRY)
                && fs::remove_file(&p).is_ok()
        })
        .count()
}

#[cfg(test)]
#[path = "remove_tests.rs"]
mod tests;
