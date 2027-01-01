//! Routines, and how a due one gets to a foreman.

use crate::worksites::INACTIVE;
use crate::{Result, Store, changes, conversations, fleet, news, stored, unreadable, worksites};
use hopper_domain::conversations::{channel_name, check_takes_posts};
use hopper_domain::deliveries::News;
use hopper_domain::routines::{self as rules, Days, TimeOfDay, Zones, may_change, next_due};
use hopper_domain::{AgentId, Caller, Refusal, WorksiteKey};
use hopper_protocol::{ChangeBody, Routine, RoutinesResponse};
use rusqlite::{Connection, OptionalExtension, Params, Row, Transaction, params};

const ROUTINE: &str = "
SELECT r.id, r.worksite, r.name, r.words, c.channel, c.archived_at IS NOT NULL, r.days, r.minute, r.zone, r.next_at,
    r.last_run_at
FROM routines r JOIN conversations c ON c.id = r.conversation_id
";

/// A routine as somebody wants it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetRoutine {
    /// One that is there under this name is changed.
    pub name: String,
    pub words: String,
    pub channel: String,
    pub days: Days,
    pub time: TimeOfDay,
    /// Without one, it keeps the zone that it has, and a new one gets the machine's.
    pub zone: Option<String>,
    /// Without a word, it stays as it is, and a new one is on.
    pub on: Option<bool>,
}

/// A routine whose time has come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueRoutine {
    pub id: i64,
    pub worksite: WorksiteKey,
    pub is_archived: bool,
    /// Tells this time from the next one.
    due_at: i64,
}

fn routine(r: &Row<'_>) -> Result<Routine> {
    let worksite: String = r.get(1)?;
    Ok(Routine {
        id: r.get(0)?,
        worksite: stored::worksite_key(&worksite)?,
        name: r.get(2)?,
        words: r.get(3)?,
        channel: r.get(4)?,
        channel_archived: r.get(5)?,
        days: Days::from_bits(r.get(6)?).ok_or_else(|| unreadable("a routine's days"))?,
        time: TimeOfDay::from_minutes(r.get(7)?).ok_or_else(|| unreadable("a routine's time"))?,
        zone: r.get(8)?,
        next_at: r.get(9)?,
        last_run_at: r.get(10)?,
    })
}

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<Routine>> {
    let mut query = db.prepare_cached(&format!("{ROUTINE} {which}"))?;
    let mut rows = query.query(params)?;
    let mut found = Vec::new();
    while let Some(row) = rows.next()? {
        found.push(routine(row)?);
    }
    Ok(found)
}

fn one(db: &Connection, id: i64) -> Result<Routine> {
    let found = select(db, "WHERE r.id = ?1", [id])?.pop();
    found.ok_or_else(|| Refusal::not_found("there is no such routine").into())
}

fn named(db: &Connection, worksite: &WorksiteKey, name: &str) -> Result<Option<Routine>> {
    let which = "WHERE r.worksite = ?1 AND r.name = ?2";
    Ok(select(db, which, params![worksite.as_str(), name.trim()])?.pop())
}

fn next((days, time, zone): (Days, TimeOfDay, &str), zones: &dyn Zones, now: i64) -> Result<i64> {
    // Asked once here, so that the rule can take an answer for granted.
    zones
        .offset(zone, now)
        .ok_or_else(|| Refusal::conflict("this machine does not know that time zone any more"))?;
    let offset = |at| zones.offset(zone, at).unwrap_or(0);
    Ok(next_due(days, time, now, offset))
}

fn next_of(routine: &Routine, zones: &dyn Zones, now: i64) -> Result<i64> {
    next((routine.days, routine.time, &routine.zone), zones, now)
}

fn announce(tx: &Transaction<'_>, worksite: &WorksiteKey, now: i64) -> Result<()> {
    changes::record(tx, now, worksite, &ChangeBody::RoutinesChanged)
}

fn remove(tx: &Transaction<'_>, routine: &Routine, now: i64) -> Result<()> {
    tx.execute("DELETE FROM routines WHERE id = ?1", [routine.id])?;
    announce(tx, &routine.worksite, now)
}

/// The routine, unless it was changed or handed over since it was found due.
fn still_due(db: &Connection, due: &DueRoutine) -> Result<Option<Routine>> {
    let which = format!("WHERE r.id = ?1 AND r.next_at = ?2 AND r.worksite NOT IN {INACTIVE}");
    Ok(select(db, &which, params![due.id, due.due_at])?.pop())
}

impl Store {
    /// The routines of a worksite by name.
    pub fn routines(&self, caller: &Caller, worksite: &WorksiteKey) -> Result<RoutinesResponse> {
        may_change(caller)?;
        self.read(|db| {
            worksites::check_exists(db, worksite)?;
            let which = "WHERE r.worksite = ?1 ORDER BY r.name";
            let routines = select(db, which, [worksite.as_str()])?;
            Ok(RoutinesResponse { routines })
        })
    }

    /// Sets a routine up, or changes the one with that name.
    pub fn set_routine(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        wanted: &SetRoutine,
        zones: &dyn Zones,
        now: i64,
    ) -> Result<Routine> {
        may_change(caller)?;
        let name = rules::name(&wanted.name)?;
        let words = rules::words(&wanted.words)?;
        let channel = channel_name(&wanted.channel)?;
        self.write(|tx| {
            worksites::check_exists(tx, worksite)?;
            let (conversation, is_archived): (i64, bool) = tx
                .prepare_cached(
                    "SELECT id, archived_at IS NOT NULL FROM conversations WHERE worksite = ?1 AND channel = ?2",
                )?
                .query_row(params![worksite.as_str(), channel], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()?
                .ok_or_else(conversations::no_such_channel)?;
            check_takes_posts(is_archived)?;
            let before = named(tx, worksite, &name)?;
            let zone = match (&wanted.zone, &before) {
                (None, Some(before)) => before.zone.clone(),
                (named, _) => rules::zone(named.as_deref(), zones)?,
            };
            let was_on = before.as_ref().is_none_or(|before| before.next_at.is_some());
            let when = (wanted.days, wanted.time, zone.as_str());
            // Other words do not put off what is due already.
            let kept = before
                .filter(|before| (before.days, before.time, before.zone.as_str()) == when)
                .and_then(|before| before.next_at);
            let next_at = match (wanted.on.unwrap_or(was_on), kept) {
                (false, _) => None,
                (true, Some(at)) => Some(at),
                (true, None) => Some(next(when, zones, now)?),
            };
            tx.prepare_cached(
                "INSERT INTO routines (worksite, name, words, conversation_id, days, minute, zone, next_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT (worksite, name) DO UPDATE
                     SET name = excluded.name, words = excluded.words, conversation_id = excluded.conversation_id,
                         days = excluded.days, minute = excluded.minute, zone = excluded.zone,
                         next_at = excluded.next_at",
            )?
            .execute(params![
                worksite.as_str(),
                name,
                words,
                conversation,
                wanted.days.bits(),
                wanted.time.minutes(),
                zone,
                next_at
            ])?;
            announce(tx, worksite, now)?;
            named(tx, worksite, &name)?.ok_or_else(|| unreadable("a routine"))
        })
    }

    /// Switches a routine on or off. One that is switched on again is due from now on, and not for what it missed.
    pub fn switch_routine(
        &self,
        caller: &Caller,
        id: i64,
        on: bool,
        zones: &dyn Zones,
        now: i64,
    ) -> Result<Routine> {
        may_change(caller)?;
        self.write(|tx| {
            let routine = one(tx, id)?;
            if routine.next_at.is_some() == on {
                return Ok(routine);
            }
            let next_at = on.then(|| next_of(&routine, zones, now)).transpose()?;
            tx.execute(
                "UPDATE routines SET next_at = ?2 WHERE id = ?1",
                params![id, next_at],
            )?;
            announce(tx, &routine.worksite, now)?;
            one(tx, id)
        })
    }

    pub fn remove_routine(&self, caller: &Caller, id: i64, now: i64) -> Result<()> {
        may_change(caller)?;
        self.write(|tx| remove(tx, &one(tx, id)?, now))
    }

    /// Takes a routine away by its name. Only a foreman names one, so the refusal may name a tool of its own.
    pub fn remove_routine_named(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        name: &str,
        now: i64,
    ) -> Result<()> {
        may_change(caller)?;
        self.write(|tx| {
            let found = named(tx, worksite, name)?.ok_or_else(|| {
                Refusal::not_found("no routine here has that name: list_routines shows them")
            })?;
            remove(tx, &found, now)
        })
    }

    /// The routines of all worksites whose time has come, the one that has waited longest first.
    pub fn due_routines(&self, now: i64) -> Result<Vec<DueRoutine>> {
        self.read(|db| {
            let which = format!(
                "WHERE r.next_at <= ?1 AND r.worksite NOT IN {INACTIVE} ORDER BY r.next_at, r.id"
            );
            let due = select(db, &which, [now])?;
            let due = due.into_iter().filter_map(|routine| {
                Some(DueRoutine {
                    id: routine.id,
                    worksite: routine.worksite,
                    is_archived: routine.channel_archived,
                    due_at: routine.next_at?,
                })
            });
            Ok(due.collect())
        })
    }

    /// Lets the time of a due routine go, without a word to anybody.
    pub fn pass_routine(&self, due: &DueRoutine, zones: &dyn Zones, now: i64) -> Result<()> {
        self.write(|tx| {
            let Some(routine) = still_due(tx, due)? else {
                return Ok(());
            };
            tx.execute(
                "UPDATE routines SET next_at = ?2 WHERE id = ?1",
                params![routine.id, next_of(&routine, zones, now)?],
            )?;
            announce(tx, &routine.worksite, now)
        })
    }

    /// Puts a due routine before the worksite's foreman and notes that it ran, both or neither. Answers whether it did:
    /// it does nothing when that time was dealt with already, or when somebody else is the foreman now.
    pub fn hand_over_routine(
        &self,
        due: &DueRoutine,
        foreman: &AgentId,
        zones: &dyn Zones,
        now: i64,
    ) -> Result<bool> {
        self.write(|tx| {
            let Some(routine) = still_due(tx, due)? else {
                return Ok(false);
            };
            if fleet::foreman_of(tx, routine.worksite.as_str())?.as_ref() != Some(foreman) {
                return Ok(false);
            }
            let text = rules::told(&routine.name, &routine.words, &routine.channel);
            news::tell(tx, foreman, News::Routine, &text, now)?;
            tx.execute(
                "UPDATE routines SET next_at = ?2, last_run_at = ?3 WHERE id = ?1",
                params![routine.id, next_of(&routine, zones, now)?, now],
            )?;
            announce(tx, &routine.worksite, now)?;
            Ok(true)
        })
    }
}
