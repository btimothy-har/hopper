use super::*;
use crate::git::make_copy;
use crate::git::test_support::*;
use crate::run::CommandRunner;
use std::collections::BTreeMap;
use std::fs::{self, File, FileTimes};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

fn set_mtime(path: &Path, time: SystemTime) {
    File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_times(FileTimes::new().set_modified(time))
        .unwrap();
}

#[test]
fn remove_copy_saves_binary_patches_counts_ignored_handles_detached_head_and_expires_patches() {
    let s = Scratch::new("rm-all");
    let now = fixed_time();
    let tracer = Intercept::new(|_, _, _| None);
    let ctx = s.ctx(&tracer);

    // Clean copy with committed work and an ignored file: no patch saved, fsmonitor stopped.
    let clean = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap();
    let head = commit_file(&clean.path, "c.txt", "committed");
    fs::write(clean.path.join("x.log"), "noise").unwrap();
    let res = remove_copy(&ctx, &s.repository("alpha"), &clean);
    assert!(!res.kept);
    assert!(
        res.line.contains(&clean.path.display().to_string())
            && res.line.contains(&clean.branch)
            && res.line.contains("1 ignored")
    );
    assert_eq!(run_git(&s.main_dir, &["rev-parse", &clean.branch]), head);
    assert!(!clean.path.with_extension("patch").exists());
    assert!(
        tracer
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|(p, a, ..)| p == "git"
                && a.contains(&"fsmonitor--daemon".into())
                && a.contains(&"stop".into()))
    );

    // Dirty copy: Latin-1 & binary bytes, detached HEAD fallback branch, 29d/30d/31d expiry boundary.
    let dirty = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap();
    run_git(&dirty.path, &["checkout", "-q", "--detach"]);
    let loose_head = commit_file(&dirty.path, "loose.txt", "loose");
    let (latin, bin) = (b"caf\xe9\n", b"\x00\xff\xfe\x80\x00\x01");
    fs::write(dirty.path.join("latin.txt"), latin).unwrap();
    fs::write(dirty.path.join("blob.bin"), bin).unwrap();
    let pdir = dirty.path.parent().unwrap();
    let old_time = now - Duration::from_secs(31 * 86_400);
    for (name, mtime) in [
        ("old.patch", old_time),
        ("old.txt", old_time),
        ("boundary.patch", now - Duration::from_secs(30 * 86_400)),
        ("young.patch", now - Duration::from_secs(29 * 86_400)),
    ] {
        let p = pdir.join(name);
        fs::write(&p, "x").unwrap();
        set_mtime(&p, mtime);
    }
    let res = remove_copy(&ctx, &s.repository("alpha"), &dirty);
    let fallback = run_git(
        &s.main_dir,
        &[
            "for-each-ref",
            "--format=%(refname:short)",
            &format!("refs/heads/{}-head-*", dirty.branch),
        ],
    );
    assert!(
        !res.kept
            && !fallback.is_empty()
            && run_git(&s.main_dir, &["rev-parse", &fallback]) == loose_head
    );
    assert!(
        res.line.contains(&fallback)
            && res.line.contains("30 days")
            && res.line.contains("1 patch")
    );
    assert!(
        !pdir.join("old.patch").exists()
            && pdir.join("old.txt").exists()
            && pdir.join("boundary.patch").exists()
            && pdir.join("young.patch").exists()
    );

    let patch = pdir.join(format!(
        "{}.patch",
        dirty.path.file_name().unwrap().to_string_lossy()
    ));
    let fresh = s.root.join("fresh");
    run_git(
        &s.root,
        &[
            "clone",
            "-q",
            s.origin.to_str().unwrap(),
            fresh.to_str().unwrap(),
        ],
    );
    run_git(&fresh, &["apply", patch.to_str().unwrap()]);
    assert_eq!(
        (
            fs::read(fresh.join("latin.txt")).unwrap(),
            fs::read(fresh.join("blob.bin")).unwrap()
        ),
        (latin.to_vec(), bin.to_vec())
    );

    // Missing folder still expires old patches; first close into fresh patch folder creates 0700 dir.
    let stale = pdir.join("stale.patch");
    fs::write(&stale, "x").unwrap();
    set_mtime(&stale, old_time);
    let gone = remove_copy(&ctx, &s.repository("alpha"), &dirty);
    assert!(
        !gone.kept
            && !stale.exists()
            && gone.line.contains("gone")
            && gone.line.contains("1 patch")
    );

    {
        let fresh_copy = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap();
        fs::write(fresh_copy.path.join("u.txt"), "u").unwrap();
        assert!(!remove_copy(&ctx, &s.repository("fresh-patch-dir"), &fresh_copy).kept);
        let mode = fs::metadata(s.copies.join("fresh-patch-dir"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
    }
}

#[test]
fn remove_copy_ignores_user_diff_settings_refuses_existing_patch_and_guards_non_linked_paths() {
    let s = Scratch::new("rm-guards");
    let ctx = s.ctx(&SandboxRunner);

    // Patch save ignores diff.external, textconv, forced colour, and diff.noprefix.
    let copy = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap();
    let ext_diff = s.root.join("ext-diff.sh");
    let textconv = s.root.join("textconv.sh");
    fs::write(&ext_diff, "#!/bin/sh\necho 'EXTERNAL-DIFF'\n").unwrap();
    fs::write(&textconv, "#!/bin/sh\necho 'TEXTCONV'\n").unwrap();
    {
        fs::set_permissions(&ext_diff, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&textconv, fs::Permissions::from_mode(0o755)).unwrap();
    }
    run_git(
        &s.main_dir,
        &["config", "diff.external", ext_diff.to_str().unwrap()],
    );
    run_git(&s.main_dir, &["config", "color.diff", "always"]);
    run_git(&s.main_dir, &["config", "color.ui", "always"]);
    run_git(&s.main_dir, &["config", "diff.noprefix", "true"]);
    run_git(
        &s.main_dir,
        &["config", "diff.fake.textconv", textconv.to_str().unwrap()],
    );
    fs::write(copy.path.join(".gitattributes"), "*.bin diff=fake\n").unwrap();
    let bin = b"\x00\xff\xfe\x80\x00\x01";
    fs::write(copy.path.join("untracked.txt"), "kept text\n").unwrap();
    fs::write(copy.path.join("data.bin"), bin).unwrap();
    assert!(!remove_copy(&ctx, &s.repository("alpha"), &copy).kept);

    let patch = s.copies.join("alpha").join(format!(
        "{}.patch",
        copy.path.file_name().unwrap().to_string_lossy()
    ));
    let fresh = s.root.join("fresh");
    run_git(
        &s.root,
        &[
            "clone",
            "-q",
            s.origin.to_str().unwrap(),
            fresh.to_str().unwrap(),
        ],
    );
    run_git(&fresh, &["apply", patch.to_str().unwrap()]);
    assert_eq!(
        fs::read_to_string(fresh.join("untracked.txt")).unwrap(),
        "kept text\n"
    );
    assert_eq!(fs::read(fresh.join("data.bin")).unwrap(), bin);

    // Existing folder, regular file, or symlink at patch path keeps copy without overwriting.
    for kind in ["folder", "file", "symlink"] {
        let stuck = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap();
        fs::write(stuck.path.join("new.txt"), "fresh").unwrap();
        let p = stuck.path.parent().unwrap().join(format!(
            "{}.patch",
            stuck.path.file_name().unwrap().to_string_lossy()
        ));
        let target = s.root.join(format!("target-{kind}.txt"));
        match kind {
            "folder" => fs::create_dir(&p).unwrap(),
            "file" => fs::write(&p, "existing").unwrap(),
            _ => {
                fs::write(&target, "keep").unwrap();
                std::os::unix::fs::symlink(&target, &p).unwrap();
            }
        }
        let kept = remove_copy(&ctx, &s.repository("alpha"), &stuck);
        assert!(
            kept.kept
                && stuck.path.join("new.txt").exists()
                && kept.line.contains("already exists"),
            "{kind}: {}",
            kept.line
        );
        if kind == "symlink" {
            assert_eq!(fs::read_to_string(&target).unwrap(), "keep");
        }
    }

    // Main checkout and plain folder are refused before any git staging or branch creation.
    fs::write(s.main_dir.join("main-untracked.txt"), "do not stage").unwrap();
    let main_copy = WorkingCopy {
        path: s.main_dir.clone(),
        branch: "job/m".into(),
        base: "refs/heads/main".into(),
        subfolder: None,
    };
    let res = remove_copy(&ctx, &s.repository("alpha"), &main_copy);
    assert!(res.kept && res.line.contains("not a linked working copy"));
    assert!(run_git(&s.main_dir, &["diff", "--cached", "--name-only"]).is_empty());

    // Registered linked worktree whose .git file was deleted must be refused before staging the enclosing main checkout.
    let nested_wt = s.main_dir.join("nested-wt");
    run_git(
        &s.main_dir,
        &[
            "worktree",
            "add",
            "--no-track",
            "-b",
            "job/nested",
            nested_wt.to_str().unwrap(),
            "HEAD",
        ],
    );
    fs::remove_file(nested_wt.join(".git")).unwrap();
    let lost_git = remove_copy(
        &ctx,
        &s.repository("alpha"),
        &WorkingCopy {
            path: nested_wt,
            branch: "job/nested".into(),
            base: "refs/heads/main".into(),
            subfolder: None,
        },
    );
    assert!(lost_git.kept && lost_git.line.contains("not a linked working copy"));
    assert!(run_git(&s.main_dir, &["diff", "--cached", "--name-only"]).is_empty());

    let plain = s.root.join("no-git-dir");
    fs::create_dir_all(&plain).unwrap();
    let non_wt = remove_copy(
        &ctx,
        &s.repository("alpha"),
        &WorkingCopy {
            path: plain,
            branch: "job/x".into(),
            base: "refs/heads/main".into(),
            subfolder: None,
        },
    );
    assert!(non_wt.kept && non_wt.line.contains("not a linked working copy"));
}

#[test]
fn remove_copy_refuses_main_checkout_symlinked_main_other_repo_worktree_and_fake_dot_git_file() {
    let s_a = Scratch::new("rm-guard-a");
    let s_b = Scratch::new("rm-guard-b");
    let wt_b = s_a.root.join("wt-b");
    let fake_wt = s_a.root.join("fake-wt");
    fs::create_dir_all(&fake_wt).unwrap();
    run_git(
        &s_b.main_dir,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "job/b",
            wt_b.to_str().unwrap(),
        ],
    );
    fs::write(wt_b.join("marker.txt"), "keep-b").unwrap();
    fs::write(fake_wt.join(".git"), "gitdir: /nonexistent\n").unwrap();
    fs::write(fake_wt.join("marker.txt"), "keep-fake").unwrap();
    let main_link = s_a.root.join("main-link");
    std::os::unix::fs::symlink(&s_a.main_dir, &main_link).unwrap();

    let repository_a = s_a.repository("repo-a");

    for (label, target, expect_no_git) in [
        ("main checkout directly", &s_a.main_dir, true),
        ("main checkout via symlink", &main_link, true),
        ("other repository worktree", &wt_b, false),
        ("plain folder with .git file", &fake_wt, false),
    ] {
        let tracer = Intercept::new(|_, _, _| None);
        let ctx = s_a.ctx(&tracer);
        let copy = WorkingCopy {
            path: target.clone(),
            branch: "job/x".into(),
            base: "main".into(),
            subfolder: None,
        };
        let res = remove_copy(&ctx, &repository_a, &copy);
        assert!(res.kept, "{label}: must keep copy, got {}", res.line);
        assert!(
            res.line
                .contains("it is not a linked working copy of this repository"),
            "{label}: {}",
            res.line
        );
        assert!(target.exists(), "{label}: target must still exist");
        if expect_no_git {
            assert!(
                tracer.git_calls().is_empty(),
                "{label}: .git is_file() guard must stop before running git, saw {:?}",
                tracer.git_calls()
            );
        }
    }

    // Entry-0 skip guard in is_linked_worktree: even if entry 0 has a .git file (passes is_file()),
    // .skip(1) must reject it before any git worktree remove runs.
    let entry0_out = format!("worktree {}\nHEAD 1111111\n\n", fake_wt.display());
    let entry0_runner = Intercept::new(move |prog, args, _| {
        assert_eq!(prog, "git");
        if args.contains(&"worktree") && args.contains(&"list") {
            Some(crate::run::CommandOutput {
                code: 0,
                stdout: entry0_out.clone(),
                stderr: String::new(),
            })
        } else {
            panic!("must not run git {args:?} after entry-0 refusal")
        }
    });
    let entry0_ctx = s_a.ctx(&entry0_runner);
    let entry0_copy = WorkingCopy {
        path: fake_wt.clone(),
        branch: "job/e0".into(),
        base: "main".into(),
        subfolder: None,
    };
    let entry0_res = remove_copy(&entry0_ctx, &repository_a, &entry0_copy);
    assert!(entry0_res.kept, "entry 0 must stay: {}", entry0_res.line);
    assert!(
        entry0_res
            .line
            .contains("it is not a linked working copy of this repository"),
        "{}",
        entry0_res.line
    );

    assert!(s_a.main_dir.join(".git").is_dir());
    assert!(wt_b.join("marker.txt").is_file());
    assert!(fake_wt.join("marker.txt").is_file());
}

#[test]
fn remove_copy_skips_backup_branch_when_detached_head_is_reachable_from_a_ref() {
    let s = Scratch::new("rm-detached-reachable");
    let ctx = s.ctx(&SandboxRunner);
    let copy = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap();
    run_git(&copy.path, &["checkout", "-q", "--detach", "main"]);
    let res = remove_copy(&ctx, &s.repository("alpha"), &copy);
    assert!(!res.kept, "{}", res.line);
    assert!(
        !res.line.contains("its branch"),
        "should not claim a branch was kept: {}",
        res.line
    );
    let branches = run_git(
        &s.main_dir,
        &[
            "for-each-ref",
            "--format=%(refname:short)",
            &format!("refs/heads/{}-head-*", copy.branch),
        ],
    );
    assert!(
        branches.is_empty(),
        "unexpected backup branch created for reachable detached HEAD: {branches}"
    );
}

#[test]
fn a_copy_stays_while_a_repository_inside_it_holds_work_that_is_nowhere_else() {
    let s = Scratch::new("rm-nested");
    let ctx = s.ctx(&SandboxRunner);
    let origin = s.origin.to_str().unwrap();
    // A submodule and a clone that was put there by hand are the same to git here.
    let clone_into = |copy: &WorkingCopy| {
        run_git(&copy.path, &["clone", "-q", origin, "vendor/inner"]);
        copy.path.join("vendor/inner")
    };
    for (work, why) in [
        ("edited", "not committed"),
        ("untracked", "not committed"),
        ("committed", "not pushed"),
        ("stashed", "not pushed"),
    ] {
        let copy = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap();
        let inner = clone_into(&copy);
        match work {
            "edited" => fs::write(inner.join("a.txt"), "two").unwrap(),
            "untracked" => fs::write(inner.join("new.txt"), "new").unwrap(),
            "committed" => drop(commit_file(&inner, "c.txt", "committed")),
            _ => {
                fs::write(inner.join("a.txt"), "two").unwrap();
                run_git(&inner, &["stash", "-q"]);
            }
        }
        let res = remove_copy(&ctx, &s.repository("alpha"), &copy);
        assert!(res.kept, "{work}: {}", res.line);
        assert!(inner.exists(), "{work}");
        assert!(
            res.line.contains("vendor/inner") && res.line.contains(why),
            "{}",
            res.line
        );

        // Once that is dealt with, the copy goes like any other.
        fs::remove_dir_all(&inner).unwrap();
        let res = remove_copy(&ctx, &s.repository("alpha"), &copy);
        assert!(!res.kept, "{work}: {}", res.line);
    }

    let copy = make_copy(&ctx, &s.repository("alpha"), &s.main_dir, None).unwrap();
    clone_into(&copy);
    let res = remove_copy(&ctx, &s.repository("alpha"), &copy);
    assert!(!res.kept, "{}", res.line);
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// A read-only folder in the copy, with another in it, as a copied program leaves.
fn read_only_folders(copy: &Path) -> [PathBuf; 2] {
    let outer = copy.join("probe");
    let inner = outer.join("lib");
    fs::create_dir_all(&inner).unwrap();
    fs::write(inner.join("tool.log"), "x".repeat(2048)).unwrap();
    [inner, outer]
}

fn is_root() -> bool {
    let id = SandboxRunner.run("id", &["-u"], Default::default());
    id.stdout.trim() == "0"
}

/// Everything under a folder, with its mode and what is in it.
fn contents(folder: &Path) -> BTreeMap<PathBuf, (u32, Vec<u8>)> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let meta = fs::symlink_metadata(&path).unwrap();
        let bytes = if meta.is_dir() {
            found.extend(contents(&path));
            Vec::new()
        } else {
            fs::read(&path).unwrap_or_default()
        };
        found.insert(path, (meta.permissions().mode(), bytes));
    }
    found
}

/// Gives the folders their modes, inner ones first, and checks that `removal` keeps the copy with every file, folder and
/// mode as it was.
fn stays_as_it_was(
    copy: &Path,
    modes: &[(&Path, u32)],
    removal: impl FnOnce() -> Removed,
) -> Removed {
    let open = || {
        modes
            .iter()
            .rev()
            .for_each(|(folder, _)| set_mode(folder, 0o700))
    };
    let close = || {
        modes
            .iter()
            .for_each(|(folder, mode)| set_mode(folder, *mode))
    };
    open();
    let before = contents(copy);
    close();
    let done = removal();
    for (folder, mode) in modes.iter().rev() {
        assert_eq!(
            mode_of(folder),
            *mode,
            "{}: {}",
            folder.display(),
            done.line
        );
        set_mode(folder, 0o700);
    }
    assert!(done.kept, "{}", done.line);
    assert_eq!(contents(copy), before, "{}", done.line);
    done
}

#[test]
fn a_copy_with_a_read_only_folder_is_removed_and_no_link_is_followed() {
    let s = Scratch::new("rm-read-only");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    let outside = s.root.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("kept.txt"), "kept").unwrap();
    set_mode(&outside, 0o500);

    let copy = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
    fs::write(copy.path.join("u.txt"), "not committed").unwrap();
    let folders = read_only_folders(&copy.path);
    symlink(&outside, folders[1].join("out.link")).unwrap();
    folders.iter().for_each(|folder| set_mode(folder, 0o500));

    let (done, _) = close_copy(&ctx, &repository, &copy, &|_| true);

    let seen = (mode_of(&outside), fs::read(outside.join("kept.txt")).ok());
    set_mode(&outside, 0o700);
    assert!(!done.kept && !copy.path.exists(), "{}", done.line);
    assert!(done.patch_path.is_some_and(|patch| patch.exists()));
    assert_eq!(seen, (0o500, Some(b"kept".to_vec())));
}

#[test]
fn a_copy_that_cannot_be_removed_says_what_is_left_and_what_to_do() {
    // Root ignores the folder's mode, so there is nothing to see when the tests run as root.
    if is_root() {
        return;
    }
    let s = Scratch::new("rm-stuck");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    // Nothing may change the folder around the copy, so the copy's own folder cannot go.
    let holder = s.root.join("holder");
    let path = holder.join("copy");
    let at = path.to_str().unwrap();
    run_git(
        &s.main_dir,
        &["worktree", "add", "-q", "-b", "job/stuck", at],
    );
    fs::write(path.join("u.txt"), "not committed").unwrap();
    set_mode(&holder, 0o500);
    let copy = WorkingCopy {
        path: path.clone(),
        branch: "job/stuck".into(),
        base: String::new(),
        subfolder: None,
    };

    let done = remove_copy(&ctx, &repository, &copy);

    set_mode(&holder, 0o700);
    assert!(done.kept && contents(&path).is_empty(), "{}", done.line);
    let patch = done.patch_path.expect("a patch").display().to_string();
    for part in [
        at,
        "0 bytes",
        "remove that folder by hand",
        "chmod -R u+w",
        &patch,
    ] {
        assert!(done.line.contains(part), "{part}: {}", done.line);
    }
    assert!(
        !done.line.contains("git worktree remove failed"),
        "{}",
        done.line
    );
}

#[test]
fn a_locked_copy_is_left_as_it_was() {
    let s = Scratch::new("rm-locked");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    let copy = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
    let [inner, outer] = read_only_folders(&copy.path);
    let empty = copy.path.join("empty");
    fs::create_dir(&empty).unwrap();
    run_git(
        &s.main_dir,
        &["worktree", "lock", copy.path.to_str().unwrap()],
    );

    let modes = [
        (inner.as_path(), 0o500),
        (outer.as_path(), 0o500),
        (empty.as_path(), 0o000),
    ];
    let done = stays_as_it_was(&copy.path, &modes, || remove_copy(&ctx, &repository, &copy));

    assert!(
        done.line.contains("git worktree remove failed"),
        "{}",
        done.line
    );
}

#[test]
fn a_folder_closed_to_its_owner_keeps_the_copy_only_when_it_hides_a_file() {
    // Root reads every folder, so there is nothing to see when the tests run as root.
    if is_root() {
        return;
    }
    let s = Scratch::new("rm-closed");
    let ctx = s.ctx(&SandboxRunner);
    let repository = s.repository("alpha");
    // What is in the folder, and whether a copy stays for it. git reads a folder of mode 500, so the patch has its file.
    let (nothing, folder, file) = ("", "sub/", "sub/work.txt");
    let cases = [
        (0o000, nothing, false),
        (0o000, folder, false),
        (0o000, file, true),
        (0o100, nothing, false),
        (0o100, folder, false),
        (0o100, file, true),
        (0o200, nothing, false),
        (0o200, folder, false),
        (0o200, file, true),
        (0o300, nothing, false),
        (0o300, folder, false),
        (0o300, file, true),
        (0o400, nothing, false),
        (0o400, folder, false),
        (0o400, file, true),
        (0o500, nothing, false),
        (0o500, folder, false),
        (0o500, file, false),
        (0o600, nothing, false),
        (0o600, folder, false),
        (0o600, file, true),
    ];
    for (mode, inside, stays) in cases {
        let case = format!("{mode:03o} with {inside:?}");
        let copy = make_copy(&ctx, &repository, &s.main_dir, None).unwrap();
        fs::write(copy.path.join("u.txt"), "not committed").unwrap();
        let closed = copy.path.join("closed");
        fs::create_dir(&closed).unwrap();
        if inside == folder {
            fs::create_dir(closed.join("sub")).unwrap();
        } else if inside == file {
            fs::create_dir(closed.join("sub")).unwrap();
            fs::write(closed.join(file), "precious").unwrap();
        }
        let remove = || remove_copy(&ctx, &repository, &copy);

        if stays {
            let done = stays_as_it_was(&copy.path, &[(&closed, mode)], remove);
            for part in ["cannot be read", "chmod -R u+rwX", "access list"] {
                assert!(done.line.contains(part), "{case}: {}", done.line);
            }
        } else {
            set_mode(&closed, mode);
            let done = remove();
            assert!(!done.kept && !copy.path.exists(), "{case}: {}", done.line);
            let patch = fs::read_to_string(done.patch_path.expect("a patch")).unwrap();
            assert_eq!(patch.contains("precious"), inside == file, "{case}");
        }
    }
}

#[test]
fn what_is_gone_is_not_hidden() {
    let s = Scratch::new("rm-vanished");
    assert!(!hides_work(&s.root.join("gone"), false));
}
