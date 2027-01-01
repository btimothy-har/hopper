//! What somebody asked to be done with an agent, for as long as that is under way.

use crate::agents::{AgentRecord, Run, announce, may_close, one, post};
use crate::{Result, Store, stored, worksites};
use hopper_domain::asked::{Door, UnderWay, Wish, check_door};
use hopper_domain::fleet::check_runs;
use hopper_domain::{AgentId, Caller, Refusal};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub wish: Wish,
    /// What ran of the agent when it was asked for, as the machine noted it. Nothing once all of it has ended.
    pub runs: Option<String>,
}

impl Asked {
    pub fn under_way(&self) -> UnderWay {
        UnderWay {
            wish: self.wish,
            has_ended: self.runs.is_none(),
        }
    }
}

pub(crate) fn of(db: &Connection, agent: &AgentId) -> Result<Option<Asked>> {
    let found: Option<(String, Option<String>)> = db
        .prepare_cached("SELECT wish, runs FROM asked WHERE agent_id = ?1")?
        .query_row([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    found
        .map(|(wish, runs)| {
            let wish = stored::wish(&wish)?;
            Ok(Asked { wish, runs })
        })
        .transpose()
}

/// Whether something may come in while something else is under way with an agent.
pub(crate) fn check(db: &Connection, agent: &AgentId, door: Door) -> Result<()> {
    let asked = of(db, agent)?;
    Ok(check_door(asked.as_ref().map(Asked::under_way), door)?)
}

/// Its last word is written in the same transaction.
pub(crate) fn done(tx: &Transaction<'_>, agent: &AgentId) -> Result<()> {
    tx.execute("DELETE FROM asked WHERE agent_id = ?1", [agent.as_str()])?;
    Ok(())
}

fn may_ask(db: &Connection, caller: &Caller, agent: &AgentId, wish: Wish) -> Result<AgentRecord> {
    let record = one(db, agent)?;
    if wish == Wish::Stop {
        if !matches!(caller, Caller::Human) {
            return Err(Refusal::forbidden("only the person stops an agent").into());
        }
        if !matches!(record.run, Run::Running { .. }) {
            return Err(Refusal::conflict("that agent does not run").into());
        }
    }
    check_runs(caller, post(&record)?)?;
    if matches!(record.run, Run::Closed { .. }) {
        return Err(Refusal::conflict("that agent was closed: open a new one").into());
    }
    if wish == Wish::Restart {
        worksites::check_active(db, record.worksite.as_str())?;
    }
    if wish == Wish::Close {
        may_close(db, &record)?;
    }
    check(db, agent, Door::Ask(wish))?;
    Ok(record)
}

impl Store {
    /// Whether this may be asked for now. Asked before anything on the machine is looked at.
    pub fn check_may_ask(&self, caller: &Caller, agent: &AgentId, wish: Wish) -> Result<()> {
        self.read(|db| may_ask(db, caller, agent, wish).map(|_| ()))
    }

    /// Notes what somebody asked for, with what runs of the agent, before anything of it is ended. In the place of
    /// something else that was asked for, it keeps what ran of the agent then.
    pub fn ask(
        &self,
        caller: &Caller,
        agent: &AgentId,
        wish: Wish,
        runs: Option<&str>,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| {
            let record = may_ask(tx, caller, agent, wish)?;
            if record.asked.is_some() {
                tx.execute(
                    "UPDATE asked SET wish = ?2 WHERE agent_id = ?1",
                    params![agent.as_str(), wish.as_str()],
                )?;
            } else {
                tx.execute(
                    "INSERT INTO asked (agent_id, wish, runs) VALUES (?1, ?2, ?3)",
                    params![agent.as_str(), wish.as_str(), runs],
                )?;
            }
            announce(tx, &record.worksite, agent, now)
        })
    }

    /// Takes that back, since the agent could not be ended and runs on.
    pub fn take_back(&self, agent: &AgentId, now: i64) -> Result<()> {
        self.write(|tx| {
            done(tx, agent)?;
            announce(tx, &one(tx, agent)?.worksite, agent, now)
        })
    }

    /// Notes that nothing runs any more of an agent that is being closed. From here on it can only be closed.
    pub fn all_ended(&self, agent: &AgentId, now: i64) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE asked SET runs = NULL WHERE agent_id = ?1 AND wish = 'close'",
                [agent.as_str()],
            )?;
            announce(tx, &one(tx, agent)?.worksite, agent, now)
        })
    }
}
