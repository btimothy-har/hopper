//! Holds what is kept of a text against the rules.

use super::read::versions;
use super::standing;
use crate::{Result, unreadable};
use hopper_domain::outbox::{Place, check_place, is_sound};
use hopper_protocol::Person;
use rusqlite::Connection;

/// Whether the rules can have made how a text stands and all its versions, and its comments are about places in them.
/// An import takes no other.
pub(crate) fn is_as_kept(db: &Connection, id: i64) -> Result<bool> {
    let raw: String = db.query_row(
        "SELECT standing FROM outbox_texts WHERE id = ?1",
        [id],
        |r| r.get(0),
    )?;
    let standing = standing(&raw)?;
    let versions = versions(db, id)?;
    let numbers = versions.iter().map(|one| one.number);
    // The first is the agent's that filed it. The person only edits.
    let is_filed = versions
        .first()
        .is_some_and(|one| one.author != Person::Human);
    if !standing.is_sound()
        || !is_filed
        || !numbers.eq(1..=standing.version)
        || !versions.iter().all(|one| is_sound(&one.content))
    {
        return Ok(false);
    }

    let mut query =
        db.prepare_cached("SELECT version, about FROM outbox_comments WHERE text_id = ?1")?;
    let mut rows = query.query([id])?;
    while let Some(row) = rows.next()? {
        let (number, about): (u32, String) = (row.get(0)?, row.get(1)?);
        let place: Place = serde_json::from_str(&about).map_err(|_| unreadable("a place"))?;
        let version = versions.iter().find(|one| one.number == number);
        if version.is_none_or(|one| check_place(place, &one.content).is_err()) {
            return Ok(false);
        }
    }
    Ok(true)
}
