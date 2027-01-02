//! The foremen that Hopper starts again after their program ended. What comes of each end is a rule in `hopper-domain`.

use crate::agents::{AgentRecord, Run, announce, is_to_start, one};
use crate::{Result, Store, news, unreadable, worksites};
use hopper_domain::AgentId;
use hopper_domain::comeback::{self, Comeback, ProgramEnd};
use hopper_domain::deliveries::News;
use rusqlite::{OptionalExtension, Row, Transaction, params};

/// From the columns `tries`, whether it is away, and `due_at`, which begin at `first`.
pub(crate) fn read(r: &Row<'_>, first: usize) -> Result<Option<Comeback>> {
    let Some(tries) = r.get(first)? else {
        return Ok(None);
    };
    Ok(Some(Comeback {
        tries,
        is_away: r.get(first + 1)?,
        due_at: r.get(first + 2)?,
    }))
}

/// Notes what becomes of a foreman whose program ended at `at`. What it is to be told is the first end since it was
/// there: those after it are of starts that did not get far.
pub(crate) fn ended(
    tx: &Transaction<'_>,
    record: &AgentRecord,
    (ending, at): (ProgramEnd, i64),
    now: i64,
) -> Result<()> {
    let agent = record.id.as_str();
    let started = match record.run {
        Run::Running { started_at, .. } => Some(started_at),
        _ => None,
    };
    // A time that cannot be is not told.
    let at = if (started.unwrap_or(at)..=now).contains(&at) {
        at
    } else {
        now
    };
    let ran_for = started.map(|started| at - started);
    let Some(next) = comeback::after(ending, ran_for, record.comeback, now) else {
        tx.execute("DELETE FROM comebacks WHERE agent_id = ?1", [agent])?;
        return Ok(());
    };
    tx.execute(
        "INSERT INTO comebacks (agent_id, tries, away_since, ending, due_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (agent_id) DO UPDATE SET tries = ?2, due_at = ?5,
             away_since = COALESCE(away_since, ?3), ending = COALESCE(ending, ?4)",
        params![agent, next.tries, at, ending.word(), next.due_at],
    )?;
    Ok(())
}

/// Somebody starts it, so nothing is due any more. What it is to be told stays.
pub(crate) fn begin_anew(tx: &Transaction<'_>, agent: &AgentId) -> Result<()> {
    tx.execute(
        "UPDATE comebacks SET tries = 0, due_at = NULL WHERE agent_id = ?1",
        [agent.as_str()],
    )?;
    Ok(())
}

/// Tells a foreman that is there again what happened. One that fell over before it read that is not told twice.
pub(crate) fn is_back(tx: &Transaction<'_>, agent: &AgentId, now: i64) -> Result<()> {
    let away: Option<(i64, String)> = tx
        .prepare_cached(
            "SELECT away_since, ending FROM comebacks WHERE agent_id = ?1 AND away_since IS NOT NULL",
        )?
        .query_row([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let Some((since, ending)) = away else {
        return Ok(());
    };
    tx.execute(
        "UPDATE comebacks SET away_since = NULL, ending = NULL, due_at = NULL WHERE agent_id = ?1",
        [agent.as_str()],
    )?;
    let waits: bool = tx
        .prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM deliveries WHERE agent_id = ?1 AND news = ?2 AND taken_at IS NULL)",
        )?
        .query_row(params![agent.as_str(), News::Comeback.as_str()], |r| r.get(0))?;
    if waits {
        return Ok(());
    }
    let ending = ProgramEnd::parse(&ending).ok_or_else(|| unreadable("how a program ended"))?;
    let text = comeback::told(ending, now - since);
    news::tell(tx, agent, News::Comeback, &text, now)
}

impl Store {
    /// Has a foreman started again whose next try is due. Answers whether it is to be started now: somebody may have
    /// been quicker, or want something else of it.
    pub fn try_again(&self, agent: &AgentId, now: i64) -> Result<bool> {
        self.write(|tx| {
            let record = one(tx, agent)?;
            let is_due = record
                .comeback
                .and_then(|it| it.due_at)
                .is_some_and(|due| due <= now);
            if !is_due
                || record.asked.is_some()
                || !matches!(record.run, Run::Ended { .. })
                || worksites::is_inactive(tx, record.worksite.as_str())?
            {
                return Ok(false);
            }
            tx.execute(
                "UPDATE comebacks SET tries = tries + 1, due_at = NULL WHERE agent_id = ?1",
                [agent.as_str()],
            )?;
            is_to_start(tx, agent)?;
            announce(tx, &record.worksite, agent, now)?;
            Ok(true)
        })
    }
}
