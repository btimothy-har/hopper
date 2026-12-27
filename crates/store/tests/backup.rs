//! Copies, and putting one back.

mod common;

use common::*;
use hopper_domain::{Caller, TokenId};
use hopper_protocol::ChangeBody;
use hopper_store::{NewToken, Store, TicketFilter, restore};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const LATER: i64 = 1_800_000_000_000;

fn titles(store: &Store) -> Vec<String> {
    let found = store
        .tickets(&Caller::Human, &TicketFilter::default())
        .expect("list");
    found.tickets.into_iter().map(|t| t.title).collect()
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("exists")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn a_restored_copy_is_the_old_board_and_every_client_reads_again() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    file(&store, "before");
    let secret = NewToken {
        id: TokenId::mint(1),
        secret: "key",
    };
    store.set_key(&secret, 1).expect("key");
    let copy = folder.0.join("copy.db");
    store.back_up(&copy).expect("back up");
    assert_eq!(mode(&copy), 0o600);
    let old_cursor = store.changes_after(None).expect("start").cursor;
    file(&store, "after");
    let new_cursor = store.changes_after(None).expect("start").cursor;
    drop(store);

    let done = restore(&copy, &folder.db(), LATER).expect("restore");
    assert_eq!(mode(&folder.db()), 0o600);
    let store = folder.open();
    assert_eq!(titles(&store), ["before"]);
    for cursor in [0, old_cursor, new_cursor] {
        assert!(
            store.changes_after(Some(cursor)).expect("read").resync,
            "{cursor}"
        );
    }
    let start = store.changes_after(None).expect("start").cursor;
    file(&store, "next");
    let feed = store.changes_after(Some(start)).expect("read");
    assert!(!feed.resync && matches!(feed.changes[0].body, ChangeBody::TicketFiled { .. }));
    assert_eq!(
        store.identify("key", LATER),
        Ok(None),
        "signs everybody out"
    );

    // The store that was replaced is still whole.
    let replaced = Store::open(&done.replaced.expect("kept")).expect("open");
    assert_eq!(titles(&replaced), ["before", "after"]);
}

#[test]
fn a_store_that_cannot_be_read_can_be_replaced() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    file(&store, "kept");
    let copy = folder.0.join("copy.db");
    store.back_up(&copy).expect("back up");
    drop(store);
    std::fs::write(
        folder.db(),
        b"not a database, and long enough to be taken for one",
    )
    .expect("spoil");
    assert!(Store::open(&folder.db()).is_err());
    restore(&copy, &folder.db(), LATER).expect("restore");
    assert_eq!(titles(&folder.open()), ["kept"]);

    // Also when it is gone.
    std::fs::remove_file(folder.db()).expect("remove");
    assert_eq!(
        restore(&copy, &folder.db(), LATER)
            .expect("restore")
            .replaced,
        None
    );
    assert_eq!(titles(&folder.open()), ["kept"]);
}

#[test]
fn a_bad_copy_leaves_the_store_as_it_was() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    file(&store, "mine");
    drop(store);
    let bad = folder.0.join("bad.db");
    std::fs::write(&bad, b"nothing like a database, but long enough to look at").expect("write");
    let empty = folder.0.join("empty.db");
    std::fs::write(&empty, b"").expect("write");
    let foreign = folder.0.join("foreign.db");
    rusqlite::Connection::open(&foreign)
        .and_then(|db| db.execute_batch("CREATE TABLE x (y)"))
        .expect("another database");
    let missing = folder.0.join("missing.db");
    let before = std::fs::read(folder.db()).expect("read");
    for from in [&bad, &empty, &foreign, &missing] {
        assert!(
            restore(from, &folder.db(), LATER).is_err(),
            "{}",
            from.display()
        );
    }
    assert_eq!(std::fs::read(folder.db()).expect("read"), before);
    assert!(!missing.exists());
    assert_eq!(titles(&folder.open()), ["mine"]);
    let left = std::fs::read_dir(&folder.0).expect("list").flatten();
    let stray: Vec<_> = left
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".restore") || n.contains(".replaced"))
        .collect();
    assert_eq!(stray, Vec::<String>::new());
}
