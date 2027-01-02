//! What of the store belongs to a worksite and goes along. Every table and every column is named here, and a test holds
//! this against the store: whoever adds one says what becomes of it.

use crate::Result;
use hopper_domain::{AgentId, FloorId, WorksiteKey};
use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, Transaction, params_from_iter};
use serde_json::{Map, Value as Json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// The highest number that a file may have for something that is counted.
const MOST: i64 = 1_000_000_000;
/// The highest of every other number, such as a time in milliseconds.
const MOST_TIME: i64 = 1_000_000_000_000_000;

/// What becomes of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Col {
    /// It goes along as it is.
    Same,
    /// The same, and it counts something that goes on from there.
    Number,
    /// The id of the row, by which only this store knows it. The other one gives out its own.
    Own,
    /// The `Own` of another table.
    To(&'static str),
    /// An agent. One of another worksite, which stays, is turned into the stand-in for all of those.
    Agent,
    /// A point in the order of another table: everything until then. Its row may be of another worksite, or 0.
    UpTo(&'static str),
    /// The folder. The other side has another one.
    Worksite,
    /// Bytes. The row says how many, and they come right after it.
    Bytes,
    /// It starts anew when it arrives.
    Now,
    /// It stays behind, for this reason.
    Stays(&'static str),
}

use Col::{Agent, Bytes, Now, Number, Own, Same, Stays, To, UpTo, Worksite};

/// The number that people know a row by.
pub(super) enum Numbered {
    No,
    /// Its own.
    Own,
    /// That of the row in another table that a column names.
    Of(&'static str, &'static str),
}

pub(super) struct Table {
    pub name: &'static str,
    /// What people call one of its rows.
    called: &'static str,
    numbered: Numbered,
    /// Which rows are the worksite's, `t` being the row and `?1` the folder.
    which: &'static str,
    order: &'static str,
    pub columns: &'static [(&'static str, Col)],
}

const OF_THE_FLOORS: &str = "t.floor_id IN (SELECT id FROM floors WHERE worksite = ?1)";
const OF_THE_CONVERSATIONS: &str = "t.conversation_id IN (SELECT old FROM temp.own_conversations)";
const OF_THE_TICKETS: &str = "t.ticket_id IN (SELECT old FROM temp.own_tickets)";
const OF_THE_WALKTHROUGHS: &str = "t.walkthrough_id IN (SELECT old FROM temp.own_walkthroughs)";
const OF_THE_TEXTS: &str = "t.text_id IN (SELECT old FROM temp.own_outbox_texts)";
const SENDER: &str = "it keeps a sender from writing twice, and nobody sends again over there";

/// In an order in which each row finds the ones that it names.
pub(super) const GOES: &[Table] = &[
    Table {
        name: "worksites",
        called: "worksite",
        numbered: Numbered::No,
        which: "t.key = ?1",
        order: "t.key",
        columns: &[
            ("key", Worksite),
            ("label", Same),
            ("store", Stays("it has one value")),
            ("last_ticket", Number),
            ("added_at", Same),
            ("last_post", Number),
            ("identity", Same),
            ("inactive_at", Stays("it arrives active")),
            ("last_walkthrough", Number),
            ("last_text", Number),
        ],
    },
    Table {
        name: "floors",
        called: "Foreman",
        numbered: Numbered::No,
        which: "t.worksite = ?1",
        order: "t.rowid",
        columns: &[
            ("id", Same),
            ("worksite", Worksite),
            ("created_at", Same),
            ("ended_at", Same),
        ],
    },
    Table {
        name: "jobs",
        called: "Job",
        numbered: Numbered::No,
        which: OF_THE_FLOORS,
        order: "t.rowid",
        columns: &[
            ("id", Same),
            ("floor_id", Same),
            ("name", Same),
            ("copy_path", Stays("a folder on the old machine")),
            ("copy_branch", Stays("a branch on the old machine")),
            ("copy_base", Stays("a branch on the old machine")),
            ("copy_subfolder", Stays("a folder on the old machine")),
            ("created_at", Same),
            ("closed_at", Same),
            ("level", Same),
        ],
    },
    Table {
        name: "agents",
        called: "Foreman or Job",
        numbered: Numbered::No,
        which: OF_THE_FLOORS,
        order: "t.rowid",
        columns: &[
            ("id", Same),
            ("kind", Same),
            ("floor_id", Same),
            ("job_id", Same),
            ("created_at", Same),
            ("ended_why", Same),
            ("ended_at", Same),
            ("closed_note", Same),
            ("told_of", Stays("about an agent that runs")),
            ("stopped_at", Same),
        ],
    },
    Table {
        name: "sessions",
        called: "run of an agent",
        numbered: Numbered::No,
        which: "t.agent_id IN (SELECT a.id FROM agents a JOIN floors d ON d.id = a.floor_id WHERE d.worksite = ?1)",
        order: "t.rowid",
        columns: &[
            ("id", Same),
            ("agent_id", Same),
            ("reference", Stays("it names a transcript, which stays")),
            ("started_at", Same),
            ("opened_at", Same),
            ("ended_at", Same),
            ("engine", Same),
        ],
    },
    Table {
        name: "tickets",
        called: "ticket",
        numbered: Numbered::Own,
        which: "t.worksite = ?1",
        order: "t.id",
        columns: &[
            ("id", Own),
            ("worksite", Worksite),
            ("number", Number),
            ("title", Same),
            ("body", Same),
            ("state", Same),
            ("rank", Number),
            ("last_rank", Number),
            ("holder_kind", Same),
            ("holder_agent", Agent),
            ("held_since", Same),
            ("assigned_job", Same),
            ("assignment_serial", Number),
            ("assignments_made", Number),
            ("closed_as", Same),
            ("parent", To("tickets")),
            ("author_kind", Same),
            ("author_agent", Agent),
            ("created_at", Same),
            ("updated_at", Same),
        ],
    },
    Table {
        name: "ticket_waits",
        called: "wait",
        numbered: Numbered::Of("ticket_id", "tickets"),
        which: OF_THE_TICKETS,
        order: "t.ticket_id, t.waits_for",
        columns: &[("ticket_id", To("tickets")), ("waits_for", To("tickets"))],
    },
    Table {
        name: "labels",
        called: "label",
        numbered: Numbered::No,
        which: "t.worksite = ?1",
        order: "t.name",
        columns: &[("worksite", Worksite), ("name", Same), ("colour", Same)],
    },
    Table {
        name: "ticket_labels",
        called: "label",
        numbered: Numbered::Of("ticket_id", "tickets"),
        which: OF_THE_TICKETS,
        order: "t.ticket_id, t.name",
        columns: &[("ticket_id", To("tickets")), ("name", Same)],
    },
    Table {
        name: "ticket_links",
        called: "link",
        numbered: Numbered::Of("ticket_id", "tickets"),
        which: OF_THE_TICKETS,
        order: "t.id",
        columns: &[
            ("id", Own),
            ("ticket_id", To("tickets")),
            ("kind", Same),
            ("value", Same),
            ("author_kind", Same),
            ("author_agent", Agent),
            ("at", Same),
        ],
    },
    Table {
        name: "conversations",
        called: "conversation",
        numbered: Numbered::Of("ticket_id", "tickets"),
        which: "t.worksite = ?1",
        order: "t.id",
        columns: &[
            ("id", Own),
            ("worksite", Worksite),
            ("channel", Same),
            ("description", Same),
            ("ticket_id", To("tickets")),
            ("agent_id", Same),
            ("created_at", Same),
            ("archived_at", Same),
            ("read_through", UpTo("posts")),
        ],
    },
    Table {
        name: "posts",
        called: "post",
        numbered: Numbered::Own,
        which: OF_THE_CONVERSATIONS,
        order: "t.id",
        columns: &[
            ("id", Own),
            ("conversation_id", To("conversations")),
            ("author_kind", Same),
            ("author_agent", Agent),
            ("at", Same),
            ("text", Same),
            ("change", Same),
            ("key", Stays(SENDER)),
            ("number", Number),
        ],
    },
    Table {
        name: "deliveries",
        called: "receipt",
        numbered: Numbered::Of("post_id", "posts"),
        // Another worksite's Foreman may have been named in a post. It stays with its worksite.
        which: "t.post_id IN (SELECT old FROM temp.own_posts)
            AND t.agent_id IN (SELECT a.id FROM agents a JOIN floors d ON d.id = a.floor_id WHERE d.worksite = ?1)",
        order: "t.post_id, t.agent_id",
        columns: &[
            ("post_id", To("posts")),
            ("agent_id", Same),
            ("mark", Stays("of a session that has ended")),
            ("news", Same),
            ("taken_at", Same),
            ("taken_by", Same),
            ("taken_after", UpTo("posts")),
            ("taken_call", Stays("of a session that has ended")),
            ("answer", To("posts")),
        ],
    },
    Table {
        name: "attachments",
        called: "file",
        numbered: Numbered::Of("post_id", "posts"),
        which: "t.post_id IN (SELECT old FROM temp.own_posts)",
        order: "t.post_id, t.position",
        columns: &[
            ("id", Same),
            ("name", Same),
            ("kind", Same),
            ("size", Same),
            ("sent_at", Same),
            ("post_id", To("posts")),
            ("position", Number),
            ("used_at", Now),
            ("removed_at", Same),
        ],
    },
    Table {
        name: "summaries",
        called: "summary of a channel",
        numbered: Numbered::No,
        which: OF_THE_CONVERSATIONS,
        order: "t.conversation_id",
        columns: &[
            ("conversation_id", To("conversations")),
            ("through", To("posts")),
            ("text", Same),
            ("written_at", Same),
        ],
    },
    Table {
        name: "channel_summaries",
        called: "summary of a channel",
        numbered: Numbered::No,
        which: OF_THE_CONVERSATIONS,
        order: "t.conversation_id",
        columns: &[
            ("conversation_id", To("conversations")),
            ("text", Same),
            ("through", To("posts")),
            ("as_of", Same),
        ],
    },
    Table {
        name: "blueprints",
        called: "blueprint",
        numbered: Numbered::No,
        which: "t.job_id IN (SELECT b.id FROM jobs b JOIN floors d ON d.id = b.floor_id WHERE d.worksite = ?1)",
        order: "t.id",
        columns: &[
            ("id", Own),
            ("job_id", Same),
            ("stage", Same),
            ("body", Same),
            ("start_tree", Same),
            ("step_tree", Same),
            ("end_tree", Same),
            ("seen_tree", Same),
            ("created_at", Same),
            ("updated_at", Same),
        ],
    },
    Table {
        name: "scratchpad_entries",
        called: "note",
        numbered: Numbered::Own,
        which: "t.worksite = ?1",
        order: "t.number",
        columns: &[
            ("worksite", Worksite),
            ("number", Number),
            ("floor_id", Same),
            ("text", Same),
            ("evidence", Same),
            ("standing_rule", Same),
            ("at", Same),
            ("struck_at", Same),
            ("struck_reason", Same),
            ("key", Stays(SENDER)),
        ],
    },
    Table {
        name: "routines",
        called: "routine",
        numbered: Numbered::No,
        which: "t.worksite = ?1",
        order: "t.id",
        columns: &[
            ("id", Own),
            ("worksite", Worksite),
            ("name", Same),
            ("words", Same),
            ("conversation_id", To("conversations")),
            ("days", Same),
            ("minute", Same),
            ("zone", Same),
            ("next_at", Same),
            ("last_run_at", Same),
        ],
    },
    Table {
        name: "walkthroughs",
        called: "walkthrough",
        numbered: Numbered::Own,
        which: "t.worksite = ?1",
        order: "t.id",
        columns: &[
            ("id", Own),
            ("worksite", Worksite),
            ("number", Number),
            ("ticket_id", To("tickets")),
            ("author_agent", Agent),
            ("at", Same),
            ("title", Same),
            ("key", Stays(SENDER)),
            ("last_comment", Number),
            ("read_through", Number),
            ("stops", Same),
            ("shows", Same),
        ],
    },
    Table {
        name: "walkthrough_files",
        called: "file",
        numbered: Numbered::Of("walkthrough_id", "walkthroughs"),
        which: OF_THE_WALKTHROUGHS,
        order: "t.walkthrough_id, t.name",
        columns: &[
            ("walkthrough_id", To("walkthroughs")),
            ("name", Same),
            ("kind", Same),
            ("content", Bytes),
        ],
    },
    Table {
        name: "walkthrough_changes",
        called: "changed file",
        numbered: Numbered::Of("walkthrough_id", "walkthroughs"),
        which: OF_THE_WALKTHROUGHS,
        order: "t.walkthrough_id, t.path",
        columns: &[
            ("walkthrough_id", To("walkthroughs")),
            ("path", Same),
            ("was", Same),
            ("kind", Same),
            ("added", Number),
            ("removed", Number),
            ("cut", Same),
            ("parts", Same),
        ],
    },
    Table {
        name: "walkthrough_comments",
        called: "comment",
        numbered: Numbered::Of("walkthrough_id", "walkthroughs"),
        which: OF_THE_WALKTHROUGHS,
        order: "t.id",
        columns: &[
            ("id", Own),
            ("walkthrough_id", To("walkthroughs")),
            ("number", Number),
            ("author_kind", Same),
            ("author_agent", Agent),
            ("about", Same),
            ("answers", To("walkthrough_comments")),
            ("text", Same),
            ("at", Same),
            ("post_id", To("posts")),
            ("key", Stays(SENDER)),
        ],
    },
    Table {
        name: "outbox_texts",
        called: "text",
        numbered: Numbered::Own,
        which: "t.worksite = ?1",
        order: "t.id",
        columns: &[
            ("id", Own),
            ("worksite", Worksite),
            ("number", Number),
            ("ticket_id", To("tickets")),
            ("author_agent", Agent),
            ("at", Same),
            ("standing", Same),
            ("last_comment", Number),
        ],
    },
    Table {
        name: "outbox_versions",
        called: "version",
        numbered: Numbered::Of("text_id", "outbox_texts"),
        which: OF_THE_TEXTS,
        order: "t.text_id, t.number",
        columns: &[
            ("text_id", To("outbox_texts")),
            ("number", Number),
            ("author_kind", Same),
            ("author_agent", Agent),
            ("at", Same),
            ("content", Same),
            ("key", Stays(SENDER)),
        ],
    },
    Table {
        name: "outbox_comments",
        called: "comment",
        numbered: Numbered::Of("text_id", "outbox_texts"),
        which: OF_THE_TEXTS,
        order: "t.id",
        columns: &[
            ("id", Own),
            ("text_id", To("outbox_texts")),
            ("number", Number),
            ("version", Number),
            ("about", Same),
            ("text", Same),
            ("at", Same),
            ("post_id", To("posts")),
            ("key", Stays(SENDER)),
        ],
    },
];

/// The tables that stay behind, and why.
#[cfg(test)]
pub(super) const STAYS: &[(&str, &str)] = &[
    ("meta", "about the store, and no worksite"),
    (
        "ticket_briefings",
        "what an open Job was told, and every Job is closed",
    ),
    (
        "ticket_withdrawals",
        "what an open Job may not claim, and every Job is closed",
    ),
    ("counts", "in flight for a session that runs"),
    ("owed_answers", "in flight for a session that runs"),
    ("asked", "in flight for an agent that runs"),
    ("comebacks", "about an agent that runs"),
    (
        "changes",
        "the live feed, and the other side writes its own",
    ),
    ("leftovers", "branches and worktrees on the old machine"),
    ("former_folders", "folders of the old machine"),
    ("tokens", "they let somebody in"),
    ("sign_in_code", "it lets somebody in"),
    (
        "unwritten_engines",
        "it is about the settings of the old machine",
    ),
];

impl Table {
    /// The column that leads to a row's number.
    pub fn leads(&self) -> Option<&'static str> {
        match self.numbered {
            Numbered::No => None,
            Numbered::Own => Some("number"),
            Numbered::Of(column, _) => Some(column),
        }
    }

    /// What `leads` has in a row.
    pub fn lead_of(&self, row: &Row) -> Option<i64> {
        let leads = self.leads()?;
        row.iter().find_map(|(name, _, value)| match value {
            Value::Integer(n) if *name == leads => Some(*n),
            _ => None,
        })
    }

    /// A row in words that people can find it by, such as "ticket 12" or "a file of post 7". Nothing that somebody wrote
    /// is in them.
    pub fn name(&self, db: &Connection, lead: Option<i64>, ids: Ids) -> String {
        let called = self.called;
        let named = lead.and_then(|lead| match self.numbered {
            Numbered::No => None,
            Numbered::Own => Some(format!("{called} {lead}")),
            Numbered::Of(_, other) => {
                let sql = match ids {
                    Ids::OfTheStore => format!("SELECT number FROM {other} WHERE id = ?1"),
                    Ids::OfTheFile => format!(
                        "SELECT o.number FROM {other} o JOIN temp.own_{other} i ON i.old = o.id WHERE i.new = ?1"
                    ),
                };
                let number: i64 = db.query_row(&sql, [lead], |r| r.get(0)).ok()?;
                Some(format!("a {called} of {} {number}", known(other)?.called))
            }
        });
        named.unwrap_or_else(|| format!("a {called}"))
    }
}

/// Whose ids a row has while it is named.
#[derive(Debug, Clone, Copy)]
pub(super) enum Ids {
    OfTheStore,
    /// Those that `each` counts from 1, while the store is still the one that it reads.
    OfTheFile,
}

pub(super) fn known(name: &str) -> Option<&'static Table> {
    GOES.iter().find(|table| table.name == name)
}

/// The columns that are in a file, each with its value.
pub(super) type Row = Vec<(&'static str, Col, Value)>;

fn counted() -> impl Iterator<Item = &'static str> {
    let is_counted = |table: &&Table| table.columns.iter().any(|(_, col)| *col == Own);
    GOES.iter().filter(is_counted).map(|table| table.name)
}

/// Gives out every row of a worksite, with the ids that only this store uses counted from 1.
pub(super) fn each(
    db: &Connection,
    worksite: &WorksiteKey,
    mut give: impl FnMut(&'static Table, Row) -> Result<()>,
) -> Result<()> {
    for name in counted() {
        db.execute_batch(&format!(
            "DROP TABLE IF EXISTS temp.own_{name};
             CREATE TEMP TABLE own_{name} (old INTEGER PRIMARY KEY, new INTEGER NOT NULL)"
        ))?;
    }
    // A table whose rows are found by those of another one comes after it.
    for table in GOES.iter().filter(|table| table.columns[0] == ("id", Own)) {
        let Table { name, which, .. } = table;
        let sql = format!(
            "INSERT INTO temp.own_{name} (old, new)
             SELECT t.id, row_number() OVER (ORDER BY t.id) FROM {name} t WHERE {which}"
        );
        // Not every one of them names the folder.
        let mut fill = db.prepare(&sql)?;
        match fill.parameter_count() {
            0 => fill.execute([])?,
            _ => fill.execute([worksite.as_str()])?,
        };
    }
    let stand_in = StandIn::find(db, worksite)?;
    let instead = stand_in.as_ref().map(|it| it.agent.as_str());
    for table in GOES {
        let along: Vec<_> = along(table).collect();
        let values: Vec<String> = along
            .iter()
            .map(|(name, col)| match col {
                Own => format!("(SELECT new FROM temp.own_{} WHERE old = t.{name})", table.name),
                To(other) => format!("(SELECT new FROM temp.own_{other} WHERE old = t.{name})"),
                UpTo(other) => format!(
                    "iif(t.{name} IS NULL, NULL, COALESCE((SELECT new FROM temp.own_{other} WHERE old <= t.{name}
                                                           ORDER BY old DESC LIMIT 1), 0))"
                ),
                // The id is one that was minted here, so it needs no quoting.
                Agent => match instead {
                    Some(it) => format!(
                        "iif(t.{name} IN (SELECT agent FROM temp.strangers), '{it}', t.{name})"
                    ),
                    None => format!("t.{name}"),
                },
                _ => format!("t.{name}"),
            })
            .collect();
        let sql = format!(
            "SELECT {} FROM {} t WHERE {} ORDER BY {}",
            values.join(", "),
            table.name,
            table.which,
            table.order
        );
        let mut query = db.prepare(&sql)?;
        let mut rows = match query.parameter_count() {
            0 => query.query([])?,
            _ => query.query([worksite.as_str()])?,
        };
        while let Some(r) = rows.next()? {
            let mut row = Row::with_capacity(along.len());
            let mut is_whole = true;
            for (at, (name, col)) in along.iter().enumerate() {
                match r.get(at) {
                    Ok(value) => row.push((*name, *col, value)),
                    // A text that is none.
                    Err(_) => is_whole = false,
                }
            }
            if !is_whole {
                return Err(super::not_ours(&table.name(
                    db,
                    table.lead_of(&row),
                    Ids::OfTheFile,
                )));
            }
            give(table, row)?;
        }
        if let Some(row) = stand_in.as_ref().and_then(|it| it.row(table)) {
            give(table, row)?;
        }
    }
    Ok(())
}

/// The columns of a table that are in a file.
fn along(table: &Table) -> impl Iterator<Item = &(&'static str, Col)> {
    let is_along = |(_, col): &&(&str, Col)| !matches!(col, Worksite | Now | Stays(_));
    table.columns.iter().filter(is_along)
}

/// A Foreman may file and write in other worksites. Those stay, and what it wrote needs an author: one closed Foreman
/// stands for all of them.
struct StandIn {
    floor: FloorId,
    agent: AgentId,
    line: i64,
    at: i64,
}

const STAND_IN: &str = "It stands for Foremen of other worksites that wrote here.";

impl StandIn {
    fn find(db: &Connection, worksite: &WorksiteKey) -> Result<Option<Self>> {
        db.execute_batch(
            "DROP TABLE IF EXISTS temp.strangers; CREATE TEMP TABLE strangers (agent TEXT PRIMARY KEY)",
        )?;
        for table in GOES {
            for (name, _) in table.columns.iter().filter(|(_, col)| *col == Agent) {
                let Table {
                    name: of, which, ..
                } = table;
                db.execute(
                    &format!(
                        "INSERT OR IGNORE INTO temp.strangers SELECT t.{name} FROM {of} t
                         WHERE t.{name} IS NOT NULL AND {which} AND t.{name} NOT IN (
                             SELECT a.id FROM agents a JOIN floors d ON d.id = a.floor_id WHERE d.worksite = ?1)"
                    ),
                    [worksite.as_str()],
                )?;
            }
        }
        let first: Option<String> =
            db.query_row("SELECT MIN(agent) FROM temp.strangers", [], |r| r.get(0))?;
        let Some(first) = first else {
            return Ok(None);
        };
        // The same each time that this worksite is written out, and another one for each worksite, so that two of them
        // can go to the same store.
        let sum = Sha256::digest(format!("{}\n{first}", worksite.as_str()));
        let half = |at: usize| u64::from_be_bytes(sum[at..at + 8].try_into().expect("8 bytes"));
        Ok(Some(Self {
            floor: FloorId::mint(half(0)),
            agent: AgentId::mint(half(8)),
            line: db.query_row(
                "SELECT COALESCE(MAX(new), 0) + 1 FROM temp.own_conversations",
                [],
                |r| r.get(0),
            )?,
            at: db.query_row(
                "SELECT added_at FROM worksites WHERE key = ?1",
                [worksite.as_str()],
                |r| r.get(0),
            )?,
        }))
    }

    /// What it has in a table, as if it were there.
    fn row(&self, table: &Table) -> Option<Row> {
        let text = |text: &str| Value::Text(text.to_owned());
        let at = Value::Integer(self.at);
        let has = match table.name {
            "floors" => vec![
                ("id", text(self.floor.as_str())),
                ("created_at", at.clone()),
                ("ended_at", at),
            ],
            "agents" => vec![
                ("id", text(self.agent.as_str())),
                ("kind", text("foreman")),
                ("floor_id", text(self.floor.as_str())),
                ("created_at", at),
                ("closed_note", text(STAND_IN)),
            ],
            // Each agent has its direct line.
            "conversations" => vec![
                ("id", Value::Integer(self.line)),
                ("agent_id", text(self.agent.as_str())),
                ("description", text("")),
                ("created_at", at),
                ("read_through", Value::Integer(0)),
            ],
            _ => return None,
        };
        let value = |name| has.iter().find(|(known, _)| *known == name);
        Some(
            along(table)
                .map(|(name, col)| {
                    (
                        *name,
                        *col,
                        value(*name).map_or(Value::Null, |v| v.1.clone()),
                    )
                })
                .collect(),
        )
    }
}

/// The highest id that each table has ever given out.
#[derive(Default)]
pub(super) struct Newest(HashMap<&'static str, i64>);

pub(super) fn newest(db: &Connection) -> Result<Newest> {
    let mut found = HashMap::new();
    for name in counted() {
        let there: i64 = db.query_row(
            &format!("SELECT COALESCE(MAX(id), 0) FROM {name}"),
            [],
            |r| r.get(0),
        )?;
        let given: Option<i64> = db
            .query_row(
                "SELECT seq FROM sqlite_sequence WHERE name = ?1",
                [name],
                |r| r.get(0),
            )
            .optional()?;
        found.insert(name, there.max(given.unwrap_or(0)));
    }
    Ok(Newest(found))
}

/// Writes a row that `each` gave out, with its ids after those that are there.
pub(super) fn insert(
    tx: &Transaction<'_>,
    table: &Table,
    row: Row,
    worksite: &WorksiteKey,
    newest: &Newest,
    now: i64,
) -> rusqlite::Result<()> {
    let after = |other: &str| newest.0.get(other).copied().unwrap_or(0);
    let mut names = Vec::with_capacity(table.columns.len());
    let mut values = Vec::with_capacity(table.columns.len());
    for (name, col, value) in row {
        names.push(name);
        values.push(match (col, value) {
            // The start is the start in every store.
            (UpTo(_), Value::Integer(0)) => Value::Integer(0),
            (Own, Value::Integer(id)) => Value::Integer(id + after(table.name)),
            (To(other) | UpTo(other), Value::Integer(id)) => Value::Integer(id + after(other)),
            (_, value) => value,
        });
    }
    for (name, col) in table.columns {
        match col {
            Worksite => values.push(Value::Text(worksite.as_str().to_owned())),
            Now => values.push(Value::Integer(now)),
            _ => continue,
        }
        names.push(name);
    }
    let places = vec!["?"; names.len()].join(", ");
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({places})",
        table.name,
        names.join(", ")
    );
    tx.prepare_cached(&sql)?.execute(params_from_iter(values))?;
    Ok(())
}

/// Takes the bytes out of a row that has some, and leaves how many there are.
pub(super) fn take_bytes(row: &mut Row) -> Option<Vec<u8>> {
    let (_, _, value) = row.iter_mut().find(|(_, col, _)| *col == Bytes)?;
    let size = match value {
        Value::Blob(bytes) => i64::try_from(bytes.len()).ok()?,
        _ => return None,
    };
    match std::mem::replace(value, Value::Integer(size)) {
        Value::Blob(bytes) => Some(bytes),
        _ => None,
    }
}

/// The place for the bytes that come after a row, and how many it says there are.
pub(super) fn awaits_bytes(row: &mut Row) -> Option<(u64, &mut Value)> {
    let (_, _, value) = row.iter_mut().find(|(_, col, _)| *col == Bytes)?;
    match value {
        Value::Integer(size) => Some((u64::try_from(*size).ok()?, value)),
        _ => None,
    }
}

/// Nothing when it has a value that no column has.
pub(super) fn to_json(row: Row) -> Option<Map<String, Json>> {
    row.into_iter()
        .map(|(name, _, value)| {
            let value = match value {
                Value::Null => Json::Null,
                Value::Integer(n) => n.into(),
                Value::Text(text) => text.into(),
                Value::Real(_) | Value::Blob(_) => return None,
            };
            Some((name.to_owned(), value))
        })
        .collect()
}

/// Nothing when it has a column that no file has, or a value that no column has.
///
/// A migration that renames a column which goes along has to say here what it was called in an older file.
pub(super) fn from_json(table: &'static Table, row: Map<String, Json>) -> Option<Row> {
    row.into_iter()
        .map(|(name, value)| {
            let (name, col) = table.columns.iter().find(|(known, _)| *known == name)?;
            let lowest = i64::from(*col == Own);
            let most = match col {
                Worksite | Now | Stays(_) => return None,
                Same | Agent => MOST_TIME,
                _ => MOST,
            };
            let value = match value {
                Json::Null => Value::Null,
                Json::String(text) => Value::Text(text),
                Json::Number(n) => {
                    let n = n.as_i64().filter(|n| (lowest..=most).contains(n))?;
                    Value::Integer(n)
                }
                _ => return None,
            };
            Some((*name, *col, value))
        })
        .collect()
}
