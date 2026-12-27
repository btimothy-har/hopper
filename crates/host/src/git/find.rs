use super::{Context, Git, GitError, Repository, first_line, real};
use hopper_domain::printable_line;
use std::path::{Path, PathBuf};

/// The repository that `folder` is in. The folder may be the repository or lie inside it, may be reached through a
/// link, and may be in a linked worktree, whose repository is still the person's main checkout.
///
/// The error is for the person, who chose the folder.
pub fn find_repository(ctx: &Context<'_>, folder: &Path) -> Result<Repository, GitError> {
    let name = |path: &Path| printable_line(&path.to_string_lossy());
    let shown = name(folder);
    if !folder.is_dir() {
        return Err(GitError::new(format!(
            "there is no folder {shown}. Put it back, or choose another worksite"
        )));
    }
    let folder = real(folder);
    let top = top_of(ctx, &folder)?.ok_or_else(|| {
        GitError::new(format!(
            "{shown} is not in a git repository with files checked out. Run `git init` in it, or choose another worksite"
        ))
    })?;
    let git = Git { ctx, dir: &top };
    let dirs = git.run(&["rev-parse", "--absolute-git-dir", "--git-common-dir"]);
    let mut lines = dirs.stdout.lines();
    let (0, Some(own), Some(common)) = (dirs.code, lines.next(), lines.next()) else {
        return Err(cannot_read(&shown, &dirs.stderr));
    };
    // git answers the second one from where it stands.
    if real(Path::new(own)) == real(&top.join(common)) {
        return Ok(named(top));
    }
    let list = git.run(&["worktree", "list", "--porcelain"]);
    if list.code != 0 {
        return Err(cannot_read(&shown, &list.stderr));
    }
    // git names the main checkout first, or the bare repository when there is none.
    let first = list.stdout.lines().next().unwrap_or_default();
    let main = real(Path::new(first.strip_prefix("worktree ").unwrap_or(first)));
    if main.is_dir() && top_of(ctx, &main)?.as_deref() == Some(&main) {
        return Ok(named(main));
    }
    Err(GitError::new(format!(
        "{shown} is a worktree of {}, which has no files checked out. Choose a worksite in an ordinary clone",
        name(&main)
    )))
}

/// Whether git has `folder` in a checkout.
pub(super) fn is_in_repository(ctx: &Context<'_>, folder: &Path) -> Result<bool, GitError> {
    // A folder that is not there gets its own words from `find_repository`.
    Ok(!folder.is_dir() || top_of(ctx, folder)?.is_some())
}

/// The top of the checkout that `folder` is in, if it is in one.
fn top_of(ctx: &Context<'_>, folder: &Path) -> Result<Option<PathBuf>, GitError> {
    let out = Git { ctx, dir: folder }.run(&["rev-parse", "--show-toplevel"]);
    if out.code == 0 {
        let top = out.stdout.strip_suffix('\n').unwrap_or(&out.stdout);
        return Ok(Some(real(Path::new(top))));
    }
    let none = ["not a git repository", "must be run in a work tree"];
    if none.iter().any(|why| out.stderr.contains(why)) {
        return Ok(None);
    }
    let shown = printable_line(&folder.to_string_lossy());
    Err(cannot_read(&shown, &out.stderr))
}

fn cannot_read(folder: &str, said: &str) -> GitError {
    GitError::new(format!(
        "git cannot read the repository of {folder}: {}. Run `git status` there to see all that git says, then try \
         again",
        first_line(said)
    ))
}

fn named(main: PathBuf) -> Repository {
    let label = main.file_name().map(|name| name.to_string_lossy().into());
    Repository {
        label: label.unwrap_or_default(),
        main,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::make_copy;
    use crate::git::test_support::*;
    use std::fs;

    #[test]
    fn a_worksite_leads_to_the_main_checkout() {
        let s = Scratch::new("find");
        let ctx = s.ctx(&SandboxRunner);
        let link = s.root.join("link");
        std::os::unix::fs::symlink(s.main_dir.join("areas"), &link).unwrap();
        // Outside the repository, and inside it as some tools do.
        let (beside, within) = (s.root.join("beside"), s.main_dir.join("trees/one"));
        for path in [&beside, &within] {
            let path = path.to_str().unwrap();
            run_git(&s.main_dir, &["worktree", "add", "-q", "--detach", path]);
        }
        for worksite in [
            s.main_dir.clone(),
            s.main_dir.join("areas/team-a"),
            link.join("team-a"),
            beside.clone(),
            beside.join("areas/team-a"),
            within.join("areas/team-a"),
        ] {
            let found = find_repository(&ctx, &worksite).unwrap();
            assert_eq!(found, s.repository("alpha"), "{}", worksite.display());
            let copy = make_copy(&ctx, &found, &worksite, None).unwrap();
            let inside = worksite.ends_with("team-a").then_some("areas/team-a");
            assert_eq!(copy.subfolder.as_deref(), inside, "{}", worksite.display());
        }
    }

    #[test]
    fn a_repository_whose_git_folder_is_elsewhere_is_its_own_main_checkout() {
        let s = Scratch::new("find-apart");
        let apart = s.root.join("apart");
        let git_dir = format!("--separate-git-dir={}", s.root.join("elsewhere").display());
        let origin = s.origin.to_str().unwrap();
        run_git(&s.root, &["clone", "-q", &git_dir, origin, "apart"]);
        let found = find_repository(&s.ctx(&SandboxRunner), &apart.join("areas")).unwrap();
        assert_eq!((found.main, found.label.as_str()), (apart, "apart"));
    }

    #[test]
    fn a_worksite_without_a_repository_is_refused_in_words() {
        let s = Scratch::new("find-none");
        let ctx = s.ctx(&SandboxRunner);
        let refusal = |worksite: &Path| find_repository(&ctx, worksite).unwrap_err().message;
        assert!(refusal(&s.root.join("gone")).starts_with("there is no folder "));
        assert!(refusal(&s.main_dir.join("a.txt")).starts_with("there is no folder "));
        let plain = s.root.join("plain");
        fs::create_dir(&plain).unwrap();
        for worksite in [&plain, &s.origin, &s.main_dir.join(".git")] {
            let said = refusal(worksite);
            assert!(said.contains(" is not in a git repository"), "{said}");
        }
        let tree = s.root.join("tree");
        let path = tree.to_str().unwrap();
        run_git(&s.origin, &["worktree", "add", "-q", "--detach", path]);
        assert!(refusal(&tree).contains("which has no files checked out"));
        let broken = Intercept::new(|_, _, _| Some(cmd_out(128, "", "fatal: dubious\n")));
        let said = find_repository(&s.ctx(&broken), &s.main_dir).unwrap_err();
        let why = "fatal: dubious. Run `git status` there to see all that git says, then try again";
        assert!(said.message.ends_with(why), "{said}");
    }
}
