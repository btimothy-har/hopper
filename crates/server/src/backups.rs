//! The daily backup and the other upkeep. It looks every hour, so a machine that slept through midnight or a disk that
//! was full is caught up with soon after.

use crate::attachments::Attachments;
use crate::clock::{DAY, day, is_day, now};
use crate::folders::make_folder;
use crate::log::Log;
use crate::records::Records;
use crate::settings::SettingsFile;
use hopper_store::Store;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

const EVERY: Duration = Duration::from_secs(60 * 60);
/// How long a client can be away and still be told what it missed, instead of reading everything again.
const CHANGES_KEPT: i64 = 7 * DAY;

/// A daily backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// Its UTC day, as `2026-12-24`.
    pub day: String,
    pub path: PathBuf,
}

/// The daily backups in a folder, oldest first.
pub fn kept(folder: &Path) -> Vec<Kept> {
    let mut found: Vec<Kept> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let day = name.strip_suffix(".db").filter(|day| is_day(day))?;
            Some(Kept {
                day: day.to_owned(),
                path: entry.path(),
            })
        })
        .collect();
    found.sort_by(|a, b| a.day.cmp(&b.day));
    found
}

/// Writes today's backup if there is none, and removes the oldest beyond `most`.
fn back_up(store: &Store, folder: &Path, most: u32, at: i64) -> Result<(), String> {
    if most == 0 {
        return Ok(());
    }
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    make_folder(folder)?;
    let today = day(at);
    let known = kept(folder);
    if known.iter().all(|kept| kept.day != today) {
        store
            .back_up(&folder.join(format!("{today}.db")))
            .map_err(|e| e.to_string())?;
    }
    // Only once today's is there, so that a disk that is full never costs an old backup.
    let known = kept(folder);
    for old in known.iter().take(known.len().saturating_sub(most)) {
        std::fs::remove_file(&old.path)
            .map_err(|e| format!("remove {}: {e}", old.path.display()))?;
    }
    Ok(())
}

pub(crate) async fn keep_up(
    store: Arc<Store>,
    folder: PathBuf,
    (attachments, records): (Arc<Attachments>, Arc<Records>),
    settings: Arc<SettingsFile>,
    log: Arc<Log>,
    mut stopping: watch::Receiver<bool>,
) {
    loop {
        let (store, folder) = (Arc::clone(&store), folder.clone());
        let (settings, attachments) = (Arc::clone(&settings), Arc::clone(&attachments));
        let records = Arc::clone(&records);
        let done = tokio::task::spawn_blocking(move || {
            let at = now();
            [
                (
                    "backup",
                    back_up(&store, &folder, settings.now().backups, at),
                ),
                (
                    "upkeep",
                    store
                        .prune_tokens(at)
                        .and_then(|()| store.prune_changes(at - CHANGES_KEPT))
                        .map_err(|e| e.to_string()),
                ),
                (
                    "clearing files away",
                    attachments.clear(&store, settings.now().leftover_days, at),
                ),
                (
                    "clearing records of checks away",
                    records.clear(settings.now().leftover_days, at),
                ),
            ]
        })
        .await;
        match done {
            Ok(done) => {
                for (what, result) in done {
                    if let Err(why) = result {
                        eprintln!("hopper: {what} failed: {why}");
                        log.failed(what, &why);
                    }
                }
            }
            Err(_) => log.failed("upkeep", "it panicked"),
        }
        tokio::select! {
            () = tokio::time::sleep(EVERY) => {}
            _ = stopping.wait_for(|stop| *stop) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hopper_host::PrivateFolder;

    #[test]
    fn there_is_one_backup_a_day_and_the_oldest_go() {
        let temporary = PrivateFolder::new().expect("make a folder");
        let folder = temporary.path().to_owned();
        let store = Store::open(&folder.join("hopper.db")).expect("open");
        let backups = folder.join("backups");
        let days = || -> Vec<String> { kept(&backups).into_iter().map(|k| k.day).collect() };
        back_up(&store, &backups, 0, 0).expect("none");
        assert!(!backups.exists());
        for n in 0..4 {
            back_up(&store, &backups, 3, n * DAY).expect("back up");
        }
        std::fs::write(backups.join("mine.db"), "x").expect("write");
        let written =
            || std::fs::metadata(backups.join("1970-01-04.db")).and_then(|m| m.modified());
        let first = written().expect("today's");
        back_up(&store, &backups, 3, 3 * DAY + 5).expect("the same day");
        assert_eq!(written().expect("today's"), first);
        assert_eq!(days(), ["1970-01-02", "1970-01-03", "1970-01-04"]);
        assert!(backups.join("mine.db").exists());

        // Today's cannot be written: the old ones stay.
        std::fs::create_dir(backups.join("1970-01-05.db.part")).expect("block");
        assert!(back_up(&store, &backups, 1, 4 * DAY).is_err());
        assert_eq!(days().len(), 3);
    }
}
