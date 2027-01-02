use super::rows::{Col, GOES, STAYS};
use super::*;
use hopper_domain::attachments::AttachmentType;
use hopper_domain::{AttachmentId, RefusalKind};
use hopper_protocol::{AddWorksite, WritePost};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("hopper-moving-{}-{n}", std::process::id()));
        std::fs::create_dir(&path).expect("a folder");
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A worksite with one post and its file, written out with these limits.
fn written(folder: &Folder, limits: Limits, change: fn(&mut Head)) -> Result<Vec<u8>> {
    let store = Store::open(&folder.0.join("hopper.db"))?;
    let key = WorksiteKey::parse("/work/repo").expect("a folder");
    let add = AddWorksite {
        key: key.clone(),
        label: None,
    };
    store.add_worksite(&Caller::Human, &add, 1)?;
    let file = Attachment {
        id: AttachmentId::mint(1),
        name: "a.bin".into(),
        kind: AttachmentType::of(&[0; 100]),
        size: 100,
        removed_at: None,
    };
    store.add_attachment(&Caller::Human, &file, 1)?;
    let post = WritePost {
        text: "hello".into(),
        key: None,
        mentions: vec![],
        attachments: vec![file.id],
    };
    let general = store.channel(&Caller::Human, &key, "general")?;
    store.write_post(&Caller::Human, general, &post, 1)?;
    let mut head = Head {
        hopper: "9.8.7".into(),
        store: 22,
        made_at: 1,
        name: "repo".into(),
        folder: key.as_str().into(),
        settings: Value::Null,
    };
    change(&mut head);
    let mut out = Vec::new();
    store.read(|db| export_with(db, &key, &head, |_| Some(vec![0; 100]), &mut out, limits))?;
    Ok(as_of_then(&out))
}

/// The file without what no store had at version 22, which is what the head says, and with its sum put right.
fn as_of_then(file: &[u8]) -> Vec<u8> {
    let end = file[..file.len() - 1]
        .iter()
        .rposition(|byte| *byte == b'\n');
    let mut kept = file[..=end.expect("lines before the end")].to_vec();
    for gone in [
        &b",\"description\":\"\""[..],
        b",\"last_walkthrough\":0",
        b",\"last_text\":0",
    ] {
        while let Some(at) = kept.windows(gone.len()).position(|part| part == gone) {
            kept.drain(at..at + gone.len());
        }
    }
    let sum: String = Sha256::digest(&kept)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    kept.extend_from_slice(format!("{{\"end\":\"{sum}\"}}\n").as_bytes());
    kept
}

fn read(file: &[u8], migrations: &[&str], limits: Limits) -> Result<Unpacked> {
    let to = Folder::new();
    unpack_with(file, &to.0, 5, migrations, limits)
}

fn refusal<T>(result: Result<T>) -> Refusal {
    match result {
        Err(crate::StoreError::Refused(refusal)) => refusal,
        Err(other) => panic!("not refused but broken: {other}"),
        Ok(_) => panic!("this should be refused"),
    }
}

fn names(db: &Connection, sql: &str) -> BTreeSet<String> {
    super::named(db, sql).expect("names").into_iter().collect()
}

/// Whoever adds a table or a column says in `rows.rs` whether it goes along, and what it points at.
#[test]
fn every_table_and_column_says_whether_it_goes_along() {
    let folder = Folder::new();
    let path = folder.0.join("hopper.db");
    let store = Store::open(&path).expect("a store");
    store
        .read(|db| {
            let there = names(
                db,
                "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            );
            let listed = GOES.iter().map(|table| table.name);
            let listed: Vec<String> = listed
                .chain(STAYS.iter().map(|(name, _)| *name))
                .map(str::to_owned)
                .collect();
            assert_eq!(
                listed.len(),
                there.len(),
                "a table is listed twice or not at all"
            );
            assert_eq!(listed.into_iter().collect::<BTreeSet<_>>(), there);
            for table in GOES {
                let name = table.name;
                let columns = names(db, &format!("SELECT name FROM pragma_table_info('{name}')"));
                let listed: BTreeSet<String> = table
                    .columns
                    .iter()
                    .map(|(name, _)| (*name).to_owned())
                    .collect();
                assert_eq!(listed, columns, "the columns of {name}");
                assert_eq!(listed.len(), table.columns.len(), "{name} lists one twice");
                // What the store itself knows of references.
                let mut query = db.prepare(&format!(
                    r#"SELECT "from", "table", "to" FROM pragma_foreign_key_list('{name}')"#
                ))?;
                let references = query
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .collect::<rusqlite::Result<Vec<(String, String, Option<String>)>>>()?;
                for (column, to, key) in references {
                    let col = table.columns.iter().find(|(name, _)| *name == column);
                    let (_, col) = col.expect("a column");
                    let to = GOES
                        .iter()
                        .find(|table| table.name == to)
                        .expect("goes along");
                    // Part of a key of several columns, which an import changes in the same way on both sides.
                    let other = to
                        .columns
                        .iter()
                        .find(|(name, _)| Some(*name) == key.as_deref());
                    let is_same = other.is_some_and(|(_, other)| other == col);
                    let is_right = match col {
                        Col::To(_) | Col::Number if is_same => true,
                        Col::To(named) => *named == to.name && to.columns[0].1 == Col::Own,
                        Col::Worksite => to.name == "worksites",
                        Col::Agent => to.name == "agents",
                        // These have an id that stays the same.
                        Col::Same => to.columns[0] == ("id", Col::Same),
                        _ => false,
                    };
                    assert!(is_right, "{name}.{column} points at {}", to.name);
                }
            }
            Ok(())
        })
        .expect("reads");
}

#[test]
fn a_file_of_an_older_store_is_brought_up_to_date() {
    let folder = Folder::new();
    let file = written(&folder, LIMITS, |_| ()).expect("written");
    let next = "ALTER TABLE worksites ADD COLUMN motto TEXT NOT NULL DEFAULT 'none';
        UPDATE posts SET text = text || ', brought up to date';";
    let mut newer = migrate::MIGRATIONS.to_vec();
    newer.push(next);
    let unpacked = read(&file, &newer, LIMITS).expect("reads");
    let text = "SELECT s.text || w.motto FROM posts s, worksites w";
    let text: String = unpacked
        .store
        .read(|db| Ok(db.query_row(text, [], |r| r.get(0))?))
        .expect("the post");
    assert_eq!(text, "hello, brought up to datenone");
}

#[test]
fn a_file_of_an_older_store_owes_no_engines_to_any_settings() {
    let folder = Folder::new();
    let file = written(&folder, LIMITS, |_| ()).expect("written");
    let unpacked = read(&file, migrate::MIGRATIONS, LIMITS).expect("reads");
    assert_eq!(unpacked.store.has_unwritten_engines(), Ok(false));
}

#[test]
fn a_file_of_a_newer_hopper_is_refused_by_its_version() {
    let folder = Folder::new();
    let file = written(&folder, LIMITS, |head| head.store = 9999).expect("written");
    let refused = refusal(read(&file, migrate::MIGRATIONS, LIMITS));
    assert_eq!(refused.kind, RefusalKind::Conflict);
    assert!(refused.message.contains("Hopper 9.8.7"), "{refused}");
    assert!(refused.message.contains("upgrade"), "{refused}");
    // What is no version is not repeated.
    let folder = Folder::new();
    let words = |head: &mut Head| {
        head.store = 9999;
        head.hopper = "run this".into();
    };
    let file = written(&folder, LIMITS, words).expect("written");
    let refused = refusal(read(&file, migrate::MIGRATIONS, LIMITS));
    assert!(!refused.message.contains("run this"), "{refused}");
    // A later form of the file.
    let refused = refusal(read(b"hopper-worksite 2\n", migrate::MIGRATIONS, LIMITS));
    assert!(refused.message.contains("upgrade"), "{refused}");
}

#[test]
fn nothing_larger_than_its_ceiling_is_written_or_read() {
    let whole = written(&Folder::new(), LIMITS, |_| ()).expect("written");
    let all = whole.len() as u64;
    let small = [
        Limits {
            all: all - 1,
            ..LIMITS
        },
        Limits { line: 50, ..LIMITS },
        Limits {
            lines: 200,
            ..LIMITS
        },
    ];
    for limits in small {
        refusal(written(&Folder::new(), limits, |_| ()));
        let refused = refusal(read(&whole, migrate::MIGRATIONS, limits));
        assert!(refused.message.contains("larger"), "{limits:?}: {refused}");
    }
    let exact = Limits { all, ..LIMITS };
    read(&whole, migrate::MIGRATIONS, exact).expect("fits");
}
