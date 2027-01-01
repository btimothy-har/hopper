//! Clears away what agents leave behind in a person's repository: branches and worktrees that nobody used for a while.
//!
//! Only what the store knows to be made by Hopper or an agent is ever looked at. Whatever is in doubt stays.

use crate::clock::now;
use crate::crew::Crew;
use crate::log::Log;
use crate::settings::SettingsFile;
use hopper_domain::leftovers::{Change, Thing, Touch, is_left_over};
use hopper_domain::{FloorId, JobId, SessionId, WorksiteKey};
use hopper_host::git::{Cleared, Removed};
use hopper_store::{CopyRecord, Leftover, StoreError};
use std::collections::HashSet;
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

const EVERY: Duration = Duration::from_secs(60 * 60);
/// How many days the last commit of a deleted branch is kept, as long as a patch.
const KEPT_DAYS: u32 = 30;

/// Looks every hour. 0 days keeps everything.
///
/// The server does not wait for a look when it stops, since git may be waiting for a remote. So this holds on to
/// nothing, or the store could not be closed.
pub(crate) fn keep_clearing(
    crew: Weak<Crew>,
    settings: Arc<SettingsFile>,
    log: Arc<Log>,
    stopping: watch::Receiver<bool>,
) {
    std::thread::spawn(move || {
        let mut left = Duration::ZERO;
        let mut known = HashSet::new();
        while !*stopping.borrow() {
            if left.is_zero() {
                let wrong: HashSet<String> = clear(&crew, settings.now().leftover_days, now())
                    .into_iter()
                    .collect();
                // What goes on being wrong is said once.
                for why in wrong.difference(&known) {
                    log.failed("clearing leftovers", why);
                }
                known = wrong;
                left = EVERY;
            }
            let nap = left.min(Duration::from_secs(1));
            std::thread::sleep(nap);
            left -= nap;
        }
    });
}

/// Answers with what went wrong. Those things stay, and are looked at again the next time. A server that stops in the
/// middle ends this.
pub(crate) fn clear(crew: &Weak<Crew>, days: u32, at: i64) -> Vec<String> {
    let Some(running) = crew.upgrade() else {
        return Vec::new();
    };
    let all = running
        .take_records()
        .and_then(|()| running.store.leftovers().map_err(words));
    let machine = Arc::clone(&running.machine);
    drop(running);
    let all = match all {
        Ok(all) => all,
        Err(why) => return vec![why],
    };
    let mut wrong = Vec::new();
    for here in all.chunk_by(|a, b| a.repository == b.repository) {
        let repository = &here[0].repository;
        let things: Vec<(Thing, i64)> = here
            .iter()
            .map(|one| (one.thing.clone(), one.made_at))
            .collect();
        let missing = match machine.missing(repository, &things) {
            Ok(missing) => missing,
            Err(why) => {
                wrong.push(why);
                continue;
            }
        };
        for one in here {
            let Some(crew) = crew.upgrade() else {
                return wrong;
            };
            let done = if missing.contains(&one.thing) {
                crew.note(repository, None, &[(one.thing.clone(), Change::Gone)], at)
            } else {
                let is_old = is_left_over(one.touched_at, days_of(&one.thing, days), at);
                if one.in_use || !is_old {
                    continue;
                }
                crew.clear_away(one, days, at)
            };
            wrong.extend(done.err());
        }
    }
    wrong
}

fn days_of(thing: &Thing, days: u32) -> u32 {
    match thing {
        Thing::Kept(_) => KEPT_DAYS,
        Thing::Branch(_) | Thing::Worktree(_) => days,
    }
}

fn words(error: StoreError) -> String {
    error.to_string()
}

fn ms(time: SystemTime) -> i64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
}

impl Crew {
    /// Brings in what git's hooks recorded.
    fn take_records(&self) -> Result<(), String> {
        self.machine.take_records(&|touches| {
            let known = self.store.leftovers().map_err(words)?;
            let is_known = |touch: &Touch| {
                let same =
                    |one: &Leftover| one.repository == touch.repository && one.thing == touch.thing;
                known.iter().any(same)
            };
            let mut all = Vec::new();
            for touch in touches {
                // git tells of the old name only.
                let was_made = all.iter().any(|one: &Touch| {
                    one.repository == touch.repository && one.thing == touch.thing
                });
                if let (Thing::Branch(old), Change::Gone) = (&touch.thing, touch.change)
                    && (was_made || is_known(&touch))
                    && let Some(new) = self.machine.renamed(&touch.repository, old)
                {
                    all.push(Touch {
                        thing: Thing::Branch(new),
                        change: Change::Made,
                        ..touch.clone()
                    });
                }
                all.push(touch);
            }
            self.store.touched(&all).map_err(words)
        })
    }

    /// Writes down what Hopper did itself.
    fn note(
        &self,
        repository: &str,
        job: Option<&JobId>,
        changes: &[(Thing, Change)],
        at: i64,
    ) -> Result<(), String> {
        let touch = |(thing, change): &(Thing, Change)| Touch {
            repository: repository.to_owned(),
            thing: thing.clone(),
            change: *change,
            job: job.cloned(),
            session: None,
            at,
        };
        let touches: Vec<Touch> = changes.iter().map(touch).collect();
        self.store.touched(&touches).map_err(words)
    }

    fn clear_away(&self, one: &Leftover, days: u32, at: i64) -> Result<(), String> {
        // An agent may have come back to it since.
        self.take_records()?;
        if !self.store.leftovers().map_err(words)?.contains(one) {
            return Ok(());
        }
        let gone = (one.thing.clone(), Change::Gone);
        if let Thing::Kept(name) = &one.thing {
            self.machine.forget_kept(&one.repository, name)?;
            return self.note(&one.repository, None, &[gone], at);
        }
        let since = at - i64::from(days) * 24 * 60 * 60 * 1000;
        match self.machine.clear(&one.repository, &one.thing, since)? {
            Cleared::InUse => Ok(()),
            Cleared::Used(last) => {
                let used = (one.thing.clone(), Change::Touched);
                self.note(&one.repository, None, &[used], ms(last))
            }
            Cleared::Branch { kept } => {
                let kept = (Thing::Kept(kept), Change::Made);
                self.note(&one.repository, None, &[gone, kept], at)
            }
            Cleared::Worktree { branch } => {
                let branch = branch.map(|name| (Thing::Branch(name), Change::Made));
                let changes: Vec<_> = std::iter::once(gone).chain(branch).collect();
                self.note(&one.repository, None, &changes, at)
            }
        }
    }

    /// Notes the copy that was made for a job, so that it can be cleared away once nobody uses it. What cannot be
    /// noted is left alone for good, which is no reason not to start the job.
    pub(crate) fn note_copy(&self, worksite: &WorksiteKey, job: &JobId, copy: &CopyRecord) {
        let made = [
            (Thing::Branch(copy.branch.clone()), Change::Made),
            (Thing::Worktree(copy.path.clone()), Change::Made),
        ];
        if let Ok(repository) = self.machine.repository(worksite) {
            let _ = self.note(&repository, Some(job), &made, now());
        }
    }

    /// Notes the checkout of a foreman whose worksite is in another repository now, so that it is cleared away once
    /// nobody has used it for a while.
    pub(crate) fn note_left_checkout(&self, repository: &str, path: String) {
        let _ = self.note(
            repository,
            None,
            &[(Thing::Worktree(path), Change::Made)],
            now(),
        );
    }

    /// What a session needs in its environment so that git records what it makes. Nothing outside a repository.
    pub(crate) fn recording(
        &self,
        worksite: &WorksiteKey,
        job: Option<&JobId>,
        session: &SessionId,
        count: Option<&str>,
    ) -> Vec<(String, String)> {
        let repository = self.machine.repository(worksite);
        repository
            .and_then(|repository| self.machine.recording(&repository, job, session, count))
            .unwrap_or_default()
    }

    /// Removes the copy of a job that closes, and its branch once that has landed. Says what became of them.
    pub(crate) fn close_copy(
        &self,
        worksite: &WorksiteKey,
        job: &JobId,
        copy: &CopyRecord,
    ) -> String {
        let repository = self.machine.repository(worksite).unwrap_or_default();
        // Without these the copy's own branch still goes, and any other stays.
        let _ = self.take_records();
        let known = self.store.leftovers().unwrap_or_default();
        let is_ours = |name: &str| {
            let thing = Thing::Branch(name.to_owned());
            known
                .iter()
                .any(|one| one.repository == repository && one.thing == thing)
        };
        let (removed, deleted) = match self.machine.close_copy(worksite, copy, &is_ours) {
            Ok(done) => done,
            Err(why) => return why,
        };
        // The days start when the job closes.
        let mut changes = vec![(Thing::Branch(copy.branch.clone()), Change::Touched)];
        if !removed.kept {
            changes.push((Thing::Worktree(copy.path.clone()), Change::Gone));
        }
        changes.extend(
            removed
                .new_branch
                .map(|name| (Thing::Branch(name), Change::Made)),
        );
        let unfinished = removed.subagents.into_iter();
        changes.extend(unfinished.map(|name| (Thing::Branch(name), Change::Touched)));
        for (branch, kept) in deleted {
            changes.push((Thing::Branch(branch), Change::Gone));
            changes.push((Thing::Kept(kept), Change::Made));
        }
        let _ = self.note(&repository, Some(job), &changes, now());
        removed.line
    }

    /// Removes a floor's own checkout. One that has to stay is cleared away later.
    pub(crate) fn close_floor_folder(
        &self,
        worksite: &WorksiteKey,
        floor: &FloorId,
    ) -> Option<String> {
        let removed = self.machine.remove_floor_folder(worksite, floor)?;
        let Removed {
            path,
            line,
            kept,
            new_branch,
            ..
        } = removed;
        let left = kept.then(|| Thing::Worktree(path.display().to_string()));
        let left = left.into_iter().chain(new_branch.map(Thing::Branch));
        let changes: Vec<_> = left.map(|thing| (thing, Change::Made)).collect();
        if let Ok(repository) = self.machine.repository(worksite) {
            let _ = self.note(&repository, None, &changes, now());
        }
        Some(line)
    }
}
