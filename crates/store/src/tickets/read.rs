use super::{closed_as, load};
use crate::people::{Named, People};
use crate::worksites::INACTIVE;
use crate::{Result, Store, stored, unreadable, worksites};
use hopper_domain::tickets::{
    LinkKind, TicketNumber, TicketState, check_worksite, label, list_limit,
};
use hopper_domain::{Caller, WorksiteKey};
use hopper_protocol::{ChildCount, JobRef, Link, Ticket, TicketDetail, TicketRef, TicketsResponse};
use rusqlite::{Connection, Params, Row, params};
use serde::de::DeserializeOwned;

/// Which tickets to list. The default is every ticket that is not closed, in every worksite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TicketFilter {
    pub worksite: Option<WorksiteKey>,
    /// Empty means every state but closed.
    pub states: Vec<TicketState>,
    pub label: Option<String>,
    pub limit: Option<usize>,
}

impl Store {
    /// Tickets by state: ready ones by rank, closed ones by the newest change, the rest by number.
    pub fn tickets(&self, caller: &Caller, filter: &TicketFilter) -> Result<TicketsResponse> {
        let limit = list_limit(filter.limit)?;
        let label = filter.label.as_deref().map(label).transpose()?;
        let worksite = match (&filter.worksite, caller) {
            (None, Caller::Operator { worksite, .. }) => Some(worksite),
            (worksite, _) => worksite.as_ref(),
        };
        if let Some(worksite) = worksite {
            check_worksite(caller, worksite)?;
        }
        let states: Vec<&str> = TicketState::ALL
            .iter()
            .filter(|state| match filter.states.as_slice() {
                [] => **state != TicketState::Closed,
                wanted => wanted.contains(state),
            })
            .map(|state| state.as_str())
            .collect();
        let states = serde_json::to_string(&states).map_err(|_| unreadable("a ticket state"))?;
        self.read(|db| {
            if let Some(worksite) = worksite {
                worksites::check_exists(db, worksite)?;
            }
            // `json_each` answers in the order of the list, and `key` is the position in it.
            let mut tickets = select(
                db,
                &format!("JOIN json_each(?1) s ON s.value = t.state
                 WHERE (?2 IS NULL AND t.worksite NOT IN {INACTIVE} OR t.worksite = ?2)
                   AND (?3 IS NULL OR EXISTS (SELECT 1 FROM ticket_labels l WHERE l.ticket_id = t.id AND l.name = ?3))
                 ORDER BY s.key, t.rank, CASE WHEN t.state = 'closed' THEN -t.updated_at END, t.number, t.worksite
                 LIMIT ?4"),
                params![states, worksite.map(WorksiteKey::as_str), label, limit as i64 + 1],
            )?;
            let more = tickets.len() > limit;
            tickets.truncate(limit);
            Ok(TicketsResponse { tickets, more })
        })
    }

    pub fn ticket(
        &self,
        caller: &Caller,
        worksite: &WorksiteKey,
        number: TicketNumber,
    ) -> Result<TicketDetail> {
        check_worksite(caller, worksite)?;
        self.read(|db| detail(db, worksite, number))
    }
}

pub(super) fn one(db: &Connection, worksite: &WorksiteKey, number: TicketNumber) -> Result<Ticket> {
    select(
        db,
        "WHERE t.worksite = ?1 AND t.number = ?2",
        params![worksite.as_str(), number.0],
    )?
    .pop()
    .ok_or_else(|| super::no_ticket(number).into())
}

pub(super) fn detail(
    db: &Connection,
    worksite: &WorksiteKey,
    number: TicketNumber,
) -> Result<TicketDetail> {
    let id = load(db, worksite, number)?.id.0;
    let ticket = one(db, worksite, number)?;
    Ok(TicketDetail {
        parent_ticket: refs(
            db,
            "JOIN tickets c ON c.parent = t.id WHERE c.id = ?1",
            [id],
        )?
        .pop(),
        child_tickets: refs(db, "WHERE t.parent = ?1", [id])?,
        waits_for: refs(
            db,
            "JOIN ticket_waits w ON w.waits_for = t.id WHERE w.ticket_id = ?1",
            [id],
        )?,
        links: links(db, id)?,
        ticket,
    })
}

pub(crate) fn refs(
    db: &Connection,
    which: &str,
    which_params: impl Params,
) -> Result<Vec<TicketRef>> {
    let mut query = db.prepare_cached(&format!(
        "SELECT t.number, t.title, t.state, t.closed_as FROM tickets t {which} ORDER BY t.number"
    ))?;
    let rows = query.query_map(which_params, |r| {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
        ))
    })?;
    rows.map(|row| {
        let (number, title, raw, closed) = row?;
        Ok(TicketRef {
            number: TicketNumber(number),
            title,
            state: stored::ticket_state(&raw)?,
            closed_as: closed_as(closed.as_deref())?,
        })
    })
    .collect()
}

fn links(db: &Connection, id: i64) -> Result<Vec<Link>> {
    let rows: Vec<(String, String, i64, Option<Named>)> = db
        .prepare_cached(
            "SELECT kind, value, at, author_kind, author_agent FROM ticket_links WHERE ticket_id = ?1 ORDER BY id",
        )?
        .query_map([id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, Named::from_row(r, 3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let people = People::load(db, rows.iter().map(|row| row.3.as_ref()))?;
    rows.into_iter()
        .map(|(kind, value, at, author)| {
            Ok(Link {
                kind: LinkKind::parse(&kind).ok_or_else(|| unreadable("a link"))?,
                value,
                author: people
                    .maybe(author.as_ref())?
                    .ok_or_else(|| unreadable("a link"))?,
                at,
            })
        })
        .collect()
}

const TICKET: &str = "
SELECT t.worksite, t.number, c.id, t.title, t.body, t.state, t.rank, t.held_since, t.closed_as, p.number,
    t.created_at, t.updated_at, b.id, b.name,
    t.holder_kind, t.holder_agent, t.author_kind, t.author_agent, d.author_kind, d.author_agent,
    (SELECT COUNT(*) FROM tickets k WHERE k.parent = t.id),
    (SELECT COUNT(*) FROM tickets k WHERE k.parent = t.id AND k.state = 'closed'),
    (SELECT json_group_array(number) FROM (
        SELECT w.number FROM ticket_waits tw JOIN tickets w ON w.id = tw.waits_for
        WHERE tw.ticket_id = t.id AND w.state <> 'closed' ORDER BY w.number)),
    (SELECT json_group_array(json_object('name', name, 'colour', colour)) FROM (
        SELECT l.name, l.colour FROM ticket_labels tl JOIN labels l ON l.worksite = t.worksite AND l.name = tl.name
        WHERE tl.ticket_id = t.id ORDER BY l.name)),
    (SELECT value FROM ticket_links WHERE ticket_id = t.id AND kind = 'branch' ORDER BY id DESC LIMIT 1),
    (SELECT value FROM ticket_links WHERE ticket_id = t.id AND kind = 'pull' ORDER BY id DESC LIMIT 1)
FROM tickets t
JOIN conversations c ON c.ticket_id = t.id
LEFT JOIN tickets p ON p.id = t.parent
LEFT JOIN jobs b ON b.id = t.assigned_job
LEFT JOIN posts d ON t.state = 'done' AND d.id =
    (SELECT MAX(s.id) FROM posts s WHERE s.conversation_id = c.id AND s.change = 'done')
";

/// A ticket's row as it is read, before the agents it names are looked up.
struct Raw {
    ticket: Ticket,
    holder: Option<Named>,
    author: Option<Named>,
    done_by: Option<Named>,
}

fn select(db: &Connection, which: &str, params: impl Params) -> Result<Vec<Ticket>> {
    let mut query = db.prepare_cached(&format!("{TICKET} {which}"))?;
    let mut rows = query.query(params)?;
    let mut raws = Vec::new();
    while let Some(row) = rows.next()? {
        raws.push(raw(row)?);
    }
    let people = People::load(
        db,
        raws.iter()
            .flat_map(|raw| [&raw.holder, &raw.author, &raw.done_by])
            .map(Option::as_ref),
    )?;
    raws.into_iter()
        .map(|raw| {
            Ok(Ticket {
                holder: people.maybe(raw.holder.as_ref())?,
                filed_by: people
                    .maybe(raw.author.as_ref())?
                    .ok_or_else(|| unreadable("a ticket"))?,
                done_by: people.maybe(raw.done_by.as_ref())?,
                ..raw.ticket
            })
        })
        .collect()
}

fn raw(r: &Row<'_>) -> Result<Raw> {
    let assigned_to = match r.get::<_, Option<String>>(12)? {
        Some(id) => Some(JobRef {
            id: stored::job_id(&id)?,
            name: r.get(13)?,
        }),
        None => None,
    };
    let ticket = Ticket {
        worksite: stored::worksite_key(&r.get::<_, String>(0)?)?,
        number: TicketNumber(r.get(1)?),
        conversation_id: r.get(2)?,
        title: r.get(3)?,
        body: r.get(4)?,
        state: stored::ticket_state(&r.get::<_, String>(5)?)?,
        rank: r.get(6)?,
        holder: None,
        held_since: r.get(7)?,
        assigned_to,
        done_by: None,
        closed_as: closed_as(r.get::<_, Option<String>>(8)?.as_deref())?,
        filed_by: hopper_protocol::Person::Human,
        parent: r.get::<_, Option<u32>>(9)?.map(TicketNumber),
        children: ChildCount {
            all: r.get(20)?,
            closed: r.get(21)?,
        },
        open_waits: list(r, 22)?,
        labels: list(r, 23)?,
        branch: r.get(24)?,
        pull: r.get(25)?,
        created_at: r.get(10)?,
        updated_at: r.get(11)?,
    };
    Ok(Raw {
        ticket,
        holder: Named::from_row(r, 14)?,
        author: Named::from_row(r, 16)?,
        done_by: Named::from_row(r, 18)?,
    })
}

fn list<T: DeserializeOwned>(r: &Row<'_>, column: usize) -> Result<Vec<T>> {
    serde_json::from_str(&r.get::<_, String>(column)?).map_err(|_| unreadable("a list"))
}
