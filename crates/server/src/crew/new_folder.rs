//! Another folder for a worksite, whose repository the person moved or renamed. Decision 132 has the reasons and the
//! order, and what is left when the server dies between two steps.

use super::{Crew, lock, session_of};
use crate::answer::ApiError;
use crate::machine::{Ours, Recognised};
use crate::now;
use crate::settings::SettingsFile;
use hopper_domain::leftovers::Thing;
use hopper_domain::worksite::{Kin, OpenCopy, check_new_folder, check_work_comes_along};
use hopper_domain::{AgentId, Caller, FloorId, Refusal, WorksiteKey, printable_line};
use hopper_protocol::{ChangeFolder, FolderKin, FolderLook, Person, Worksite};
use hopper_store::{AgentRecord, NewFolder, StoreError, taken_by};
use std::fs::canonicalize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How far a change has come. A server that dies there leaves this much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reached {
    CopiesConnected,
    SettingsWritten,
    Committed,
    SettingsTidied,
}

/// What was found out about a new folder.
struct Seen {
    open: Vec<AgentRecord>,
    kin: Kin,
    /// The main checkout of the repository that the new folder is in.
    main: Option<String>,
    were: Vec<String>,
    /// The checkout of the foreman, when it stays with the other repository.
    left_checkout: Option<String>,
}

impl Seen {
    fn jobs(&self) -> Vec<OpenCopy<'_>> {
        let mut jobs = Vec::new();
        for record in &self.open {
            if let Person::Operator { job, .. } = &record.person {
                let copy = record.copy.as_ref();
                jobs.push(OpenCopy {
                    job: &job.name,
                    is_there: copy.is_none_or(|copy| Path::new(&copy.path).is_dir()),
                });
            }
        }
        jobs
    }
}

fn floor_of(open: &[AgentRecord]) -> Option<&FloorId> {
    open.iter().find_map(|record| match &record.person {
        Person::Foreman { floor_id, .. } => Some(floor_id),
        _ => None,
    })
}

fn copies_of(open: &[AgentRecord]) -> Vec<PathBuf> {
    let copies = open.iter().filter_map(|record| record.copy.as_ref());
    copies.map(|copy| PathBuf::from(&copy.path)).collect()
}

impl Crew {
    /// What it would mean to have a worksite in this folder, or why it cannot be.
    pub fn look_at_folder(
        &self,
        who: &Caller,
        (worksite, folder): (&WorksiteKey, &WorksiteKey),
        settings: &SettingsFile,
    ) -> Result<FolderLook, ApiError> {
        let seen = self.see(who, (worksite, folder), settings)?;
        check_work_comes_along(seen.kin, &seen.jobs())?;
        let runs = seen.open.iter().filter(|it| session_of(it).is_some());
        Ok(FolderLook {
            kin: match seen.kin {
                Kin::Same => FolderKin::Same,
                Kin::Clone => FolderKin::Clone,
                Kin::Unknown | Kin::Stranger => FolderKin::Unknown,
            },
            restarts: runs.map(|record| record.person.clone()).collect(),
            new_checkout: seen.left_checkout.is_some(),
        })
    }

    /// Has a worksite in another folder from now on, with all that is its own. Each agent that runs is restarted once.
    pub fn change_folder(
        self: &Arc<Self>,
        who: &Caller,
        wanted: &ChangeFolder,
        settings: &SettingsFile,
    ) -> Result<Worksite, ApiError> {
        self.change_folder_by_steps(who, wanted, settings, &|_| {})
    }

    /// `reached` hears of each step that is done.
    pub(super) fn change_folder_by_steps(
        self: &Arc<Self>,
        who: &Caller,
        wanted: &ChangeFolder,
        settings: &SettingsFile,
        reached: &dyn Fn(Reached),
    ) -> Result<Worksite, ApiError> {
        self.store
            .check_new_folder(who, &wanted.worksite, &wanted.folder)?;
        let changed = self.placing(settings, || {
            let open = self.store.agents(Some(&wanted.worksite), false)?;
            let mut open: Vec<AgentId> = open.into_iter().map(|record| record.id).collect();
            open.sort();
            let mut changed = None;
            self.all_alone(&open, &mut || {
                changed = Some(self.take_along(who, wanted, settings, reached)?);
                Ok(())
            })?;
            changed.ok_or_else(|| ApiError::internal("a folder was not changed"))
        })?;
        self.finish_asked();
        Ok(changed)
    }

    /// Runs `work` while no other worksite is added or gets another folder. What an earlier change left in the settings
    /// is gone by then, or it would count for whoever gets that folder next.
    pub fn placing<T>(
        &self,
        settings: &SettingsFile,
        work: impl FnOnce() -> Result<T, ApiError>,
    ) -> Result<T, ApiError> {
        let _placing = lock(&self.placing);
        self.tidy(settings)?;
        work()
    }

    /// Takes away the settings of the folders that worksites have left.
    pub fn tidy_settings(&self, settings: &SettingsFile) -> Result<(), ApiError> {
        self.placing(settings, || Ok(()))
    }

    fn tidy(&self, settings: &SettingsFile) -> Result<(), ApiError> {
        for folder in self.store.folders_with_settings()? {
            settings.forget(&folder)?;
            self.store.settings_gone(&folder)?;
        }
        Ok(())
    }

    /// Runs `work` while nothing else happens to any of these agents.
    fn all_alone(
        &self,
        agents: &[AgentId],
        work: &mut dyn FnMut() -> Result<(), ApiError>,
    ) -> Result<(), ApiError> {
        match agents.split_first() {
            None => work(),
            Some((agent, others)) => self.alone(agent, || self.all_alone(others, work)),
        }
    }

    /// Finds out about the new folder. Changes nothing.
    fn see(
        &self,
        who: &Caller,
        (worksite, folder): (&WorksiteKey, &WorksiteKey),
        settings: &SettingsFile,
    ) -> Result<Seen, ApiError> {
        self.store.check_new_folder(who, worksite, folder)?;
        let (old, new) = (Path::new(worksite.as_str()), Path::new(folder.as_str()));
        if !new.is_dir() {
            return Err(ApiError::invalid(format!(
                "there is no folder {}: give the folder where the repository is now",
                printable_line(folder.as_str())
            )));
        }
        // One folder can have two paths, through a link.
        let real = canonicalize(new).ok();
        let is_here = |it: &Worksite| {
            let its = canonicalize(it.key.as_str()).ok();
            it.key != *worksite && its.is_some() && its == real
        };
        for (all, is_inactive) in [
            (self.store.worksites()?, false),
            (self.store.inactive_worksites()?, true),
        ] {
            if let Some(other) = all.iter().find(|it| is_here(it)) {
                return Err(taken_by(other, is_inactive).into());
            }
        }

        let open = self.store.agents(Some(worksite), false)?;
        let leftovers = self.store.leftovers()?;
        let in_it = leftovers
            .iter()
            .filter(|one| old.starts_with(&one.repository));
        let known = in_it.clone().filter_map(|one| match &one.thing {
            Thing::Worktree(path) => Some(PathBuf::from(path)),
            Thing::Branch(_) | Thing::Kept(_) => None,
        });
        let ours = Ours {
            open: &copies_of(&open),
            known: &known.collect::<Vec<_>>(),
            floor: floor_of(&open),
        };
        let found = self.machine.recognise(worksite, folder, &ours);
        let Recognised {
            kin,
            mut were,
            checkout,
        } = found.map_err(Refusal::invalid)?;
        let main = self.machine.repository(folder).ok();
        // Without a working copy that names it, the old place is known from what was noted of it. On a disk that does
        // not tell letters apart by their case, a folder of another name can be the same one.
        let real_main = main.as_ref().and_then(|main| canonicalize(main).ok());
        for one in in_it {
            let now = canonicalize(&one.repository).ok();
            if (now.is_none() || now == real_main) && !were.contains(&one.repository) {
                were.push(one.repository.clone());
            }
        }
        let set = settings.now().copies.remove(worksite);
        let kept_in = set.and_then(|set| set.folder).map(PathBuf::from);
        let moved_along = |kept: &PathBuf| {
            !kept.exists()
                && (kept.starts_with(old) || were.iter().any(|main| kept.starts_with(main)))
        };
        if let Some(kept) = kept_in.filter(moved_along) {
            return Err(Refusal::conflict(format!(
                "the settings have the working copies of this worksite in {}, which was moved too: set another folder \
                 for them first",
                printable_line(&kept.display().to_string())
            ))
            .into());
        }
        let left_checkout = checkout.filter(|_| kin != Kin::Same);
        Ok(Seen {
            open,
            kin,
            main,
            were,
            left_checkout: left_checkout.map(|path| path.display().to_string()),
        })
    }

    /// The caller has every open agent to itself.
    fn take_along(
        &self,
        who: &Caller,
        wanted: &ChangeFolder,
        settings: &SettingsFile,
        reached: &dyn Fn(Reached),
    ) -> Result<Worksite, ApiError> {
        let (old, new) = (&wanted.worksite, &wanted.folder);
        let seen = self.see(who, (old, new), settings)?;
        check_new_folder(seen.kin, &seen.jobs(), wanted.sure)?;
        let mut noted = Vec::new();
        if seen.open.iter().any(|record| session_of(record).is_some()) {
            self.machine.wake().map_err(ApiError::unavailable)?;
        }
        for record in &seen.open {
            let runs = session_of(record).map(|session| self.machine.note(session));
            noted.push((record.id.clone(), runs.transpose()?));
        }
        let other_repository = match seen.left_checkout {
            Some(_) => self.machine.repository(old).ok(),
            None => None,
        };

        self.machine
            .reconnect(new, &copies_of(&seen.open))
            .map_err(Refusal::conflict)?;
        reached(Reached::CopiesConnected);

        let (mut before, mut refused) = (None, None);
        let last = || match settings.take_over(old, new) {
            Ok(it) => {
                before = Some(it);
                reached(Reached::SettingsWritten);
                Ok(())
            }
            Err(why) => {
                refused = Some(why);
                Err(StoreError::Broken("the settings were not written".into()))
            }
        };
        let change = NewFolder {
            worksite: old,
            folder: new,
            label: wanted.label.as_deref(),
            open: &noted,
            repository: seen.main.as_deref().map(|main| (main, &seen.were[..])),
            left_checkout: seen.left_checkout.as_deref(),
        };
        let changed = match self.store.change_folder(who, &change, last, now()) {
            Ok(changed) => changed,
            Err(why) => {
                if let Some(before) = before {
                    settings.put_back(before).map_err(ApiError::internal)?;
                }
                return Err(refused.unwrap_or_else(|| why.into()));
            }
        };
        reached(Reached::Committed);

        // From here on it is done. What fails now is tried again, so nobody is told that nothing was changed.
        let restarts = noted.into_iter().filter(|(_, runs)| runs.is_some());
        lock(&self.unfinished).extend(restarts.map(|(agent, _)| (agent, None)));
        if let (Some(repository), Some(path)) = (other_repository, seen.left_checkout) {
            self.note_left_checkout(&repository, path);
        }
        if let Err(why) = self.tidy(settings) {
            let (line, reason) = why.told();
            eprintln!(
                "hopper: old settings of a worksite stay for now: {}",
                reason.unwrap_or(line)
            );
        }
        reached(Reached::SettingsTidied);
        Ok(changed)
    }
}
