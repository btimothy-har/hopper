//! The foreman's notes.

mod common;

use common::*;
use hopper_domain::Caller::Human;
use hopper_domain::FloorId;
use hopper_domain::RefusalKind::{Conflict, Forbidden, NotFound};
use hopper_store::{EntrySearch, Store, WriteEntry};

fn note(text: &str, standing_rule: bool) -> WriteEntry {
    WriteEntry {
        text: text.into(),
        evidence: Some("said so".into()),
        standing_rule,
        key: None,
    }
}

fn write(store: &Store, floor: u64, text: &str) -> i64 {
    store
        .write_entry(
            &foreman(floor),
            &FloorId::mint(floor),
            &note(text, false),
            5,
        )
        .expect("write")
        .id
}

fn found(store: &Store, floor: u64, search: &EntrySearch) -> Vec<i64> {
    let entries = store
        .search_entries(&foreman(floor), &FloorId::mint(floor), search)
        .expect("search")
        .entries;
    assert!(entries.iter().all(|e| e.evidence.is_none()));
    entries.iter().map(|e| e.id).collect()
}

#[test]
fn floors_in_one_worksite_share_their_notes() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let order = write(&store, 1, "Propose the landing order");
    let retry = write(&store, 2, "Raise the retry limit");
    let [_, _, there] =
        ["one", "two", "Another worksite's order"].map(|text| write(&store, 3, text));
    assert_eq!(
        [order, retry, there],
        [1, 2, 3],
        "each worksite counts its own"
    );
    let everything = EntrySearch::default();
    assert_eq!(found(&store, 1, &everything), [retry, order]);
    assert_eq!(found(&store, 3, &everything), [3, 2, 1]);
    let rough = EntrySearch {
        text: Some("limt".into()),
        ..EntrySearch::default()
    };
    assert_eq!(found(&store, 1, &rough), [retry]);

    let read = store
        .read_entries(&foreman(1), &FloorId::mint(1), &[retry, there, order])
        .expect("read");
    assert_eq!(
        read.entries.iter().map(|e| e.id).collect::<Vec<_>>(),
        [retry, order]
    );
    assert_eq!(read.entries[0].evidence.as_deref(), Some("said so"));
    let all = store.all_entries(&Human, &FloorId::mint(1)).expect("read");
    assert_eq!(
        all.entries.iter().map(|e| e.id).collect::<Vec<_>>(),
        [order, retry]
    );
    assert_eq!(
        refused(store.search_entries(&Human, &FloorId::mint(1), &everything)),
        Forbidden
    );
}

#[test]
fn a_struck_entry_stays_and_makes_room() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let floor = FloorId::mint(1);
    let ids: Vec<i64> = (0..50)
        .map(|n| write(&store, 1, &format!("note {n}")))
        .collect();
    let more = store.write_entry(&foreman(2), &FloorId::mint(2), &note("x", false), 6);
    assert_eq!(refused(more), Conflict);
    let strike = |id| store.strike_entry(&foreman(1), &floor, id, " merged\nin #3 ", 7);
    let struck = strike(ids[0]).expect("strike");
    assert_eq!(
        (struck.struck_at, struck.struck_reason.as_deref()),
        (Some(7), Some("merged in #3"))
    );
    assert_eq!(refused(strike(ids[0])), Conflict);
    assert_eq!(refused(strike(9999)), NotFound);
    store
        .write_entry(&foreman(1), &floor, &note("a rule", true), 8)
        .expect("room again");

    let page = store
        .search_entries(&foreman(1), &floor, &EntrySearch::default())
        .expect("search");
    assert_eq!((page.entries.len(), page.more), (10, 40));
    let rules = EntrySearch {
        standing_rules_only: true,
        ..EntrySearch::default()
    };
    assert_eq!(found(&store, 1, &rules).len(), 1);
    let with_struck = EntrySearch {
        with_struck: true,
        limit: Some(50),
        ..EntrySearch::default()
    };
    let page = store
        .search_entries(&foreman(1), &floor, &with_struck)
        .expect("search");
    assert_eq!((page.entries.len(), page.more), (50, 1));
}

#[test]
fn a_note_that_is_sent_twice_is_written_once() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let keyed = WriteEntry {
        key: Some("k".into()),
        ..note("once", false)
    };
    let write = |floor| store.write_entry(&foreman(floor), &FloorId::mint(floor), &keyed, 5);
    let first = write(1).expect("write");
    assert_eq!(write(1), Ok(first));
    assert_eq!(refused(write(2)), Conflict);
    assert_eq!(found(&store, 1, &EntrySearch::default()).len(), 1);
}

#[test]
fn a_note_gets_the_number_after_the_highest_of_its_worksite() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    assert_eq!([write(&store, 1, "a"), write(&store, 1, "b")], [1, 2]);
    assert_eq!(write(&store, 3, "another worksite's"), 1);
    // A struck one keeps its number.
    let strike = store.strike_entry(&foreman(1), &FloorId::mint(1), 2, "done", 6);
    strike.expect("strike");
    assert_eq!([write(&store, 2, "c"), write(&store, 3, "d")], [3, 2]);
    let twice =
        "INSERT INTO scratchpad_entries (worksite, number, floor_id, text, standing_rule, at)
                 SELECT worksite, number, floor_id, text, 0, 1 FROM scratchpad_entries";
    let refused = folder
        .raw()
        .execute(twice, [])
        .expect_err("the same number");
    assert!(refused.to_string().contains("UNIQUE"), "{refused}");
}
