use super::{Row, load, read};
use crate::{
    Result, Store, blueprints, changes,
    conversations::{self, Audience, NewPost},
    people, stored, unreadable,
};
use hopper_domain::deliveries::Origin;
use hopper_domain::tickets::{
    BlueprintChoice, BlueprintDuty, Change, Decision, Facts, LinkKind, QueueMove, Standing,
    TicketNumber, arrange, check_worksite, decide, link, release_at_session_end, text,
};
use hopper_domain::{Actor, AgentId, Caller, WorksiteKey};
use hopper_protocol::{ActOnTicket, ChangeBody, Ticket};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

impl Store {
    pub fn act_on_ticket(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: TicketNumber,
        wanted: &ActOnTicket,
        now: i64,
    ) -> Result<Ticket> {
        self.act_on_ticket_once(caller, worksite, number, wanted, None, now)
    }

    /// Acts on a ticket, or answers with it as it is when the same `key` moved it before.
    pub fn act_on_ticket_once(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: TicketNumber,
        wanted: &ActOnTicket,
        key: Option<&str>,
        now: i64,
    ) -> Result<Ticket> {
        check_worksite(caller, worksite)?;
        let words = text(&wanted.text)?;
        let links = [
            (LinkKind::Branch, link(wanted.branch.as_deref())?),
            (LinkKind::Pull, link(wanted.pull.as_deref())?),
        ];
        self.write(|tx| {
            let row = load(tx, worksite, number)?;
            if let Some(key) = key
                && let Some(used) = conversations::find_key(tx, key)?
            {
                let same = used.conversation == row.conversation
                    && used.author == caller.as_actor()
                    && used.change.is_some();
                if !same {
                    return Err(conversations::key_taken().into());
                }
                return read::one(tx, worksite, number);
            }
            let facts = facts(tx, &row, caller)?;
            let decision = decide(
                &row.ticket,
                &facts,
                caller,
                wanted.action.into(),
                &words,
                now,
            )?;
            let author = caller.as_actor();
            let linked = add_links(tx, &row, &author, &links, now)?;
            match decision {
                Decision::Change(change) => apply(tx, &row, &change, &author, &words, key, now)?,
                Decision::Unchanged if linked => {
                    row.touch(tx, now)?;
                    changes::record(tx, now, worksite, &ChangeBody::TicketEdited { number })?;
                }
                Decision::Unchanged => {}
            }
            read::one(tx, worksite, number)
        })
    }

    /// How a ticket stands with a blueprint of the caller's.
    pub fn blueprint_duty(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: TicketNumber,
    ) -> Result<BlueprintDuty> {
        check_worksite(caller, worksite)?;
        self.read(|db| blueprint_duty(db, &load(db, worksite, number)?, caller))
    }

    /// Lets go of everything an agent holds and leaves its job open, for tests. Closing its work does this too. Answers
    /// with what was released.
    pub fn release_held_by(
        &self,
        agent: &AgentId,
        now: i64,
    ) -> Result<Vec<(WorksiteKey, TicketNumber)>> {
        self.write(|tx| release_held(tx, agent, now))
    }
}

pub(crate) fn release_held(
    tx: &Transaction<'_>,
    agent: &AgentId,
    now: i64,
) -> Result<Vec<(WorksiteKey, TicketNumber)>> {
    let held: Vec<(String, u32)> = tx
        .prepare_cached(
            "SELECT worksite, number FROM tickets WHERE holder_agent = ?1 ORDER BY worksite, number",
        )?
        .query_map([agent.as_str()], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut released = Vec::with_capacity(held.len());
    for (worksite, number) in held {
        let worksite = stored::worksite_key(&worksite)?;
        let row = load(tx, &worksite, TicketNumber(number))?;
        if let Some(change) = release_at_session_end(&row.ticket) {
            apply(tx, &row, &change, &Actor::Program, "", None, now)?;
            released.push((worksite, row.ticket.number));
        }
    }
    Ok(released)
}

fn facts(db: &Connection, row: &Row, caller: &Caller) -> Result<Facts> {
    let open_children = db
        .prepare_cached(
            "SELECT number FROM tickets WHERE parent = ?1 AND state <> 'closed' ORDER BY number",
        )?
        .query_map([row.id.0], |r| r.get(0).map(TicketNumber))?
        .collect::<rusqlite::Result<_>>()?;
    let withdrawn_from_caller = match caller.job() {
        None => false,
        Some(job) => db
            .prepare_cached(
                "SELECT EXISTS (SELECT 1 FROM ticket_withdrawals WHERE ticket_id = ?1 AND job_id = ?2)",
            )?
            .query_row(params![row.id.0, job.as_str()], |r| r.get(0))?,
    };
    Ok(Facts {
        open_children,
        withdrawn_from_caller,
        blueprint: blueprint_duty(db, row, caller)?,
    })
}

fn blueprint_duty(db: &Connection, row: &Row, caller: &Caller) -> Result<BlueprintDuty> {
    let Some(job) = caller.job() else {
        return Ok(BlueprintDuty::Unsaid);
    };
    let number = row.ticket.number;
    let open = blueprints::open_of(db, job)?;
    if open.is_some_and(|open| open.blueprint.blueprint.tickets.contains(&number)) {
        return Ok(BlueprintDuty::Open);
    }
    let told: Option<(Option<String>, i64)> = db
        .prepare_cached(
            "SELECT blueprint, after FROM ticket_briefings WHERE ticket_id = ?1 AND job_id = ?2",
        )?
        .query_row(params![row.id.0, job.as_str()], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    let Some((Some(choice), after)) = told else {
        return Ok(BlueprintDuty::Unsaid);
    };
    Ok(match BlueprintChoice::parse(&choice) {
        None => return Err(unreadable("whether a ticket needs a blueprint")),
        Some(BlueprintChoice::NotNeeded) => BlueprintDuty::NotNeeded,
        Some(BlueprintChoice::Needed) if blueprints::filed_since(db, job, number, after)? => {
            BlueprintDuty::Over
        }
        Some(BlueprintChoice::Needed) => BlueprintDuty::Owed,
    })
}

/// Writes what the rules decided, as it is.
fn apply(
    tx: &Transaction<'_>,
    row: &Row,
    change: &Change,
    author: &Actor,
    words: &str,
    key: Option<&str>,
    now: i64,
) -> Result<()> {
    let queue = queue(tx, &row.worksite)?;
    let after = arrange(&queue, row.ticket.number, row.last_rank, change.queue);
    if after != queue {
        // Two tickets may not share a rank even for a moment, so those that move step aside first.
        tx.prepare_cached("UPDATE tickets SET rank = -rank WHERE worksite = ?1 AND rank > 0")?
            .execute([row.worksite.as_str()])?;
    }

    let last_rank = match change.queue {
        QueueMove::Leave => queue
            .iter()
            .position(|n| *n == row.ticket.number)
            .map(|p| p as i64 + 1),
        _ => row.last_rank.map(i64::from),
    };
    let hold = change.standing.hold();
    let holder = hold.map(|hold| match &hold.holder {
        hopper_domain::Holder::Human => Actor::Human,
        hopper_domain::Holder::Foreman { agent, .. }
        | hopper_domain::Holder::Operator { agent, .. } => Actor::Agent(agent.clone()),
    });
    let (holder_kind, holder_agent) = holder.as_ref().map(people::columns).unzip();
    let closed_as = match change.standing {
        Standing::Closed(reason) => Some(reason.as_str()),
        _ => None,
    };
    // A ticket that has just become ready stands at 0 until the queue is written below.
    tx.prepare_cached(
        "UPDATE tickets SET state = ?2, rank = CASE WHEN ?2 = 'ready' THEN COALESCE(rank, 0) END,
            last_rank = ?3, holder_kind = ?4, holder_agent = ?5, held_since = ?6, closed_as = ?7,
            assigned_job = CASE WHEN ?8 THEN assigned_job END,
            assignment_serial = CASE WHEN ?8 THEN assignment_serial END, updated_at = ?9
         WHERE id = ?1",
    )?
    .execute(params![
        row.id.0,
        change.standing.state().as_str(),
        last_rank,
        holder_kind,
        holder_agent.flatten(),
        hold.map(|h| h.since),
        closed_as,
        change.keeps_assignment,
        now
    ])?;
    if after != queue {
        let mut write =
            tx.prepare_cached("UPDATE tickets SET rank = ?3 WHERE worksite = ?1 AND number = ?2")?;
        for (number, rank) in after.iter().zip(1_i64..) {
            write.execute(params![row.worksite.as_str(), number.0, rank])?;
        }
    }

    let moved = ChangeBody::TicketMoved {
        number: row.ticket.number,
        state: change.standing.state(),
    };
    changes::record(tx, now, &row.worksite, &moved)?;
    let entry = NewPost {
        text: words,
        change: Some(change.kind),
        key,
        origin: Origin::Written,
        audience: Audience::default(),
    };
    row.say(tx, author, &entry, now)?;
    Ok(())
}

/// The worksite's ready tickets, first in the queue first.
fn queue(db: &Connection, worksite: &WorksiteKey) -> Result<Vec<TicketNumber>> {
    Ok(db
        .prepare_cached(
            "SELECT number FROM tickets WHERE worksite = ?1 AND rank IS NOT NULL ORDER BY rank",
        )?
        .query_map([worksite.as_str()], |r| r.get(0).map(TicketNumber))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Records branches and pull requests. One recorded before becomes the newest again.
fn add_links(
    tx: &Transaction<'_>,
    row: &Row,
    author: &Actor,
    links: &[(LinkKind, Option<String>)],
    now: i64,
) -> Result<bool> {
    let (kind, agent) = people::columns(author);
    let mut any = false;
    for (link, value) in links {
        let Some(value) = value else { continue };
        let newest: bool = tx
            .prepare_cached(
                "SELECT COALESCE((SELECT value FROM ticket_links WHERE ticket_id = ?1 AND kind = ?2
                    ORDER BY id DESC LIMIT 1) = ?3, FALSE)",
            )?
            .query_row(params![row.id.0, link.as_str(), value], |r| r.get(0))?;
        if newest {
            continue;
        }
        tx.prepare_cached(
            "INSERT OR REPLACE INTO ticket_links (ticket_id, kind, value, author_kind, author_agent, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute(params![row.id.0, link.as_str(), value, kind, agent, now])?;
        any = true;
    }
    Ok(any)
}
