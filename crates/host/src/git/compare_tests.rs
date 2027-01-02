use super::*;
use crate::git::changes;
use crate::git::test_support::{SandboxRunner, commit_file, run_git as git};
use crate::test_folder::Folder;
use std::collections::BTreeSet;

/// A repository with one commit on main.
struct Repository(Folder);

fn id(raw: &str) -> CommitId {
    CommitId::parse(raw).expect("an id")
}

impl Repository {
    fn new(name: &str) -> Self {
        let folder = Folder::new(name);
        git(&folder.0, &["init", "-q", "-b", "main"]);
        let it = Self(folder);
        it.commit("a.txt", "one\n");
        it
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.0.0, args).trim().to_owned()
    }

    fn commit(&self, file: &str, text: &str) -> String {
        commit_file(&self.0.0, file, text);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Two commits on a branch of their own, and then one of somebody else on main.
    fn branch(&self) -> [String; 3] {
        self.git(&["switch", "-q", "-c", "work"]);
        let first = self.commit("work.txt", "1\n");
        let last = self.commit("a.txt", "one\ntwo\n");
        self.git(&["switch", "-q", "main"]);
        let other = self.commit("other.txt", "other\n");
        [first, last, other]
    }

    fn ends(&self, from: Option<&str>, to: &str) -> Ends {
        let from = from.map(id);
        let found = ends(&self.0.0, from.as_ref(), &id(to), &SandboxRunner);
        found.expect("git works").expect("it is taken")
    }

    fn refused(&self, from: Option<&str>, to: &str) -> String {
        let from = from.map(id);
        let found = ends(&self.0.0, from.as_ref(), &id(to), &SandboxRunner);
        found.expect("git works").expect_err("refused").to_string()
    }

    /// The files that changed between the ends.
    fn files(&self, ends: &Ends) -> Vec<String> {
        let all = changes(
            &self.0.0,
            (&ends.base, &ends.to),
            &BTreeSet::new(),
            &SandboxRunner,
        );
        let all = all.expect("a diff").into_iter();
        all.map(|file| file.path).collect()
    }
}

#[test]
fn a_change_is_found_however_it_was_merged() {
    let squash = Repository::new("squash");
    squash.branch();
    squash.git(&["merge", "-q", "--squash", "work"]);
    squash.git(&["commit", "-q", "-m", "all of it"]);
    squash.git(&["branch", "-D", "work"]);
    let to = squash.git(&["rev-parse", "HEAD"]);
    squash.commit("later.txt", "later\n");
    let ends = squash.ends(None, &to);
    assert_eq!(squash.files(&ends), ["a.txt", "work.txt"]);
    assert_eq!((ends.to, ends.commits), (to, 1));

    let merged = Repository::new("merged");
    let [.., other] = merged.branch();
    merged.git(&["merge", "-q", "--no-ff", "-m", "merge", "work"]);
    let to = merged.git(&["rev-parse", "HEAD"]);
    let ends = merged.ends(None, &to[..10]);
    assert_eq!(merged.files(&ends), ["a.txt", "work.txt"]);
    assert_eq!((ends.from, ends.to, ends.commits), (Some(other), to, 3));

    let forward = Repository::new("forward");
    let before = forward.git(&["rev-parse", "HEAD"]);
    forward.commit("work.txt", "1\n");
    let to = forward.commit("a.txt", "one\ntwo\n");
    let ends = forward.ends(Some(&before), &to);
    assert_eq!(forward.files(&ends), ["a.txt", "work.txt"]);
    assert_eq!((&ends.from, ends.commits), (&Some(before), 2));
    // With its end alone it is the last commit, and the number says so.
    let last = forward.ends(None, &to);
    assert_eq!(
        (forward.files(&last), last.commits),
        (vec!["a.txt".into()], 1)
    );
}

#[test]
fn a_series_is_what_lies_between_its_ends() {
    let it = Repository::new("series");
    let before = it.commit("before.txt", "x\n");
    it.commit("one.txt", "x\n");
    let to = it.commit("two.txt", "x\n");
    it.commit("after.txt", "x\n");
    let ends = it.ends(Some(&before), &to);
    assert_eq!(
        (it.files(&ends), ends.commits),
        (vec!["one.txt".into(), "two.txt".into()], 2)
    );
    let titles: Vec<&str> = ends
        .newest
        .iter()
        .map(|(_, title)| title.as_str())
        .collect();
    assert_eq!(titles, ["change two.txt", "change one.txt"]);
    assert_eq!(ends.newest[0].0, to);
}

/// Nobody has it checked out, and main was merged into it.
#[test]
fn of_a_branch_only_its_own_work_counts() {
    let it = Repository::new("open");
    let [.., other] = it.branch();
    it.git(&["switch", "-q", "work"]);
    it.git(&["merge", "-q", "-m", "catch up", "main"]);
    let to = it.git(&["rev-parse", "HEAD"]);
    it.git(&["switch", "-q", "main"]);
    let tip = it.commit("newer.txt", "x\n");
    let ends = it.ends(Some(&tip), &to);
    assert_eq!(it.files(&ends), ["a.txt", "work.txt"]);
    assert_eq!(ends.from, Some(other));
}

#[test]
fn a_change_may_be_none_or_begin_with_the_first_commit() {
    let it = Repository::new("ends");
    let first = it.git(&["rev-parse", "HEAD"]);
    let none = it.ends(Some(&first), &first);
    assert_eq!((it.files(&none), none.commits), (vec![], 0));
    assert_eq!(none.from, Some(none.to));
    let all = it.ends(None, &first);
    assert_eq!(
        (it.files(&all), all.commits, all.from),
        (vec!["a.txt".into()], 1, None)
    );
}

#[test]
fn what_names_no_commit_here_is_refused() {
    let it = Repository::new("refused");
    let head = it.git(&["rev-parse", "HEAD"]);
    let gone = "0123456789012345678901234567890123456789";
    for (from, to, which) in [(None, gone, "`to`"), (Some(gone), head.as_str(), "`from`")] {
        let why = it.refused(from, to);
        assert!(
            why.contains(which) && why.contains("names no commit"),
            "{why}"
        );
        assert!(!why.contains(gone), "{why}");
    }
    // A file's content has an id too.
    let file = it.git(&["rev-parse", "HEAD:a.txt"]);
    assert!(it.refused(None, &file).contains("names no commit"));
    // A branch that is called like an id is no way to name its commit.
    let named = if head.starts_with("abcd") {
        "dcba"
    } else {
        "abcd"
    };
    it.git(&["branch", named]);
    assert!(it.refused(None, named).contains("names no commit"));

    // Two commits whose ids are known to begin alike.
    for n in ["228", "371"] {
        let who = "t <t@t> 0 +0000";
        let empty = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
        let commit = format!("tree {empty}\nauthor {who}\ncommitter {who}\n\n{n}\n");
        std::fs::write(it.0.0.join("commit"), commit).expect("write");
        let made = it.git(&["hash-object", "-t", "commit", "-w", "commit"]);
        assert!(made.starts_with("2eab"), "{made}");
    }
    let why = it.refused(None, "2eab");
    assert!(why.contains("give more of its digits"), "{why}");

    // Without a history in common there is nothing to compare.
    let alone = it.git(&["commit-tree", "HEAD^{tree}", "-m", "alone"]);
    assert!(
        it.refused(Some(&head), &alone)
            .contains("no history in common")
    );

    let nowhere = Folder::new("nowhere");
    assert!(ends(&nowhere.0, None, &id(&head), &SandboxRunner).is_err());
}

/// A change of one file by the commit at its end, as it is read: what it is compared with and its lines.
fn read(repo: &Repository, to: &str) -> (Option<String>, u32, Vec<String>) {
    let ends = repo.ends(None, to);
    let (base, to) = (ends.base.as_str(), ends.to.as_str());
    let found = changes(&repo.0.0, (base, to), &BTreeSet::new(), &SandboxRunner);
    let parts = found
        .expect("a diff")
        .into_iter()
        .flat_map(|file| file.parts);
    let lines = parts.flat_map(|part| part.lines).collect();
    (ends.from, ends.commits, lines)
}

#[test]
fn a_grafts_file_does_not_change_what_a_commit_is_compared_with() {
    let repo = Repository::new("grafts");
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.commit("a.txt", "one\ntwo\n");
    let to = repo.commit("a.txt", "one\ntwo\nthree\n");
    let expected = read(&repo, &to);
    std::fs::write(repo.0.0.join(".git/info/grafts"), format!("{to} {first}\n")).expect("write");
    assert_eq!(read(&repo, &to), expected);
}

#[test]
fn a_commit_graph_that_names_another_tree_is_not_believed() {
    let repo = Repository::new("graph");
    let other = repo.git(&["rev-parse", "HEAD^{tree}"]);
    let to = repo.commit("a.txt", "one\ntwo\n");
    let real = repo.git(&["rev-parse", "HEAD^{tree}"]);
    let expected = read(&repo, &to);
    repo.git(&["commit-graph", "write", "--reachable"]);

    let path = repo.0.0.join(".git/objects/info/commit-graph");
    let mut graph = std::fs::read(&path).expect("read");
    let bytes = |id: &str| -> Vec<u8> {
        let pairs = (0..id.len()).step_by(2);
        pairs
            .map(|at| u8::from_str_radix(&id[at..at + 2], 16).expect("hex"))
            .collect()
    };
    let (real, other) = (bytes(&real), bytes(&other));
    let at = graph.windows(real.len()).rposition(|part| part == real);
    let at = at.expect("the tree of the commit");
    graph[at..at + other.len()].copy_from_slice(&other);
    std::fs::remove_file(&path).expect("remove");
    std::fs::write(&path, graph).expect("write");

    assert_eq!(read(&repo, &to), expected);
}

#[test]
fn the_settings_of_a_repository_do_not_move_which_lines_are_marked() {
    let repo = Repository::new("algorithm");
    repo.commit("a.txt", "y\nx\nz\n");
    let to = repo.commit("a.txt", "x\nx\ny\n");
    let expected = read(&repo, &to);
    repo.git(&["config", "diff.algorithm", "patience"]);
    assert_eq!(read(&repo, &to), expected);
}

#[test]
fn a_rename_limit_of_a_repository_does_not_make_a_moved_file_new() {
    let repo = Repository::new("renames");
    let lines = |name: &str| {
        (1..=8)
            .map(|at| format!("{name} {at}\n"))
            .collect::<String>()
    };
    repo.commit("b.txt", &lines("b"));
    repo.commit("c.txt", &lines("c"));
    for (old, new) in [("b.txt", "d.txt"), ("c.txt", "e.txt")] {
        repo.git(&["mv", old, new]);
        let text = std::fs::read_to_string(repo.0.0.join(new)).expect("read");
        std::fs::write(repo.0.0.join(new), text + "more\n").expect("write");
    }
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "moved"]);
    let to = repo.git(&["rev-parse", "HEAD"]);
    let expected = read(&repo, &to);
    assert_eq!(expected.2.len(), 18, "{expected:?}");
    repo.git(&["config", "diff.renameLimit", "1"]);
    assert_eq!(read(&repo, &to), expected);
}

#[test]
fn a_multi_pack_index_that_gives_another_object_is_not_believed() {
    let repo = Repository::new("midx");
    repo.commit("b.txt", "forged\n");
    let other = repo.git(&["rev-parse", "HEAD:b.txt"]);
    let to = repo.commit("a.txt", "one\ntwo\n");
    let real = repo.git(&["rev-parse", "HEAD:a.txt"]);
    let expected = read(&repo, &to);
    repo.git(&["repack", "-q", "-a", "-d"]);
    repo.git(&["multi-pack-index", "write"]);

    let path = repo.0.0.join(".git/objects/pack/multi-pack-index");
    let mut index = std::fs::read(&path).expect("read");
    let number = |bytes: &[u8]| {
        bytes
            .iter()
            .fold(0, |all, byte| all << 8 | usize::from(*byte))
    };
    // A header of 12 bytes, whose seventh says how many chunks there are, then the name and the start of each.
    let chunks: Vec<(Vec<u8>, usize)> = index[12..]
        .chunks(12)
        .take(usize::from(index[6]))
        .map(|chunk| (chunk[..4].to_vec(), number(&chunk[4..])))
        .collect();
    let chunk = |name: &[u8]| {
        let found = chunks.iter().find(|(id, _)| id == name);
        found.expect("the chunk").1
    };
    let (ids, offsets) = (chunk(b"OIDL"), chunk(b"OOFF"));
    // The ids are in order, and each has 8 bytes that say where its object is.
    let place = |id: &str| {
        let mut all = index[ids..].chunks(20);
        let at = all.position(|bytes| {
            let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
            hex == id
        });
        offsets + 8 * at.expect("the object")
    };
    let (real, other) = (place(&real), place(&other));
    index.copy_within(other..other + 8, real);
    std::fs::remove_file(&path).expect("remove");
    std::fs::write(&path, index).expect("write");

    assert_eq!(read(&repo, &to), expected);
}
