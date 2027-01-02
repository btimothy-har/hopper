//! Holds what is kept of a walkthrough against the rules.

use super::{changes_of, shows_of, stops_of};
use crate::{Result, unreadable};
use hopper_domain::walkthroughs::{File, FileChange, FileType, Place, check, check_place};
use hopper_protocol::read_draft;
use rusqlite::Connection;

/// Whether a walkthrough is what the rules would make of it again, and its comments are about places in it. An import
/// takes no other, and nobody can put right what is kept, so each is held against this before it is kept.
pub(crate) fn is_as_made(db: &Connection, id: i64) -> Result<bool> {
    let shows = shows_of(db, id)?;
    if !shows.is_none_or(|shows| shows.is_sound()) {
        return Ok(false);
    }
    let changes = changes_of(db, id, None)?;
    // First, since everything else counts with its numbers.
    if !changes.iter().all(FileChange::is_sound) {
        return Ok(false);
    }
    let sql = "SELECT title, stops FROM walkthroughs WHERE id = ?1";
    let (title, raw): (String, String) = db.query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let quoted = serde_json::to_string(&title).map_err(|_| unreadable("a title"))?;
    let draft = read_draft(&format!(r#"{{"title":{quoted},"stops":{raw}}}"#))?;

    let sql =
        "SELECT name, content, kind FROM walkthrough_files WHERE walkthrough_id = ?1 ORDER BY name";
    let mut query = db.prepare_cached(sql)?;
    let mut rows = query.query([id])?;
    let mut files = Vec::new();
    while let Some(row) = rows.next()? {
        let kind: String = row.get(2)?;
        let file = File {
            name: row.get(0)?,
            content: row.get(1)?,
        };
        if FileType::of(&file.content).map(FileType::as_str) != Some(&kind) {
            return Ok(false);
        }
        files.push(file);
    }

    let stops = stops_of(db, id)?;
    let again = check(&draft, &files, &changes)?;
    let uses_all = files.iter().map(|file| &file.name).eq(&again.files);
    if again.title != title || again.stops != stops || !uses_all {
        return Ok(false);
    }

    let sql =
        "SELECT about FROM walkthrough_comments WHERE walkthrough_id = ?1 AND about IS NOT NULL";
    let mut query = db.prepare_cached(sql)?;
    let mut rows = query.query([id])?;
    while let Some(row) = rows.next()? {
        let place: String = row.get(0)?;
        let place: Place = serde_json::from_str(&place).map_err(|_| unreadable("a place"))?;
        if check_place(place.clone(), &stops, &changes)? != place {
            return Ok(false);
        }
    }
    Ok(true)
}
