//! A worksite on its way to another store: written out as one file, and taken in at another folder. Decision 129 has
//! the reasons.

mod check;
mod file;
mod rows;

use crate::tickets::{release_held, withdraw_all};
use crate::{Result, Store, changes, migrate, outbox, stored, unreadable, worksites};
use file::{Line, Reader, Writer};
use hopper_domain::conversations::GENERAL;
use hopper_domain::outbox::Unsure;
use hopper_domain::{Caller, Refusal, WorksiteKey};
use hopper_protocol::{Attachment, ChangeBody, Worksite};
use rows::Ids;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The largest file of a worksite, in bytes.
pub const MAX_MOVED: u64 = 2 * 1024 * 1024 * 1024;

/// The first store that could write such a file.
const FIRST: u32 = 22;
/// Said on an agent's page of what the import closed.
const CLOSED: &str = "It was closed when this worksite came from another machine.";

/// How large the parts of a file may be, in bytes.
#[derive(Debug, Clone, Copy)]
struct Limits {
    all: u64,
    line: u64,
    lines: u64,
}

const LIMITS: Limits = Limits {
    all: MAX_MOVED,
    line: 16 * 1024 * 1024,
    lines: 512 * 1024 * 1024,
};

/// What a file says of itself, before anything else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Head {
    /// The version of the Hopper that wrote it.
    pub hopper: String,
    /// The version of its store.
    store: u32,
    pub made_at: i64,
    pub name: String,
    /// Where the worksite was. It is only shown.
    pub folder: String,
    /// What was set for the worksite. The server alone knows what is in it.
    pub settings: Value,
}

/// What is in a file, as the person is told before they say yes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    pub channels: u32,
    pub tickets: u32,
    pub posts: u32,
    pub notes: u32,
    pub routines: u32,
    /// The names of the Jobs that were open when it was written.
    pub open_jobs: Vec<String>,
}

/// A worksite out of a file, checked and in a store of its own, with every agent closed.
pub struct Unpacked {
    store: Store,
    worksite: WorksiteKey,
    files: PathBuf,
    pub head: Head,
    pub contents: Contents,
}

impl Unpacked {
    /// The files of its posts that are there, and where the bytes of each are.
    pub fn files(&self) -> Result<Vec<(Attachment, PathBuf)>> {
        let files = self.store.read(check::files)?;
        let there = files.into_iter().filter(|file| file.removed_at.is_none());
        let at = |file: Attachment| {
            let path = self.files.join(file.id.as_str());
            (file, path)
        };
        Ok(there.map(at).collect())
    }
}

fn only_the_person(caller: &Caller) -> Result<()> {
    match caller {
        Caller::Human => Ok(()),
        _ => Err(Refusal::forbidden("only the person moves a worksite").into()),
    }
}

/// The file is not one that an export wrote like this.
fn damaged() -> crate::StoreError {
    Refusal::invalid("this file was damaged or changed: export the worksite again").into()
}

/// Something of the worksite breaks a rule, and does so in every file of it. `what` says which thing it is, and never
/// has anybody's text in it. The export and the import both say this, so it fits on either machine.
fn not_ours(what: &str) -> crate::StoreError {
    Refusal::invalid(format!(
        "{what} is not as Hopper would have written it: put that right in the Hopper that has this worksite, and then \
         export it again"
    ))
    .into()
}

/// The store would not have a row out of a file, unless it was the machine that failed.
fn not_taken(error: rusqlite::Error, what: &str) -> crate::StoreError {
    use rusqlite::ErrorCode::{CannotOpen, DiskFull, OutOfMemory, ReadOnly, SystemIoFailure};
    match error.sqlite_error_code() {
        Some(CannotOpen | DiskFull | OutOfMemory | ReadOnly | SystemIoFailure) => error.into(),
        _ => not_ours(what),
    }
}

impl Store {
    /// Writes a worksite to `out`, as it is at this moment. Others may write meanwhile. `bytes` gives the content of a
    /// file, or nothing when it was cleared away.
    pub fn export(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        (hopper, settings): (&str, Value),
        bytes: impl FnMut(&Attachment) -> Option<Vec<u8>>,
        out: impl Write,
        now: i64,
    ) -> Result<()> {
        only_the_person(caller)?;
        // A connection of its own, or everything would wait for a large worksite.
        let mut db = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        db.busy_timeout(Duration::from_secs(5))?;
        let tx = db.transaction()?;
        let found = worksites::find(&tx, worksite)?
            .ok_or_else(|| Refusal::not_found("there is no such worksite"))?;
        let head = Head {
            hopper: hopper.to_owned(),
            store: migrate::schema_of(&tx)?,
            made_at: now,
            name: found.label,
            folder: worksite.as_str().to_owned(),
            settings,
        };
        export_with(&tx, worksite, &head, bytes, out, LIMITS)
    }

    /// Reads a whole file into a store of its own in `folder`, which has to be empty and is the caller's to remove.
    /// Nothing in the file is believed: what comes back has been through every check there is.
    pub fn unpack(from: impl BufRead, folder: &Path, now: i64) -> Result<Unpacked> {
        unpack_with(from, folder, now, migrate::MIGRATIONS, LIMITS)
    }

    /// Takes a worksite in at `key`, all of it or nothing. `last` is done when only the commit is left, and undoes the
    /// rest when it fails. When the commit itself fails, what `last` did is the caller's to undo.
    pub fn take_in(
        &self,
        caller: &Caller,
        unpacked: &Unpacked,
        key: &WorksiteKey,
        last: impl FnOnce() -> Result<()>,
        now: i64,
    ) -> Result<Worksite> {
        only_the_person(caller)?;
        unpacked.store.read(|from| {
            self.write(|tx| {
                make_room(tx, key)?;
                check_is_new(from, tx)?;
                let base = rows::newest(tx)?;
                rows::each(from, &unpacked.worksite, |table, row| {
                    Ok(rows::insert(tx, table, row, key, &base, now)?)
                })?;
                changes::record(tx, now, key, &ChangeBody::WorksiteAdded)?;
                let added = worksites::find(tx, key)?.ok_or_else(|| unreadable("a worksite"))?;
                last()?;
                Ok(added)
            })
        })
    }

    /// Refuses what [`Store::take_in`] would refuse, so that nothing is written for it.
    pub fn check_can_take_in(&self, unpacked: &Unpacked, key: &WorksiteKey) -> Result<()> {
        unpacked.store.read(|from| {
            self.read(|db| {
                is_free(db, key)?;
                check_is_new(from, db)
            })
        })
    }
}

fn export_with(
    db: &Connection,
    worksite: &WorksiteKey,
    head: &Head,
    mut bytes: impl FnMut(&Attachment) -> Option<Vec<u8>>,
    out: impl Write,
    limits: Limits,
) -> Result<()> {
    let mut out = Writer::new(out, limits);
    out.head(head)?;
    rows::each(db, worksite, |table, mut row| {
        let content = rows::take_bytes(&mut row);
        let lead = table.lead_of(&row);
        let called = || table.name(db, lead, Ids::OfTheFile);
        let row = rows::to_json(row).ok_or_else(|| not_ours(&called()))?;
        let table = table.name.to_owned();
        out.line(&Line::Row { table, row }, called)?;
        content.map_or(Ok(()), |content| out.bytes(&content))
    })?;
    // `rows::each` has just listed the posts that are of the worksite.
    for file in check::files_of(db, "post_id IN (SELECT old FROM temp.own_posts)")? {
        if file.removed_at.is_some() {
            continue;
        }
        // One that is not there, or not whole, is taken for cleared away on the other side.
        if let Some(content) = bytes(&file).filter(|content| content.len() as u64 == file.size) {
            out.file(file.id.as_str(), &content)?;
        }
    }
    out.end()
}

fn unpack_with(
    from: impl BufRead,
    folder: &Path,
    now: i64,
    migrations: &[&str],
    limits: Limits,
) -> Result<Unpacked> {
    let known = u32::try_from(migrations.len()).expect("a short list");
    let mut from = Reader::new(from, limits)?;
    let head = from.head()?;
    if head.store > known {
        let is_plain = |c: char| c.is_ascii_digit() || c == '.';
        let whose = match head.hopper.as_str() {
            version if (1..=20).contains(&version.len()) && version.chars().all(is_plain) => {
                format!("Hopper {version}")
            }
            _ => "a newer Hopper".to_owned(),
        };
        return Err(Refusal::conflict(format!(
            "this file was written by {whose}, which is newer than the one here: upgrade this one first"
        ))
        .into());
    }
    if head.store < FIRST {
        return Err(damaged());
    }
    let path = folder.join("worksite.db");
    let files = folder.join("files");
    std::fs::create_dir(&files).map_err(|e| file::broken("make a folder", &e))?;
    let mut db = migrate::connect(&path)?;
    migrate::migrate_with(&mut db, &migrations[..head.store as usize])?;

    // It needs a folder to be a worksite, and nobody ever sees this one.
    let worksite = WorksiteKey::parse("/worksite").map_err(|_| unreadable("a worksite"))?;
    let tx = db.transaction()?;
    // A row may name one that comes after it.
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
    let mut arrived = HashSet::new();
    let none = rows::Newest::default();
    loop {
        match from.line()? {
            Line::Row { table, row } => {
                let table = rows::known(&table).ok_or_else(damaged)?;
                let lead = table.leads().and_then(|leads| row.get(leads)?.as_i64());
                let called = || table.name(&tx, lead, Ids::OfTheStore);
                let mut row = rows::from_json(table, row).ok_or_else(|| not_ours(&called()))?;
                if let Some((size, place)) = rows::awaits_bytes(&mut row) {
                    *place = from.bytes(size)?.into();
                }
                rows::insert(&tx, table, row, &worksite, &none, now)
                    .map_err(|e| not_taken(e, &called()))?;
            }
            Line::File { file, size } => {
                let id = check::file_id(&file).ok_or_else(damaged)?;
                let content = from.bytes(size)?;
                if !arrived.insert(id.clone()) {
                    return Err(damaged());
                }
                check::arrived(&tx, &id, &content)?;
                std::fs::write(files.join(id.as_str()), content)
                    .map_err(|e| file::broken("write a file", &e))?;
            }
            Line::End { .. } => break,
        }
    }
    check::the_rest_was_cleared_away(&tx, &arrived, now)?;
    check::references(&tx)?;
    tx.commit().map_err(|e| not_taken(e, "something"))?;

    migrate::migrate_with(&mut db, migrations).map_err(|_| not_ours("something"))?;
    let store = Store::of(path, db);
    check::all(&store, &worksite)?;
    let contents = store.read(contents)?;
    close_all(&store, now).map_err(|_| not_ours("a Job or a Foreman that is still open"))?;
    check::is_closed(&store)?;
    // The command of a text may have run on the other machine, and what was only approved there is not sent from here.
    store.write(|tx| outbox::interrupt_all(tx, Unsure::Moved, now))?;
    Ok(Unpacked {
        store,
        worksite,
        files,
        head,
        contents,
    })
}

fn contents(db: &Connection) -> Result<Contents> {
    let count = |of: &str| -> Result<u32> {
        let sql = format!("SELECT COUNT(*) FROM {of}");
        Ok(db.query_row(&sql, [], |r| r.get(0))?)
    };
    let open = "SELECT name FROM jobs WHERE closed_at IS NULL ORDER BY name";
    Ok(Contents {
        channels: count("conversations WHERE channel IS NOT NULL")?,
        tickets: count("tickets")?,
        posts: count("posts WHERE text <> ''")?,
        notes: count("scratchpad_entries")?,
        routines: count("routines")?,
        open_jobs: db
            .prepare(open)?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
    })
}

/// Closes every agent as the person would, so that tickets go back to the queue in the one way there is.
fn close_all(store: &Store, now: i64) -> Result<()> {
    let mut open = store.agents(None, false)?;
    // A Foreman closes after its Jobs.
    open.sort_by_key(|agent| matches!(agent.person, hopper_protocol::Person::Foreman { .. }));
    for agent in open {
        store.close_agent(&Caller::Human, &agent.id, Some(CLOSED), now)?;
    }
    store.write(|tx| {
        // What a Foreman of another worksite held here, or one that was closed long ago.
        for agent in named(tx, "SELECT DISTINCT holder_agent FROM tickets WHERE holder_agent IS NOT NULL")? {
            release_held(tx, &stored::agent_id(&agent)?, now)?;
        }
        let assigned = "SELECT DISTINCT assigned_job FROM tickets WHERE assigned_job IS NOT NULL AND state <> 'closed'";
        for job in named(tx, assigned)? {
            withdraw_all(tx, &stored::job_id(&job)?, now)?;
        }
        tx.execute("UPDATE sessions SET ended_at = ?1 WHERE ended_at IS NULL", [now])?;
        Ok(())
    })
}

fn named(db: &Connection, sql: &str) -> Result<Vec<String>> {
    let mut query = db.prepare(sql)?;
    let found = query.query_map([], |r| r.get(0))?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}

/// Whether the folder is a worksite already, and then one that nobody has used.
fn is_free(db: &Connection, key: &WorksiteKey) -> Result<bool> {
    if worksites::find(db, key)?.is_none() {
        return Ok(false);
    }
    worksites::check_active(db, key.as_str())?;
    let is_used: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM floors WHERE worksite = ?1)
             OR EXISTS (SELECT 1 FROM tickets WHERE worksite = ?1)
             OR EXISTS (SELECT 1 FROM scratchpad_entries WHERE worksite = ?1)
             OR EXISTS (SELECT 1 FROM routines WHERE worksite = ?1)
             OR EXISTS (SELECT 1 FROM conversations c WHERE c.worksite = ?1
                        AND (c.channel IS NOT ?2 OR EXISTS (SELECT 1 FROM posts WHERE conversation_id = c.id)))",
        params![key.as_str(), GENERAL],
        |r| r.get(0),
    )?;
    if is_used {
        return Err(Refusal::conflict(
            "that folder is a worksite already, and has something in it: choose the folder of another clone",
        )
        .into());
    }
    Ok(true)
}

/// Takes away the worksite that is there and that nobody has used.
fn make_room(tx: &Transaction<'_>, key: &WorksiteKey) -> Result<()> {
    if is_free(tx, key)? {
        tx.execute(
            "DELETE FROM conversations WHERE worksite = ?1",
            [key.as_str()],
        )?;
        tx.execute("DELETE FROM labels WHERE worksite = ?1", [key.as_str()])?;
        tx.execute(
            "DELETE FROM former_folders WHERE worksite = ?1",
            [key.as_str()],
        )?;
        tx.execute("DELETE FROM worksites WHERE key = ?1", [key.as_str()])?;
    }
    Ok(())
}

/// Refuses a worksite that is in this store already, under whatever folder. Agents and files keep their ids, so none of
/// those may be there either.
fn check_is_new(from: &Connection, db: &Connection) -> Result<()> {
    let known = [
        (
            "SELECT identity FROM worksites",
            "SELECT key FROM worksites WHERE identity = ?1",
        ),
        (
            "SELECT id FROM floors",
            "SELECT worksite FROM floors WHERE id = ?1",
        ),
        (
            "SELECT id FROM attachments",
            "SELECT c.worksite FROM attachments f LEFT JOIN posts s ON s.id = f.post_id
             LEFT JOIN conversations c ON c.id = s.conversation_id WHERE f.id = ?1",
        ),
        (
            "SELECT id FROM jobs",
            "SELECT d.worksite FROM jobs b JOIN floors d ON d.id = b.floor_id WHERE b.id = ?1",
        ),
        (
            "SELECT id FROM agents",
            "SELECT d.worksite FROM agents a JOIN floors d ON d.id = a.floor_id WHERE a.id = ?1",
        ),
        (
            "SELECT id FROM sessions",
            "SELECT d.worksite FROM sessions r JOIN agents a ON a.id = r.agent_id
             JOIN floors d ON d.id = a.floor_id WHERE r.id = ?1",
        ),
    ];
    for (ids, whose) in known {
        let mut ids = from.prepare(ids)?;
        let mut whose = db.prepare(whose)?;
        let mut rows = ids.query([])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let found: Option<Option<String>> = whose.query_row([id], |r| r.get(0)).optional()?;
            if let Some(folder) = found {
                if let Some(folder) = &folder {
                    worksites::check_active(db, folder)?;
                }
                let at = folder.map_or(String::new(), |folder| format!(", in {folder}"));
                return Err(Refusal::conflict(format!(
                    "this Hopper has that worksite already{at}: go on with it there"
                ))
                .into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
