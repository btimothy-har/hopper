use crate::{Result, Store, stored, unreadable};
use hopper_domain::WorksiteKey;
use hopper_protocol::{Change, ChangeBody};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// How many changes one read answers with.
const MOST: usize = 500;

/// One read of the feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changes {
    pub changes: Vec<Change>,
    /// Read on from here.
    pub cursor: i64,
    /// The cursor was too old or not one of ours. Read everything again, then go on from `cursor`.
    pub resync: bool,
}

/// Records a change in the transaction that made it. Readers follow ids in this table, and SQLite commits one write at
/// a time, so nobody can be shown a change and miss an earlier one. Sent from memory beside the table, two
/// writes could arrive the wrong way round.
pub(crate) fn record(
    tx: &Transaction<'_>,
    now: i64,
    worksite: &WorksiteKey,
    body: &ChangeBody,
) -> Result<()> {
    let body = serde_json::to_string(body).map_err(|_| unreadable("a change"))?;
    tx.prepare_cached("INSERT INTO changes (at, worksite, body) VALUES (?1, ?2, ?3)")?
        .execute(params![now, worksite.as_str(), body])?;
    Ok(())
}

/// The id of the newest change there ever was, also when it has been pruned.
pub(crate) fn newest(connection: &Connection) -> Result<i64> {
    let id: Option<i64> = connection
        .prepare_cached("SELECT seq FROM sqlite_sequence WHERE name = 'changes'")?
        .query_row([], |r| r.get(0))
        .optional()?;
    Ok(id.unwrap_or(0))
}

pub(crate) fn pruned_through(connection: &Connection) -> Result<i64> {
    let value: Option<String> = connection
        .prepare_cached("SELECT value FROM meta WHERE key = 'changes_pruned_through'")?
        .query_row([], |r| r.get(0))
        .optional()?;
    value.map_or(Ok(0), |v| v.parse().map_err(|_| unreadable("a cursor")))
}

pub(crate) fn set_pruned_through(connection: &Connection, id: i64) -> Result<()> {
    connection.execute(
        "INSERT INTO meta (key, value) VALUES ('changes_pruned_through', ?1)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![id.to_string()],
    )?;
    Ok(())
}

impl Store {
    /// The changes after `cursor`, or the newest cursor alone when there is none. A cursor that is too old, or that
    /// this store never gave out, answers `resync`: the client reads everything again.
    pub fn changes_after(&self, cursor: Option<i64>) -> Result<Changes> {
        self.read(|db| {
            let newest = newest(db)?;
            let answer = |changes, cursor, resync| Changes {
                changes,
                cursor,
                resync,
            };
            let Some(cursor) = cursor else {
                return Ok(answer(Vec::new(), newest, false));
            };
            if cursor < pruned_through(db)? || cursor > newest {
                return Ok(answer(Vec::new(), newest, true));
            }
            let mut query = db.prepare_cached(
                "SELECT id, at, worksite, body FROM changes WHERE id > ?1 ORDER BY id LIMIT ?2",
            )?;
            let rows = query.query_map(params![cursor, MOST as i64], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            let mut changes = Vec::new();
            for row in rows {
                let (id, at, worksite, body) = row?;
                changes.push(Change {
                    id,
                    at,
                    worksite: stored::worksite_key(&worksite)?,
                    body: serde_json::from_str(&body).map_err(|_| unreadable("a change"))?,
                });
            }
            let cursor = changes.last().map_or(cursor, |c: &Change| c.id);
            Ok(answer(changes, cursor, false))
        })
    }

    /// Forgets changes made before `before`. A client that is further behind has to read everything again.
    pub fn prune_changes(&self, before: i64) -> Result<()> {
        self.write(|tx| {
            let last: Option<i64> =
                tx.query_row("SELECT MAX(id) FROM changes WHERE at < ?1", [before], |r| {
                    r.get(0)
                })?;
            if let Some(last) = last {
                tx.execute("DELETE FROM changes WHERE id <= ?1", [last])?;
                set_pruned_through(tx, last)?;
            }
            Ok(())
        })
    }
}
