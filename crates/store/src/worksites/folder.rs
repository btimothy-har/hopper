//! Changes the folder of a worksite, which is its key. Decision 132 has the reasons.

use super::{check_exists, find, is_inactive, label_of};
use crate::agents::{AgentRecord, Run, announce};
use crate::{Result, Store, agents, changes, news, stored, unreadable};
use hopper_domain::asked::Wish;
use hopper_domain::deliveries::News;
use hopper_domain::worksite::told_new_folder;
use hopper_domain::{AgentId, Caller, Refusal, WorksiteKey};
use hopper_protocol::{ChangeBody, Person, Worksite};
use rusqlite::{Connection, Transaction, params};
use std::collections::BTreeSet;
use std::path::Path;

/// Every table that names a worksite in its column `worksite`. A test holds this against the store.
const TABLES: &[&str] = &[
    "floors",
    "tickets",
    "labels",
    "conversations",
    "scratchpad_entries",
    "routines",
    "walkthroughs",
    "outbox_texts",
    "changes",
    "former_folders",
];

/// A worksite's new folder, with what the caller found out about it.
#[derive(Debug, Clone)]
pub struct NewFolder<'a> {
    pub worksite: &'a WorksiteKey,
    pub folder: &'a WorksiteKey,
    /// Another name along with it. A blank one is the new folder's own.
    pub label: Option<&'a str>,
    /// Every open agent of the worksite, and what runs of it, as the machine noted it.
    pub open: &'a [(AgentId, Option<String>)],
    /// The main checkout that the repository has now, and those that it had and that are not there any more.
    pub repository: Option<(&'a str, &'a [String])>,
    /// The checkout of the foreman, when it belongs to another repository and stays behind.
    pub left_checkout: Option<&'a str>,
}

fn only_the_person(caller: &Caller) -> Result<()> {
    match caller {
        Caller::Human => Ok(()),
        _ => Err(Refusal::forbidden("only the person changes a worksite's folder").into()),
    }
}

/// Why a folder that is a worksite cannot be the one of another.
pub fn taken_by(other: &Worksite, is_inactive: bool) -> Refusal {
    let what = if is_inactive {
        "inactive worksite"
    } else {
        "worksite"
    };
    Refusal::conflict(format!(
        "that folder is the {what} {} already: choose another folder",
        other.label
    ))
}

fn may_go(db: &Connection, worksite: &WorksiteKey, folder: &WorksiteKey) -> Result<()> {
    check_exists(db, worksite)?;
    if worksite == folder {
        return Err(Refusal::invalid("the worksite is in that folder already").into());
    }
    if let Some(other) = find(db, folder)? {
        return Err(taken_by(&other, is_inactive(db, folder.as_str())?).into());
    }
    Ok(())
}

/// The open agents, as they may be when they are to be started again.
fn all_settled(
    db: &Connection,
    worksite: &WorksiteKey,
    noted: &[(AgentId, Option<String>)],
) -> Result<Vec<AgentRecord>> {
    let open = agents::open_in(db, worksite)?;
    let seen: BTreeSet<&str> = noted.iter().map(|(id, _)| id.as_str()).collect();
    let now: BTreeSet<&str> = open.iter().map(|agent| agent.id.as_str()).collect();
    let is_settled = |agent: &AgentRecord| {
        let runs = noted
            .iter()
            .any(|(id, runs)| *id == agent.id && runs.is_some());
        agent.asked.is_none()
            && match agent.run {
                Run::Running { .. } => runs,
                Run::Preparing | Run::Closed { .. } => false,
                Run::Ended { .. } | Run::Stopped { .. } => !runs,
            }
    };
    if seen != now || !open.iter().all(is_settled) {
        return Err(Refusal::conflict(
            "an agent of this worksite is just being started, stopped or closed: try again shortly",
        )
        .into());
    }
    if noted.iter().any(|(_, runs)| runs.is_some()) && is_inactive(db, worksite.as_str())? {
        return Err(Refusal::conflict(
            "the agents of this inactive worksite are still being stopped: try again shortly",
        )
        .into());
    }
    Ok(open)
}

impl Store {
    /// Refuses what [`Store::change_folder`] would refuse, before anything is done on the machine.
    pub fn check_new_folder(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        folder: &WorksiteKey,
    ) -> Result<()> {
        only_the_person(caller)?;
        self.read(|db| may_go(db, worksite, folder))
    }

    /// Gives a worksite another folder, all of it or nothing. Each agent that runs is to be restarted from then on.
    /// `last` is done when only the commit is left. When that fails, what `last` did is the caller's to undo.
    pub fn change_folder(
        &self,
        caller: &Caller,
        wanted: &NewFolder<'_>,
        last: impl FnOnce() -> Result<()>,
        now: i64,
    ) -> Result<Worksite> {
        only_the_person(caller)?;
        let NewFolder {
            worksite, folder, ..
        } = *wanted;
        let label = wanted.label.map(|label| label_of(Some(label), folder));
        let label = label.transpose()?;
        self.write(|tx| {
            may_go(tx, worksite, folder)?;
            let open = all_settled(tx, worksite, wanted.open)?;
            rename(tx, worksite, folder)?;
            if let Some(label) = &label {
                tx.execute(
                    "UPDATE worksites SET label = ?2 WHERE key = ?1",
                    params![folder.as_str(), label],
                )?;
            }
            if let Some((main, were)) = wanted.repository {
                repository_moved(tx, main, were)?;
            }
            for agent in &open {
                let left = match agent.person {
                    Person::Foreman { .. } => wanted.left_checkout,
                    _ => None,
                };
                let text = told_new_folder(worksite, folder, left);
                news::tell(tx, &agent.id, News::Folder, &text, now)?;
                announce(tx, folder, &agent.id, now)?;
            }
            for (agent, runs) in wanted.open {
                if let Some(runs) = runs {
                    tx.execute(
                        "INSERT INTO asked (agent_id, wish, runs) VALUES (?1, ?2, ?3)",
                        params![agent.as_str(), Wish::Restart.as_str(), runs],
                    )?;
                }
            }
            changes::record(tx, now, folder, &ChangeBody::WorksiteChanged)?;
            let changed = find(tx, folder)?.ok_or_else(|| unreadable("a worksite"))?;
            last()?;
            Ok(changed)
        })
    }

    /// The former folders that `settings.json` may still have entries of.
    pub fn folders_with_settings(&self) -> Result<Vec<WorksiteKey>> {
        self.read(|db| {
            db.prepare_cached(
                "SELECT folder FROM former_folders WHERE has_settings = 1 ORDER BY folder",
            )?
            .query_map([], |r| r.get::<_, String>(0))?
            .map(|folder| stored::worksite_key(&folder?))
            .collect()
        })
    }

    /// Notes that it has none any more.
    pub fn settings_gone(&self, folder: &WorksiteKey) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE former_folders SET has_settings = 0 WHERE folder = ?1",
                [folder.as_str()],
            )?;
            Ok(())
        })
    }
}

fn rename(tx: &Transaction<'_>, old: &WorksiteKey, new: &WorksiteKey) -> Result<()> {
    // Until the last table has the new one, the others name a worksite that is not there.
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
    let both = params![old.as_str(), new.as_str()];
    tx.execute("UPDATE worksites SET key = ?2 WHERE key = ?1", both)?;
    for table in TABLES {
        let sql = format!("UPDATE {table} SET worksite = ?2 WHERE worksite = ?1");
        tx.execute(&sql, both)?;
    }
    tx.execute(
        "INSERT INTO former_folders (folder, worksite) VALUES (?1, ?2)",
        both,
    )?;
    Ok(())
}

/// What Hopper and its agents made in a repository moved with it.
fn repository_moved(tx: &Transaction<'_>, main: &str, were: &[String]) -> Result<()> {
    for old in were.iter().filter(|old| Path::new(old) != Path::new(main)) {
        // What is noted under the new place already is newer.
        tx.execute(
            "UPDATE OR IGNORE leftovers SET repository = ?2 WHERE repository = ?1",
            [old, main],
        )?;
        tx.execute("DELETE FROM leftovers WHERE repository = ?1", [old])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::TABLES;
    use crate::migrate::{MIGRATIONS, migrate_with};
    use rusqlite::Connection;
    use std::collections::BTreeSet;

    /// Whoever adds a table that names a worksite adds it here too, or its rows would stay with the old folder.
    #[test]
    fn every_table_that_names_a_worksite_follows_its_folder() {
        let mut db = Connection::open_in_memory().expect("a store");
        migrate_with(&mut db, MIGRATIONS).expect("migrated");
        let mut query = db
            .prepare(
                r#"SELECT t.name, c.name FROM sqlite_schema t JOIN pragma_table_info(t.name) c
                   WHERE t.type = 'table' AND (c.name = 'worksite' OR c.name IN (
                       SELECT f."from" FROM pragma_foreign_key_list(t.name) f WHERE f."table" = 'worksites'))"#,
            )
            .expect("a query");
        let found: BTreeSet<(String, String)> = query
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .expect("asked")
            .collect::<Result<_, _>>()
            .expect("read");
        let listed = TABLES.iter().map(|name| (*name).to_owned());
        let listed: BTreeSet<_> = listed.map(|name| (name, "worksite".to_owned())).collect();
        assert_eq!(found, listed);
    }
}
