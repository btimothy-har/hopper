mod folder;

pub use folder::NewFolder;

use crate::{Result, Store, changes, conversations, stored, unreadable};
use hopper_domain::conversations::GENERAL;
use hopper_domain::{Caller, Refusal, WorksiteKey, printable_line};
use hopper_protocol::{AddWorksite, ChangeBody, Worksite};
use rusqlite::{Connection, OptionalExtension, Row, params};

const WORKSITE: &str = "SELECT p.key, p.label FROM worksites p";

pub(crate) const MAX_LABEL: usize = 60;

fn row(r: &Row<'_>) -> rusqlite::Result<(String, String)> {
    Ok((r.get(0)?, r.get(1)?))
}

fn worksite(db: &Connection, (key, label): (String, String)) -> Result<Worksite> {
    let former = db
        .prepare_cached("SELECT folder FROM former_folders WHERE worksite = ?1 ORDER BY folder")?
        .query_map([&key], |r| r.get::<_, String>(0))?
        .map(|folder| stored::worksite_key(&folder?))
        .collect::<Result<_>>()?;
    Ok(Worksite {
        key: stored::worksite_key(&key)?,
        label,
        former,
    })
}

/// What a worksite is called on screen: what the person typed, or else the folder's own name.
fn label_of(wanted: Option<&str>, key: &WorksiteKey) -> Result<String> {
    let label = match wanted.map(str::trim) {
        None | Some("") => printable_line(key.folder_name()),
        Some(label) => printable_line(label),
    };
    if label.chars().count() > MAX_LABEL {
        return Err(Refusal::invalid(format!(
            "a worksite's name is at most {MAX_LABEL} characters"
        ))
        .into());
    }
    Ok(label)
}

pub(crate) fn find(db: &Connection, key: &WorksiteKey) -> Result<Option<Worksite>> {
    db.prepare_cached(&format!("{WORKSITE} WHERE p.key = ?1"))?
        .query_row([key.as_str()], row)
        .optional()?
        .map(|found| worksite(db, found))
        .transpose()
}

/// Refuses a worksite nobody has added.
pub(crate) fn check_exists(db: &Connection, key: &WorksiteKey) -> Result<()> {
    let known: bool = db
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM worksites WHERE key = ?1)")?
        .query_row([key.as_str()], |r| r.get(0))?;
    if !known {
        return Err(Refusal::not_found("there is no such worksite: add it first").into());
    }
    Ok(())
}

impl Store {
    pub fn worksites(&self) -> Result<Vec<Worksite>> {
        self.read(|db| {
            db.prepare_cached(&format!(
                "{WORKSITE} ORDER BY p.label COLLATE NOCASE, p.key"
            ))?
            .query_map([], row)?
            .map(|r| worksite(db, r?))
            .collect()
        })
    }

    /// Adds a worksite with its general channel. Adding it again answers with the worksite as it is.
    pub fn add_worksite(
        &self,
        caller: &Caller,
        wanted: &AddWorksite,
        now: i64,
    ) -> Result<Worksite> {
        if *caller != Caller::Human {
            return Err(Refusal::forbidden("only the person may add a worksite").into());
        }
        let label = label_of(wanted.label.as_deref(), &wanted.key)?;
        self.write(|tx| {
            if let Some(worksite) = find(tx, &wanted.key)? {
                return Ok(worksite);
            }
            tx.execute(
                "INSERT INTO worksites (key, label, added_at, identity)
                 VALUES (?1, ?2, ?3, lower(hex(randomblob(16))))",
                params![wanted.key.as_str(), label, now],
            )?;
            conversations::open_channel(tx, &wanted.key, GENERAL, now)?;
            changes::record(tx, now, &wanted.key, &ChangeBody::WorksiteAdded)?;
            find(tx, &wanted.key)?.ok_or_else(|| unreadable("a worksite"))
        })
    }

    /// Changes what a worksite is called on screen. An empty name is the folder's own.
    pub fn rename_worksite(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        label: &str,
        now: i64,
    ) -> Result<Worksite> {
        if *caller != Caller::Human {
            return Err(Refusal::forbidden("only the person renames a worksite").into());
        }
        let label = label_of(Some(label), worksite)?;
        self.write(|tx| {
            check_exists(tx, worksite)?;
            let is_new = tx.execute(
                "UPDATE worksites SET label = ?2 WHERE key = ?1 AND label <> ?2",
                params![worksite.as_str(), label],
            )?;
            if is_new > 0 {
                changes::record(tx, now, worksite, &ChangeBody::WorksiteChanged)?;
            }
            find(tx, worksite)?.ok_or_else(|| unreadable("a worksite"))
        })
    }
}
