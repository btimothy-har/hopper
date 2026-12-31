//! The store from before an upgrade, in `backups/before-upgrade`. It is the only way back to an older version, so an
//! attempt that does not succeed leaves it as it was, and no step here is ever without a whole copy.
//!
//! An attempt copies into `before-upgrade.part`, names that `before-upgrade.new` once it is whole, and lets it take the
//! folder's place only when the new version runs. So a `.part` is rubbish. A `.new` that is found was left by an attempt
//! that was cut off, maybe after it had changed the store, and is then the only copy of the store from before it. It is
//! kept beside the others as `before-upgrade.cut-off`.

use crate::install::{copy, make_folder};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const KEPT: &str = "before-upgrade";

/// The copy that one attempt made.
pub(crate) struct Taken {
    backups: PathBuf,
    /// Where an earlier attempt's copy is now, if that one was cut off.
    pub(crate) cut_off: Option<PathBuf>,
}

/// The three files that SQLite may keep a store in, each with its copy in a folder.
pub(crate) fn store_files(store: &Path, folder: &Path) -> [(PathBuf, PathBuf); 3] {
    ["", "-wal", "-shm"].map(|ending| {
        let mut from = store.as_os_str().to_owned();
        from.push(ending);
        let from = PathBuf::from(from);
        let to = folder.join(from.file_name().expect("the store has a name"));
        (from, to)
    })
}

/// Copies the store of a stopped server, and leaves the backup that is there alone.
pub(crate) fn take(store: &Path, backups: &Path) -> Result<Taken, String> {
    make_folder(backups)?;
    let mut taken = Taken {
        backups: backups.to_owned(),
        cut_off: None,
    };
    let (part, new) = (taken.folder("part"), taken.copy());
    if new.exists() {
        let aside = taken.free_name();
        rename(&new, &aside)?;
        taken.cut_off = Some(aside);
    }
    remove_folder(&part)?;
    make_folder(&part)?;
    let written = store_files(store, &part)
        .iter()
        .filter(|(from, _)| from.exists())
        .try_for_each(|(from, to)| copy(from, to))
        .and_then(|()| sync(&part))
        .and_then(|()| rename(&part, &new))
        .and_then(|()| sync(backups));
    if let Err(why) = written {
        // What is left of it takes room that a full disk does not have.
        let _ = remove_folder(&part);
        return Err(why);
    }
    Ok(taken)
}

impl Taken {
    /// Where the copy is, until it is kept or dropped.
    pub(crate) fn copy(&self) -> PathBuf {
        self.folder("new")
    }

    /// Lets the copy take the place of the backup, now that the attempt has succeeded.
    pub(crate) fn keep(&self) -> Result<(), String> {
        let kept = self.backups.join(KEPT);
        let old = self.folder("old");
        remove_folder(&old)?;
        if kept.exists() {
            rename(&kept, &old)?;
        }
        rename(&self.copy(), &kept)?;
        sync(&self.backups)?;
        remove_folder(&old)
    }

    /// Takes the copy away again, once the store is as it was.
    pub(crate) fn discard(&self) -> Result<(), String> {
        let part = self.folder("part");
        // Renamed first, so that half of it is never taken for a whole one.
        rename(&self.copy(), &part)?;
        remove_folder(&part)
    }

    /// Where a cut-off attempt's copy goes. One that is there already may be the only one from before an upgrade, so
    /// none of them is ever written over.
    fn free_name(&self) -> PathBuf {
        let mut name = self.folder("cut-off");
        let mut n = 2;
        while name.exists() {
            name = self.folder(&format!("cut-off-{n}"));
            n += 1;
        }
        name
    }

    fn folder(&self, ending: &str) -> PathBuf {
        self.backups.join(format!("{KEPT}.{ending}"))
    }
}

fn rename(from: &Path, to: &Path) -> Result<(), String> {
    fs::rename(from, to).map_err(|e| format!("rename {} to {}: {e}", from.display(), to.display()))
}

/// Sees to it that the names in a folder are on the disk.
fn sync(folder: &Path) -> Result<(), String> {
    File::open(folder)
        .and_then(|file| file.sync_all())
        .map_err(|e| format!("write {}: {e}", folder.display()))
}

fn remove_folder(path: &Path) -> Result<(), String> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(format!("remove {}: {e}", path.display())),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A state folder of the test's own, which goes when the test does.
    struct State(PathBuf);

    impl State {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("hopper-backup-{}-{n}", std::process::id());
            let state = Self(std::env::temp_dir().join(name));
            make_folder(&state.0).expect("a folder");
            state.write("hopper.db", "store");
            state.write("backups/before-upgrade/hopper.db", "backup");
            state
        }

        fn write(&self, name: &str, text: &str) {
            let path = self.0.join(name);
            make_folder(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("write");
        }

        fn take(&self) -> Result<Taken, String> {
            take(&self.0.join("hopper.db"), &self.0.join("backups"))
        }

        /// Every file in the backups, with what it says.
        fn backups(&self) -> Vec<(String, String)> {
            let mut all = Vec::new();
            for folder in fs::read_dir(self.0.join("backups")).expect("list") {
                let folder = folder.expect("an entry").path();
                for file in fs::read_dir(&folder).expect("list") {
                    let file = file.expect("an entry").path();
                    let name = file.strip_prefix(self.0.join("backups")).expect("below");
                    let text = fs::read_to_string(&file).expect("read");
                    all.push((name.display().to_string(), text));
                }
            }
            all.sort();
            all
        }
    }

    impl Drop for State {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn files(of: &[(&str, &str)]) -> Vec<(String, String)> {
        of.iter()
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()))
            .collect()
    }

    #[test]
    fn a_copy_that_fails_half_way_leaves_the_backup_as_it_was() {
        let state = State::new();
        // The store itself is copied, and then this one cannot be.
        make_folder(&state.0.join("hopper.db-wal")).expect("a folder");
        let why = state.take().err().expect("a failure");
        assert!(why.starts_with("copy "), "{why}");
        assert_eq!(
            state.backups(),
            files(&[("before-upgrade/hopper.db", "backup")])
        );
    }

    #[test]
    fn a_copy_takes_the_place_of_the_backup_only_when_it_is_kept() {
        let state = State::new();
        state.write("backups/before-upgrade/hopper.db-wal", "of the backup");
        let taken = state.take().expect("a copy");
        assert_eq!(
            state.backups(),
            files(&[
                ("before-upgrade.new/hopper.db", "store"),
                ("before-upgrade/hopper.db", "backup"),
                ("before-upgrade/hopper.db-wal", "of the backup"),
            ])
        );
        taken.keep().expect("kept");
        assert_eq!(
            state.backups(),
            files(&[("before-upgrade/hopper.db", "store")])
        );
    }

    #[test]
    fn a_discarded_copy_leaves_the_backup_as_it_was() {
        let state = State::new();
        state.take().expect("a copy").discard().expect("discarded");
        assert_eq!(
            state.backups(),
            files(&[("before-upgrade/hopper.db", "backup")])
        );
    }

    #[test]
    fn what_a_cut_off_attempt_left_is_neither_in_the_way_nor_the_backup() {
        let state = State::new();
        state.write("backups/before-upgrade.part/hopper.db", "half");
        state.write("backups/before-upgrade.new/hopper.db", "cut off");
        state.write("backups/before-upgrade.new/hopper.db-wal", "cut off too");
        let taken = state.take().expect("a copy");
        assert_eq!(
            taken.cut_off,
            Some(state.0.join("backups/before-upgrade.cut-off"))
        );
        taken.keep().expect("kept");
        assert_eq!(
            state.backups(),
            files(&[
                ("before-upgrade.cut-off/hopper.db", "cut off"),
                ("before-upgrade.cut-off/hopper.db-wal", "cut off too"),
                ("before-upgrade/hopper.db", "store"),
            ])
        );
    }

    #[test]
    fn a_later_cut_off_attempt_does_not_take_the_place_of_an_earlier_one() {
        let state = State::new();
        for store in ["first", "second", "third"] {
            state.write("hopper.db", store);
            state.take().expect("a copy");
        }
        assert_eq!(
            state.backups(),
            files(&[
                ("before-upgrade.cut-off-2/hopper.db", "second"),
                ("before-upgrade.cut-off/hopper.db", "first"),
                ("before-upgrade.new/hopper.db", "third"),
                ("before-upgrade/hopper.db", "backup"),
            ])
        );
    }

    #[test]
    fn half_a_copy_is_not_kept_aside() {
        let state = State::new();
        state.write("backups/before-upgrade.cut-off/hopper.db", "earlier");
        state.write("backups/before-upgrade.part/hopper.db", "half");
        let taken = state.take().expect("a copy");
        assert_eq!(taken.cut_off, None);
        taken.discard().expect("discarded");
        assert_eq!(
            state.backups(),
            files(&[
                ("before-upgrade.cut-off/hopper.db", "earlier"),
                ("before-upgrade/hopper.db", "backup"),
            ])
        );
    }
}
