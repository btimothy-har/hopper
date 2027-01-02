//! Holds what is kept of a text against the rules.

use super::read::versions;
use super::standing;
use crate::{Result, unreadable};
use hopper_domain::outbox::{Place, check_place, is_edit_of, is_sound};
use hopper_protocol::Person;
use rusqlite::Connection;

/// Whether the rules can have made how a text stands and all its versions, and its comments are about places in them.
/// An import takes no other.
pub(crate) fn is_as_kept(db: &Connection, id: i64) -> Result<bool> {
    // Whoever filed it wrote the first version.
    let (raw, is_filed): (String, bool) = db.query_row(
        "SELECT standing, author_agent IS
             (SELECT v.author_agent FROM outbox_versions v WHERE v.text_id = x.id AND v.number = 1)
         FROM outbox_texts x WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let standing = standing(&raw)?;
    let versions = versions(db, id)?;
    let numbers = versions.iter().map(|one| one.number);
    if !standing.is_sound()
        || !is_filed
        || !numbers.eq(1..=standing.version)
        || !versions.iter().all(|one| is_sound(&one.content))
        // The person would read a version of their own less closely.
        || versions.windows(2).any(|two| {
            two[1].author == Person::Human && !is_edit_of(&two[1].content, &two[0].content)
        })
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
