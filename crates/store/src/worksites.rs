mod folder;

pub use folder::{NewFolder, taken_by};

use crate::{Result, Store, changes, conversations, stored, unreadable};
use hopper_domain::conversations::GENERAL;
use hopper_domain::{AgentId, Caller, Refusal, WorksiteKey, printable_line};
use hopper_protocol::{AddWorksite, ChangeBody, Worksite};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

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

/// The folders of the inactive worksites, for a query to leave out.
pub(crate) const INACTIVE: &str = "(SELECT key FROM worksites WHERE inactive_at IS NOT NULL)";

pub(crate) fn is_inactive(db: &Connection, key: &str) -> Result<bool> {
    Ok(db
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM worksites WHERE key = ?1 AND inactive_at IS NOT NULL)",
        )?
        .query_row([key], |r| r.get(0))?)
}

/// Asked by all that would start an agent or cost a model run.
pub(crate) fn check_active(db: &Connection, key: &str) -> Result<()> {
    Ok(hopper_domain::check_active(is_inactive(db, key)?)?)
}

/// The same for the worksite that an agent works in.
pub(crate) fn of_agent(db: &Connection, agent: &AgentId) -> Result<String> {
    Ok(db
        .prepare_cached(
            "SELECT d.worksite FROM agents a JOIN floors d ON d.id = a.floor_id WHERE a.id = ?1",
        )?
        .query_row([agent.as_str()], |r| r.get(0))?)
}

/// Marks the open agents of inactive worksites that no program runs for as stopped by the person, so that nothing starts
/// them, also not once their worksite is active again. One with a program is stopped by the server.
fn rest(tx: &Transaction<'_>, key: &WorksiteKey, now: i64) -> Result<()> {
    let idle = "SELECT a.id FROM agents a JOIN floors d ON d.id = a.floor_id LEFT JOIN jobs b ON b.id = a.job_id
         WHERE d.worksite = ?1 AND d.ended_at IS NULL AND b.closed_at IS NULL
           AND NOT EXISTS (SELECT 1 FROM sessions s WHERE s.agent_id = a.id AND s.ended_at IS NULL)";
    tx.execute(
        &format!("DELETE FROM asked WHERE wish <> 'close' AND agent_id IN ({idle})"),
        [key.as_str()],
    )?;
    tx.execute(
        &format!(
            "UPDATE agents SET stopped_at = ?2, ended_why = NULL, ended_at = NULL
             WHERE stopped_at IS NULL AND id IN ({idle}) AND id NOT IN (SELECT agent_id FROM asked)"
        ),
        params![key.as_str(), now],
    )?;
    Ok(())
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

fn list(db: &Connection, inactive: bool) -> Result<Vec<Worksite>> {
    db.prepare_cached(&format!(
        "{WORKSITE} WHERE (p.inactive_at IS NOT NULL) = ?1 ORDER BY p.label COLLATE NOCASE, p.key"
    ))?
    .query_map([inactive], row)?
    .map(|r| worksite(db, r?))
    .collect()
}

impl Store {
    /// The active ones.
    pub fn worksites(&self) -> Result<Vec<Worksite>> {
        self.read(|db| list(db, false))
    }

    pub fn inactive_worksites(&self) -> Result<Vec<Worksite>> {
        self.read(|db| list(db, true))
    }

    /// Makes a worksite inactive, or active again. Nothing of it goes away. Its agents that have a program are still to
    /// be stopped.
    pub fn set_worksite_active(
        &self,
        caller: &Caller,
        key: &WorksiteKey,
        active: bool,
        now: i64,
    ) -> Result<()> {
        if *caller != Caller::Human {
            return Err(
                Refusal::forbidden("only the person makes a worksite active or inactive").into(),
            );
        }
        self.write(|tx| {
            check_exists(tx, key)?;
            if is_inactive(tx, key.as_str())? != active {
                return Ok(());
            }
            tx.execute(
                "UPDATE worksites SET inactive_at = ?2 WHERE key = ?1",
                params![key.as_str(), (!active).then_some(now)],
            )?;
            if !active {
                rest(tx, key, now)?;
            }
            changes::record(tx, now, key, &ChangeBody::WorksiteChanged)
        })
    }

    /// Adds a worksite with its general channel. Adding it again answers with the worksite as it is.
    pub fn add_worksite(
        &self,
        caller: &Caller,
        wanted: &AddWorksite,
        now: i64,
    ) -> Result<Worksite> {
        self.add_worksite_then(caller, wanted, now, || Ok(()))
    }

    /// The same, doing `last` right before a new worksite is committed. Where that fails, nothing is added.
    pub fn add_worksite_then(
        &self,
        caller: &Caller,
        wanted: &AddWorksite,
        now: i64,
        last: impl FnOnce() -> Result<()>,
    ) -> Result<Worksite> {
        if *caller != Caller::Human {
            return Err(Refusal::forbidden("only the person may add a worksite").into());
        }
        let label = label_of(wanted.label.as_deref(), &wanted.key)?;
        self.write(|tx| {
            if let Some(worksite) = find(tx, &wanted.key)? {
                check_active(tx, wanted.key.as_str())?;
                return Ok(worksite);
            }
            tx.execute(
                "INSERT INTO worksites (key, label, added_at, identity)
                 VALUES (?1, ?2, ?3, lower(hex(randomblob(16))))",
                params![wanted.key.as_str(), label, now],
            )?;
            conversations::open_channel(tx, &wanted.key, GENERAL, "", now)?;
            changes::record(tx, now, &wanted.key, &ChangeBody::WorksiteAdded)?;
            let added = find(tx, &wanted.key)?.ok_or_else(|| unreadable("a worksite"))?;
            last()?;
            Ok(added)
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
