//! What Hopper and its agents made in the repositories of a person, and who used it last. No client is shown this,
//! so nothing is announced.

use crate::worksites::INACTIVE;
use crate::{Result, Store, unreadable};
use hopper_domain::leftovers::{Change, Thing, Touch};
use rusqlite::{Row, params};

/// Something that Hopper or an agent made and that was there when git was last asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leftover {
    pub repository: String,
    pub thing: Thing,
    pub made_at: i64,
    pub touched_at: i64,
    /// It belongs to an open job, or it is a worktree and the session that used it last still runs.
    pub in_use: bool,
}

fn words(thing: &Thing) -> (&'static str, &str) {
    match thing {
        Thing::Branch(name) => ("branch", name),
        Thing::Worktree(path) => ("worktree", path),
        Thing::Kept(name) => ("kept", name),
    }
}

fn read(r: &Row<'_>) -> rusqlite::Result<(String, String, Leftover)> {
    let leftover = Leftover {
        repository: r.get(0)?,
        thing: Thing::Kept(String::new()),
        made_at: r.get(3)?,
        touched_at: r.get(4)?,
        in_use: r.get(5)?,
    };
    Ok((r.get(1)?, r.get(2)?, leftover))
}

impl Store {
    /// Writes down what happened, oldest first. A touch of something that nobody of ours made is passed over.
    pub fn touched(&self, touches: &[Touch]) -> Result<()> {
        self.write(|tx| {
            // After a restore the store may not know a session or a job that a hook names.
            let mut made = tx.prepare_cached(
                "INSERT INTO leftovers (repository, kind, name, job_id, session_id, made_at, touched_at)
                 VALUES (?1, ?2, ?3, (SELECT id FROM jobs WHERE id = ?4),
                         (SELECT id FROM sessions WHERE id = ?5), ?6, ?6)
                 ON CONFLICT DO UPDATE SET job_id = excluded.job_id, session_id = excluded.session_id,
                     made_at = excluded.made_at, touched_at = excluded.touched_at",
            )?;
            let mut used = tx.prepare_cached(
                "UPDATE leftovers SET job_id = COALESCE((SELECT id FROM jobs WHERE id = ?4), job_id),
                     session_id = COALESCE((SELECT id FROM sessions WHERE id = ?5), session_id),
                     touched_at = MAX(touched_at, ?6)
                 WHERE repository = ?1 AND kind = ?2 AND name = ?3",
            )?;
            let mut gone = tx.prepare_cached(
                "DELETE FROM leftovers WHERE repository = ?1 AND kind = ?2 AND name = ?3",
            )?;
            for touch in touches {
                let (kind, name) = words(&touch.thing);
                let job = touch.job.as_ref().map(|id| id.as_str());
                let session = touch.session.as_ref().map(|id| id.as_str());
                let who = params![touch.repository, kind, name, job, session, touch.at];
                match touch.change {
                    Change::Made => made.execute(who)?,
                    Change::Touched => used.execute(who)?,
                    Change::Gone => gone.execute(params![touch.repository, kind, name])?,
                };
            }
            Ok(())
        })
    }

    /// All of it by repository. Worktrees come first, since they hold branches.
    pub fn leftovers(&self) -> Result<Vec<Leftover>> {
        self.read(|db| {
            // What an inactive worksite left stays as it is.
            let mut query = db.prepare_cached(&format!(
                "SELECT l.repository, l.kind, l.name, l.made_at, l.touched_at,
                     EXISTS (SELECT 1 FROM jobs b JOIN floors d ON d.id = b.floor_id
                             WHERE b.closed_at IS NULL AND d.ended_at IS NULL
                               AND ((l.kind = 'worktree' AND b.copy_path = l.name)
                                 OR (l.kind = 'branch' AND b.copy_branch = l.name)))
                     OR (l.kind = 'worktree' AND EXISTS (
                         SELECT 1 FROM sessions s WHERE s.id = l.session_id AND s.ended_at IS NULL))
                     OR EXISTS (SELECT 1 FROM jobs b JOIN floors d ON d.id = b.floor_id
                                WHERE b.id = l.job_id AND d.worksite IN {INACTIVE})
                     OR EXISTS (SELECT 1 FROM sessions s JOIN agents a ON a.id = s.agent_id
                                JOIN floors d ON d.id = a.floor_id
                                WHERE s.id = l.session_id AND d.worksite IN {INACTIVE})
                 FROM leftovers l ORDER BY l.repository, l.kind DESC, l.name"
            ))?;
            let rows = query.query_map([], read)?;
            rows.map(|row| {
                let (kind, name, mut leftover) = row?;
                leftover.thing = match kind.as_str() {
                    "branch" => Thing::Branch(name),
                    "worktree" => Thing::Worktree(name),
                    "kept" => Thing::Kept(name),
                    _ => return Err(unreadable("a leftover")),
                };
                Ok(leftover)
            })
            .collect()
        })
    }
}
