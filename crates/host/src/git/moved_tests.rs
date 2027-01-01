use super::*;
use crate::git::test_support::*;
use crate::git::{Checkout, floor_checkout, floor_folder, make_copy, refresh_floor_folder};
use crate::run::{CommandRunner, RunOptions};
use hopper_domain::FloorId;
use std::os::unix::fs::PermissionsExt;

const NONE: Ours<'static> = Ours {
    open: &[],
    known: &[],
};

fn kin(s: &Scratch, old: &Path, new: &Path, ours: Ours<'_>) -> Kin {
    recognise(&s.ctx(&SandboxRunner), old, new, ours)
        .unwrap()
        .kin
}

/// The checkout of a foreman and the working copy of a job.
fn at_work(s: &Scratch, worksite: &Path) -> (PathBuf, PathBuf) {
    let ctx = s.ctx(&SandboxRunner);
    let floor = floor_folder(&ctx, worksite, &FloorId::mint(7), None).unwrap();
    let repository = find_repository(&ctx, worksite).unwrap();
    let (copy, _) = make_copy(&ctx, &repository, worksite, None).unwrap();
    (floor.path, copy.path)
}

#[test]
fn git_works_again_in_the_working_copies_of_a_renamed_repository() {
    let s = Scratch::new("moved");
    let ctx = s.ctx(&SandboxRunner);
    let (floor, copy) = at_work(&s, &s.main_dir);
    std::fs::write(copy.join("open.txt"), "half done").unwrap();
    let new = s.root.join("renamed");
    fs::rename(&s.main_dir, &new).unwrap();
    for folder in [&floor, &copy] {
        assert_ne!(git_exit(folder, &["status"]), 0, "{}", folder.display());
    }

    let open = [copy.clone()];
    let ours = Ours {
        open: &open,
        known: &[],
    };
    let found = recognise(&ctx, &s.main_dir, &new, ours).unwrap();
    assert_eq!(
        found,
        Found {
            kin: Kin::Same,
            were: vec![s.main_dir.clone()]
        }
    );
    // Looking connects nothing.
    assert_ne!(git_exit(&copy, &["status"]), 0);
    // Also when a server died after it, and the person asks again.
    for _ in 0..2 {
        reconnect(&ctx, &new, &open).unwrap();
        assert_eq!(kin(&s, &s.main_dir, &new, ours), Kin::Same);
    }
    assert_eq!(run_git(&copy, &["status", "--porcelain"]), "?? open.txt");
    assert_eq!(run_git(&floor, &["status", "--porcelain"]), "");
    for folder in [&floor, &copy] {
        let commit = commit_file(folder, "new.txt", "new");
        assert_eq!(run_git(&new, &["cat-file", "-t", &commit]), "commit");
    }

    let again = floor_folder(&ctx, &new, &FloorId::mint(7), None).unwrap();
    assert_eq!(again.path, floor);
    assert!(refresh_floor_folder(&ctx, &new, &FloorId::mint(7), &|| true).is_ok());
}

#[test]
fn a_working_copy_that_cannot_be_written_to_keeps_no_other_from_its_repository() {
    let s = Scratch::new("moved-closed");
    let ctx = s.ctx(&SandboxRunner);
    let (floor, first) = at_work(&s, &s.main_dir);
    let (_, second) = at_work(&s, &s.main_dir);
    let new = s.root.join("renamed");
    fs::rename(&s.main_dir, &new).unwrap();
    let allow =
        |path: &Path, mode| fs::set_permissions(path, PermissionsExt::from_mode(mode)).unwrap();
    // Neither the folder nor the file in the first one, and only the file in the second.
    allow(&first.join(".git"), 0o444);
    allow(&first, 0o555);
    allow(&second, 0o555);
    reconnect(&ctx, &new, &[floor, second.clone()]).unwrap();
    let refused = reconnect(&ctx, &new, std::slice::from_ref(&first)).unwrap_err();
    assert!(
        refused.message.contains("could not be written to"),
        "{refused}"
    );
    allow(&first, 0o755);
    allow(&second, 0o755);
    reconnect(&ctx, &new, &[first, second]).unwrap();
}

#[test]
fn a_list_of_working_copies_that_cannot_be_read_is_told() {
    let s = Scratch::new("moved-unlisted");
    let ctx = s.ctx(&SandboxRunner);
    // Without a list there is nothing to connect.
    reconnect(&ctx, &s.main_dir, &[]).unwrap();
    let (floor, copy) = at_work(&s, &s.main_dir);
    let new = s.root.join("renamed");
    fs::rename(&s.main_dir, &new).unwrap();
    let list = new.join(".git/worktrees");
    let allow = |mode| fs::set_permissions(&list, PermissionsExt::from_mode(mode)).unwrap();
    allow(0o311);
    let refused = [&[][..], std::slice::from_ref(&copy)]
        .map(|open| reconnect(&ctx, &new, open).unwrap_err().message);
    allow(0o755);
    for said in refused {
        assert!(
            said.contains("could not be listed: Permission denied"),
            "{said}"
        );
    }
    reconnect(&ctx, &new, &[floor, copy]).unwrap();
}

#[test]
fn an_open_working_copy_that_is_gone_is_told_as_that() {
    let s = Scratch::new("moved-gone");
    let ctx = s.ctx(&SandboxRunner);
    let (_, copy) = at_work(&s, &s.main_dir);
    let new = s.root.join("renamed");
    fs::rename(&s.main_dir, &new).unwrap();
    fs::remove_dir_all(&copy).unwrap();
    let said = reconnect(&ctx, &new, &[copy]).unwrap_err().message;
    assert!(
        said.ends_with("is not there. Put it back, or close its Job"),
        "{said}"
    );
}

#[test]
fn any_working_copy_that_hopper_knows_of_is_enough_without_an_open_job() {
    let s = Scratch::new("moved-known");
    let (floor, _) = at_work(&s, &s.main_dir);
    let new = s.root.join("renamed");
    fs::rename(&s.main_dir, &new).unwrap();
    assert_eq!(kin(&s, &s.main_dir, &new, NONE), Kin::Unknown);
    let known = [s.root.join("long-gone"), floor];
    let ours = Ours {
        open: &[],
        known: &known,
    };
    assert_eq!(kin(&s, &s.main_dir, &new, ours), Kin::Same);
}

#[test]
fn a_copied_folder_takes_no_working_copy_from_the_first_one() {
    let s = Scratch::new("moved-copied");
    let (floor, copy) = at_work(&s, &s.main_dir);
    let new = s.root.join("copied");
    let (from, to) = (s.main_dir.to_str().unwrap(), new.to_str().unwrap());
    let copied = SandboxRunner.run("cp", &["-R", from, to], RunOptions::default());
    assert_eq!(copied.code, 0, "{}", copied.stderr);
    let open = [copy.clone()];
    let ours = Ours {
        open: &open,
        known: &[],
    };
    assert_eq!(kin(&s, &s.main_dir, &new, ours), Kin::Clone);
    // Also where the worksite was a folder in it that is gone.
    let gone = s.main_dir.join("areas/gone");
    assert_eq!(kin(&s, &gone, &new, ours), Kin::Unknown);

    // Nor when the copied one has work of its own, and is then moved itself.
    let ctx = s.ctx(&SandboxRunner);
    let floor_of = |main: &Path| {
        floor_folder(&ctx, main, &FloorId::mint(7), None)
            .unwrap()
            .path
    };
    assert_ne!(floor_of(&new), floor);
    let copied = find_repository(&ctx, &new).unwrap();
    let (own, _) = make_copy(&ctx, &copied, &new, None).unwrap();
    let moved = s.root.join("copied-and-moved");
    fs::rename(&new, &moved).unwrap();
    let open = [own.path.clone()];
    let ours = Ours {
        open: &open,
        known: &[],
    };
    assert_eq!(kin(&s, &new, &moved, ours), Kin::Same);
    reconnect(&ctx, &moved, &open).unwrap();
    for (folder, main) in [
        (&copy, &s.main_dir),
        (&floor, &s.main_dir),
        (&own.path, &moved),
    ] {
        let home = run_git(folder, &["rev-parse", "--git-common-dir"]);
        assert_eq!(
            PathBuf::from(home),
            main.join(".git"),
            "{}",
            folder.display()
        );
    }
    assert!(reconnect(&ctx, &moved, &[copy]).is_err());
}

#[test]
fn a_foremans_checkout_is_found_when_its_repository_is_gone() {
    let s = Scratch::new("moved-checkout");
    let ctx = s.ctx(&SandboxRunner);
    let inside = s.main_dir.join("areas/team-a");
    let floor = at_work(&s, &s.main_dir).0;
    let (id, other) = (FloorId::mint(7), FloorId::mint(8));
    let found = |worksite: &Path, id| floor_checkout(&ctx, worksite, id);
    assert_eq!(found(&inside, &id), Some(floor.clone()));
    assert_eq!(found(&s.main_dir, &other), None);
    let new = s.root.join("renamed");
    fs::rename(&s.main_dir, &new).unwrap();
    for worksite in [&s.main_dir, &inside] {
        let checkout = found(worksite, &id);
        assert_eq!(checkout.as_ref(), Some(&floor));
        // It is enough to know the repository by.
        let known = [floor.clone()];
        let ours = Ours {
            open: &[],
            known: &known,
        };
        assert_eq!(kin(&s, worksite, &new, ours), Kin::Same);
    }
    assert_eq!(found(&s.main_dir, &other), None);
}

#[test]
fn a_clone_shares_the_history_and_another_repository_does_not() {
    let s = Scratch::new("moved-clone");
    let (_, copy) = at_work(&s, &s.main_dir);
    let origin = s.origin.to_str().unwrap();
    run_git(&s.root, &["clone", "-q", origin, "clone"]);
    commit_file(&s.peer, "b.txt", "two");
    run_git(&s.peer, &["push", "-q", "origin", "main"]);
    let url = format!("file://{origin}");
    run_git(&s.root, &["clone", "-q", "--depth", "1", &url, "short"]);
    run_git(&s.main_dir, &["pull", "-q"]);
    run_git(&s.root, &["init", "-q", "-b", "main", "other"]);
    let other = s.root.join("other");
    assert_eq!(
        kin(&s, &s.main_dir, &other, NONE),
        Kin::Unknown,
        "no commit"
    );
    commit_file(&other, "x.txt", "x");
    let plain = s.root.join("plain");
    fs::create_dir(&plain).unwrap();

    let open = [copy];
    for ours in [
        NONE,
        Ours {
            open: &open,
            known: &[],
        },
    ] {
        for (new, expected) in [
            (s.root.join("clone"), Kin::Clone),
            (s.root.join("short"), Kin::Clone),
            (other.clone(), Kin::Stranger),
            (plain.clone(), Kin::Stranger),
        ] {
            let found = kin(&s, &s.main_dir, &new, ours);
            assert_eq!(found, expected, "{}", new.display());
        }
    }
    let ctx = s.ctx(&SandboxRunner);
    let refused = recognise(&ctx, &s.main_dir, &s.root.join("nowhere"), NONE).unwrap_err();
    assert!(refused.message.contains("there is no folder"), "{refused}");
}

#[test]
fn a_folder_inside_a_repository_moves_with_it_or_within_it() {
    let s = Scratch::new("moved-inside");
    let ctx = s.ctx(&SandboxRunner);
    let old = s.main_dir.join("areas/team-a");
    let (floor, copy) = at_work(&s, &old);
    let open = [copy.clone()];
    let ours = Ours {
        open: &open,
        known: &[],
    };
    let beside = s.main_dir.join("areas/team-b");
    assert_eq!(kin(&s, &old, &beside, ours), Kin::Same);

    let new = s.root.join("renamed/areas/team-a");
    fs::rename(&s.main_dir, s.root.join("renamed")).unwrap();
    assert_eq!(kin(&s, &old, &new, ours), Kin::Same);
    reconnect(&ctx, &new, &open).unwrap();
    assert_eq!(run_git(&copy, &["status", "--porcelain"]), "");
    let again = floor_folder(&ctx, &new, &FloorId::mint(7), None).unwrap();
    assert_eq!(again.path, floor);
}

#[test]
fn outside_git_nobody_can_know() {
    let s = Scratch::new("moved-plain");
    let (old, new) = (s.root.join("old"), s.root.join("new"));
    fs::create_dir(&new).unwrap();
    assert_eq!(kin(&s, &old, &new, NONE), Kin::Unknown);
    fs::create_dir(&old).unwrap();
    assert_eq!(kin(&s, &old, &new, NONE), Kin::Unknown);
    reconnect(&s.ctx(&SandboxRunner), &new, &[]).unwrap();
}

#[test]
fn a_foreman_gets_a_new_checkout_in_a_clone_and_its_old_one_stays() {
    let s = Scratch::new("moved-floor");
    let mut ctx = s.ctx(&SandboxRunner);
    // Both repositories have their checkouts in one folder, whatever they are called.
    ctx.checkout = Checkout {
        folder: Some(s.root.join("checkouts")),
        only: None,
    };
    let id = FloorId::mint(7);
    let old = floor_folder(&ctx, &s.main_dir, &id, None).unwrap().path;
    fs::write(old.join("open.txt"), "half done").unwrap();
    run_git(
        &s.root,
        &["clone", "-q", s.origin.to_str().unwrap(), "clone"],
    );
    let clone = s.root.join("clone");
    let new = floor_folder(&ctx, &clone, &id, None).unwrap().path;
    assert_ne!(new, old);
    assert_eq!(run_git(&old, &["status", "--porcelain"]), "?? open.txt");
    // It is found again, also once the old one is gone.
    assert_eq!(floor_folder(&ctx, &clone, &id, None).unwrap().path, new);
    fs::remove_dir_all(&old).unwrap();
    assert_eq!(floor_folder(&ctx, &clone, &id, None).unwrap().path, new);
}
