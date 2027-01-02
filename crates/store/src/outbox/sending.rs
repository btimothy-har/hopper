//! What whoever runs the commands asks of the store. That a command starts is committed before it is handed out, and
//! nothing here hands it out a second time.
//!
//! A text is known by its row here, since its worksite may get another folder while the command runs.

use super::{Found, find_by, read};
use crate::worksites::{self, INACTIVE};
use crate::{Result, Store, unreadable};
use hopper_domain::outbox::{Action, By, Outcome, STOP_FOR, Stage, Unsure};
use hopper_domain::{Actor, Refusal};
use hopper_protocol::for_the_command;
use rusqlite::{Connection, Transaction, params};

/// An approved text whose command has not started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueText {
    pub text: i64,
    /// Which of its approvals it is.
    pub approval: u32,
    /// From when on it can be started. Until then the person can stop it.
    pub at: i64,
}

/// What to run now, once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToSend {
    /// For a shell.
    pub command: String,
    /// All that the command gets on its standard input, with the last line that is true of it.
    pub input: String,
}

fn by_row(db: &Connection, text: i64) -> Result<Found> {
    find_by(db, "WHERE x.id = ?1", [text])?
        .ok_or_else(|| Refusal::not_found("there is no such text").into())
}

/// Ends what goes on with every text that was approved or being sent, when nobody goes on with it.
pub(crate) fn interrupt_all(tx: &Transaction<'_>, because: Unsure, now: i64) -> Result<()> {
    for (id, standing) in read::standings(tx, "ORDER BY x.id", [])? {
        if matches!(
            standing.stage,
            Stage::Approved { .. } | Stage::Sending { .. }
        ) {
            let mut found = by_row(tx, id)?;
            found.act(tx, By::Hopper, Action::Interrupt { because }, now)?;
            found.tell(tx, &Actor::Program, now)?;
        }
    }
    Ok(())
}

impl Store {
    /// The approved texts that wait for their start, the earliest first. One of an inactive worksite is not among them.
    pub fn due_texts(&self) -> Result<Vec<DueText>> {
        self.read(|db| {
            let which = format!("WHERE x.worksite NOT IN {INACTIVE}");
            let all = read::standings(db, &which, [])?.into_iter();
            let due = all.filter_map(|(text, standing)| match standing.stage {
                Stage::Approved { at } => Some(DueText {
                    text,
                    approval: standing.approvals,
                    at: at.saturating_add(STOP_FOR),
                }),
                _ => None,
            });
            let mut due: Vec<_> = due.collect();
            due.sort_by_key(|one| (one.at, one.text));
            Ok(due)
        })
    }

    /// Notes that the command of this approval starts, and answers with what to run. Without an answer there is nothing
    /// to run: the approval is too old, and the text waits for the person again.
    pub fn start_sending(&self, text: i64, approval: u32, now: i64) -> Result<Option<ToSend>> {
        self.write(|tx| {
            let mut found = by_row(tx, text)?;
            worksites::check_active(tx, found.worksite.as_str())?;
            found.act(tx, By::Hopper, Action::Start { approval }, now)?;
            if !matches!(found.standing.stage, Stage::Sending { .. }) {
                return Ok(None);
            }
            let version = found.standing.version;
            let content = read::content(tx, text, version)?;
            let is_edited: bool = tx
                .prepare_cached(
                    "SELECT author_kind = 'human' FROM outbox_versions WHERE text_id = ?1 AND number = ?2",
                )?
                .query_row(params![text, version], |r| r.get(0))?;
            Ok(Some(ToSend {
                input: for_the_command(&content, is_edited)
                    .map_err(|_| unreadable("a version of a text"))?,
                command: content.command,
            }))
        })
    }

    /// Notes what came of a command that was started, and says so in the ticket.
    pub fn end_sending(&self, text: i64, approval: u32, outcome: Outcome, now: i64) -> Result<()> {
        self.write(|tx| {
            let mut found = by_row(tx, text)?;
            let end = Action::End { approval, outcome };
            found.act(tx, By::Hopper, end, now)?;
            found.tell(tx, &Actor::Program, now)
        })
    }

    /// For when Hopper starts: nothing that was going on goes on. What was only approved waits for the person again, and
    /// of what was being sent nobody knows whether it was.
    pub fn interrupt_sendings(&self, now: i64) -> Result<()> {
        self.write(|tx| interrupt_all(tx, Unsure::CutOff, now))
    }
}
