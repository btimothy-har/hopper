//! Signing in, and what ends it.

mod common;

use common::*;
use hopper_domain::RefusalKind::Forbidden;
use hopper_domain::sign_in::{CODE_LIFE, SignInCode};
use hopper_domain::{Caller, TokenId};
use hopper_store::{BROWSER_LIFE, LINK_LIFE, NewToken, Store, TokenKind};

fn token(n: u64, secret: &str) -> NewToken<'_> {
    NewToken {
        id: TokenId::mint(n),
        secret,
    }
}

fn kind(store: &Store, secret: &str, now: i64) -> Option<TokenKind> {
    store
        .identify(secret, now)
        .expect("look up")
        .map(|c| c.kind)
}

#[test]
fn a_link_signs_one_browser_in_once() {
    let folder = Folder::new();
    let store = folder.open();
    store.set_key(&token(1, "key"), 0).expect("key");
    store.add_link(&token(2, "link"), 0).expect("link");
    assert_eq!(kind(&store, "link", 1), None, "a link is not a sign-in");
    store
        .use_link("link", &token(3, "browser"), 1)
        .expect("use");
    assert_eq!(kind(&store, "browser", 2), Some(TokenKind::Browser));
    assert_eq!(kind(&store, "browser", 1 + BROWSER_LIFE), None);
    assert_eq!(
        refused(store.use_link("link", &token(4, "again"), 2)),
        Forbidden
    );
    store.add_link(&token(5, "late"), 0).expect("link");
    assert_eq!(
        refused(store.use_link("late", &token(6, "x"), LINK_LIFE)),
        Forbidden
    );
    assert_eq!(refused(store.use_link("key", &token(7, "y"), 2)), Forbidden);

    assert_eq!(store.still_valid(&TokenId::mint(3), 2), Ok(true));
    store.end_token(&TokenId::mint(3), 3).expect("end");
    assert_eq!(kind(&store, "browser", 4), None);
    assert_eq!(store.still_valid(&TokenId::mint(3), 4), Ok(false));
}

fn code(raw: &str) -> SignInCode {
    SignInCode::parse(raw).expect("six digits")
}

/// A store in which `code` was made at 0.
fn with_code(folder: &Folder, digits: &str) -> Store {
    let store = folder.open();
    store.set_key(&token(1, "key"), 0).expect("key");
    let link = token(2, "a-link-nobody-has");
    store.add_code(&link, &code(digits), 0).expect("code");
    store
}

fn guess_wrong(store: &Store, times: u64) {
    for n in 0..times {
        let browser = token(100 + n, "guesser");
        assert_eq!(
            refused(store.use_code(&code("999999"), &browser, 1)),
            Forbidden
        );
    }
    assert_eq!(kind(store, "guesser", 1), None);
}

#[test]
fn a_code_signs_one_browser_in_once_for_as_long_as_a_link_does() {
    let folder = Folder::new();
    let store = with_code(&folder, "012345");
    assert_eq!(
        refused(store.use_link("012345", &token(3, "x"), 1)),
        Forbidden,
        "a code is no link"
    );
    let browser = token(4, "browser");
    store.use_code(&code("012345"), &browser, 1).expect("use");
    assert_eq!(
        kind(&store, "browser", BROWSER_LIFE),
        Some(TokenKind::Browser)
    );
    assert_eq!(kind(&store, "browser", 1 + BROWSER_LIFE), None);

    let again = store.use_code(&code("012345"), &token(5, "again"), 2);
    assert_eq!(refused(again), Forbidden);
    assert_eq!(kind(&store, "again", 2), None);
}

#[test]
fn a_code_works_until_five_minutes_have_passed() {
    assert_eq!(CODE_LIFE, 300_000);
    for (at, works) in [(299_999, true), (300_000, false)] {
        let folder = Folder::new();
        let store = with_code(&folder, "012345");
        let used = store.use_code(&code("012345"), &token(3, "browser"), at);
        assert_eq!(used.is_ok(), works, "at {at}");
    }
}

#[test]
fn the_fifth_wrong_try_ends_a_code_and_no_link() {
    for (wrong, works) in [(4, true), (5, false)] {
        let folder = Folder::new();
        let store = with_code(&folder, "012345");
        store.add_link(&token(3, "link"), 0).expect("link");
        guess_wrong(&store, wrong);
        let used = store.use_code(&code("012345"), &token(4, "browser"), 1);
        assert_eq!(used.is_ok(), works, "after {wrong} wrong tries");
        store.use_link("link", &token(5, "other"), 1).expect("link");
    }
}

#[test]
fn a_new_code_ends_the_last_one_and_has_all_its_tries() {
    let folder = Folder::new();
    let store = with_code(&folder, "012345");
    guess_wrong(&store, 4);
    store
        .add_code(&token(3, "another-link"), &code("678901"), 1)
        .expect("code");
    // The old code counts as a wrong try like any other.
    let old = store.use_code(&code("012345"), &token(4, "old"), 1);
    assert_eq!(refused(old), Forbidden);
    guess_wrong(&store, 3);
    store
        .use_code(&code("678901"), &token(5, "browser"), 1)
        .expect("use");
}

#[test]
fn a_new_key_ends_an_open_code() {
    let folder = Folder::new();
    let store = with_code(&folder, "012345");
    store.set_key(&token(3, "other"), 1).expect("key");
    let used = store.use_code(&code("012345"), &token(4, "browser"), 1);
    assert_eq!(refused(used), Forbidden);
}

#[test]
fn a_new_key_signs_everybody_out_and_the_same_key_nobody() {
    let folder = Folder::new();
    let store = folder.open();
    store.set_key(&token(1, "key"), 0).expect("key");
    store.add_link(&token(2, "link"), 0).expect("link");
    store
        .use_link("link", &token(3, "browser"), 1)
        .expect("use");
    store.set_key(&token(4, "key"), 2).expect("the same");
    assert_eq!(kind(&store, "browser", 2), Some(TokenKind::Browser));
    store.set_key(&token(5, "other"), 3).expect("another");
    assert_eq!(kind(&store, "key", 4), None);
    assert_eq!(kind(&store, "browser", 4), None);
    assert_eq!(kind(&store, "other", 4), Some(TokenKind::Key));
}

#[test]
fn no_secret_is_in_the_file_and_old_ones_are_forgotten() {
    let folder = Folder::new();
    let store = folder.open();
    store
        .set_key(&token(1, "a-very-secret-key"), 0)
        .expect("key");
    store
        .add_link(&token(2, "a-very-secret-link"), 0)
        .expect("link");
    for name in ["hopper.db", "hopper.db-wal"] {
        let bytes = std::fs::read(folder.0.join(name)).expect("read");
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("a-very-secret"), "{name}");
    }
    store.prune_tokens(LINK_LIFE).expect("prune");
    let left: i64 = folder
        .raw()
        .query_row("SELECT COUNT(*) FROM tokens", [], |r| r.get(0))
        .expect("count");
    assert_eq!(left, 1);
    let found = store.identify("a-very-secret-key", 1).expect("look up");
    assert_eq!(found.expect("valid").caller, Caller::Human);
}
