//! An agent's runs. Each is one session, with a credential of its own that ends with it.

use crate::tokens::{self, NewToken};
use crate::{Result, Store, agents, comebacks, fleet, stored, unreadable, worksites};
use hopper_domain::tickets::TicketNumber;
use hopper_domain::{AgentId, Refusal, SessionId, WorksiteKey};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

/// Ends the run an agent has, if any, and its credential.
pub(crate) fn end_of(tx: &Transaction<'_>, agent: &AgentId, now: i64) -> Result<()> {
    tx.execute(
        "UPDATE tokens SET ended_at = ?2 WHERE ended_at IS NULL
         AND session_id IN (SELECT id FROM sessions WHERE agent_id = ?1 AND ended_at IS NULL)",
        params![agent.as_str(), now],
    )?;
    tx.execute(
        "UPDATE sessions SET ended_at = ?2 WHERE agent_id = ?1 AND ended_at IS NULL",
        params![agent.as_str(), now],
    )?;
    Ok(())
}

/// A conversation that an engine keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Talk {
    /// The only engine that can go on with it.
    pub engine: String,
    /// What that engine calls it.
    pub reference: String,
}

impl Store {
    /// Records a new run of an agent with its credential. Refused while another run of it goes on.
    pub fn start_session(
        &self,
        session: &SessionId,
        agent: &AgentId,
        engine: &str,
        token: &NewToken<'_>,
        now: i64,
    ) -> Result<()> {
        self.write(|tx| {
            fleet::caller(tx, agent)?;
            worksites::check_active(tx, &worksites::of_agent(tx, agent)?)?;
            // A start that was under way when it was stopped, such as one that waited for a set-up command.
            let stopped: bool = tx
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM agents WHERE id = ?1 AND stopped_at IS NOT NULL)",
                )?
                .query_row([agent.as_str()], |r| r.get(0))?;
            if stopped {
                return Err(Refusal::conflict("that agent was stopped: restart it first").into());
            }
            let running: bool = tx
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM sessions WHERE agent_id = ?1 AND ended_at IS NULL)",
                )?
                .query_row([agent.as_str()], |r| r.get(0))?;
            if running {
                return Err(Refusal::conflict("that agent is running already: stop it first").into());
            }
            tx.execute(
                "INSERT INTO sessions (id, agent_id, engine, started_at) VALUES (?1, ?2, ?3, ?4)",
                params![session.as_str(), agent.as_str(), engine, now],
            )?;
            tokens::insert(tx, token, "session", Some(session), now, None)
        })
    }

    /// The newest run of an agent, ended or not.
    pub fn last_session(&self, agent: &AgentId) -> Result<Option<SessionId>> {
        self.read(|db| {
            let found: Option<String> = db
                .prepare_cached(
                    "SELECT id FROM sessions WHERE agent_id = ?1 ORDER BY started_at DESC, rowid DESC LIMIT 1",
                )?
                .query_row([agent.as_str()], |r| r.get(0))
                .optional()?;
            found
                .map(|id| stored::session_id(&id))
                .transpose()
        })
    }

    pub fn is_session_open(&self, session: &SessionId) -> Result<bool> {
        self.read(|db| {
            Ok(db
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM sessions WHERE id = ?1 AND ended_at IS NULL)",
                )?
                .query_row([session.as_str()], |r| r.get(0))?)
        })
    }

    /// Notes which of the engine's conversations a session is in, and says whether it goes on from an earlier one. A
    /// foreman goes on from the last floor in its worksite.
    pub fn open_session(&self, session: &SessionId, reference: &str, now: i64) -> Result<bool> {
        self.write(|tx| {
            let agent = agent_of(tx, session)?;
            let goes_on = tx
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM sessions WHERE agent_id = a.id AND opened_at IS NOT NULL)
                         OR (a.kind = 'foreman' AND EXISTS (
                             SELECT 1 FROM floors own JOIN floors d ON d.worksite = own.worksite AND d.id != own.id
                             WHERE own.id = a.floor_id))
                     FROM agents a WHERE a.id = ?1",
                )?
                .query_row([agent.as_str()], |r| r.get(0))?;
            let first = tx.execute(
                "UPDATE sessions SET opened_at = ?2 WHERE id = ?1 AND opened_at IS NULL",
                params![session.as_str(), now],
            )?;
            tx.execute(
                "UPDATE sessions SET reference = ?2 WHERE id = ?1",
                params![session.as_str(), reference],
            )?;
            if first > 0 {
                comebacks::is_back(tx, &agent, now)?;
                agents::changed(tx, &agent, now)?;
            }
            Ok(goes_on)
        })
    }

    /// The conversation that an agent was in last, to go on with in its next run.
    pub fn last_talk(&self, agent: &AgentId) -> Result<Option<Talk>> {
        self.read(|db| {
            let found = db
                .prepare_cached(
                    "SELECT engine, reference FROM sessions WHERE agent_id = ?1 AND reference IS NOT NULL
                     ORDER BY started_at DESC, rowid DESC LIMIT 1",
                )?
                .query_row([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((engine, reference)) = found else {
                return Ok(None);
            };
            let engine: Option<String> = engine;
            Ok(Some(Talk {
                engine: engine.ok_or_else(|| unreadable("a session without its engine"))?,
                reference,
            }))
        })
    }

    /// Whether an earlier Hopper served this store, and the engines it ran with still have to be written into the
    /// settings.
    pub fn has_unwritten_engines(&self) -> Result<bool> {
        self.read(|c| {
            let sql = "SELECT EXISTS (SELECT 1 FROM unwritten_engines)";
            Ok(c.query_row(sql, [], |r| r.get(0))?)
        })
    }

    /// The settings say it now.
    pub fn engines_are_written(&self) -> Result<()> {
        self.write(|tx| {
            tx.execute("DELETE FROM unwritten_engines", [])?;
            Ok(())
        })
    }

    /// Names the engine of the sessions that were there before a session had one.
    pub fn name_engine(&self, engine: &str) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "UPDATE sessions SET engine = ?1 WHERE engine IS NULL",
                [engine],
            )?;
            Ok(())
        })
    }

    /// The tickets an agent holds in the worksite it works in and elsewhere, oldest first.
    pub fn held_by(&self, agent: &AgentId) -> Result<Vec<(WorksiteKey, TicketNumber)>> {
        self.read(|db| {
            db.prepare_cached(
                "SELECT worksite, number FROM tickets WHERE holder_agent = ?1 ORDER BY held_since, id",
            )?
            .query_map([agent.as_str()], |r| {
                Ok((r.get::<_, String>(0)?, r.get(1)?))
            })?
            .map(|row| {
                let (worksite, number) = row?;
                let worksite = stored::worksite_key(&worksite)?;
                Ok((worksite, TicketNumber(number)))
            })
            .collect()
        })
    }
}

pub(crate) fn agent_of(db: &Connection, session: &SessionId) -> Result<AgentId> {
    let agent: String = db
        .prepare_cached("SELECT agent_id FROM sessions WHERE id = ?1 AND ended_at IS NULL")?
        .query_row([session.as_str()], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Refusal::forbidden("that session was ended"))?;
    stored::agent_id(&agent)
}
