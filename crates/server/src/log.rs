//! The request log: one line for each request, in a file for each day. It holds no query, header or body, so neither a
//! secret nor anybody's words can get into it.

use crate::clock::{day, is_day, now, stamp};
use crate::folders::make_folder;
use hopper_engine::Used;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::net::SocketAddr;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

const PREFIX: &str = "requests-";
const SUFFIX: &str = ".log";

pub(crate) struct Log {
    folder: PathBuf,
    /// How many days to keep.
    days: Box<dyn Fn() -> u32 + Send + Sync>,
    today: Mutex<Option<(String, File)>>,
}

/// One answered request.
pub(crate) struct Line<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub status: u16,
    pub started: Instant,
    pub who: Option<&'a str>,
    pub reason: Option<&'a str>,
}

impl Log {
    pub fn open(folder: PathBuf, days: impl Fn() -> u32 + Send + Sync + 'static) -> Self {
        Self {
            folder,
            days: Box::new(days),
            today: Mutex::new(None),
        }
    }

    /// Losing a line never fails a request, so an error ends here.
    fn write(&self, text: &str) {
        let at = now();
        let today = day(at);
        let line = format!("{} {text}\n", stamp(at));
        let mut open = self.today.lock().unwrap_or_else(PoisonError::into_inner);
        if open.as_ref().is_none_or(|(date, _)| *date != today) {
            *open = self.start_day(&today).map(|file| (today, file));
        }
        if let Some((_, file)) = open.as_mut() {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn start_day(&self, today: &str) -> Option<File> {
        make_folder(&self.folder).ok()?;
        let mut old: Vec<String> = fs::read_dir(&self.folder)
            .ok()?
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| {
                name.strip_prefix(PREFIX)
                    .and_then(|name| name.strip_suffix(SUFFIX))
                    .is_some_and(|date| is_day(date) && date < today)
            })
            .collect();
        old.sort();
        let days = usize::try_from((self.days)()).unwrap_or(usize::MAX).max(1);
        let extra = (old.len() + 1).saturating_sub(days);
        for name in old.iter().take(extra) {
            let _ = fs::remove_file(self.folder.join(name));
        }
        OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(self.folder.join(format!("{PREFIX}{today}{SUFFIX}")))
            .ok()
    }

    pub fn request(&self, line: &Line<'_>) {
        let mut text = format!(
            "{} {} {} {}ms {}",
            word(line.method),
            word(line.path),
            line.status,
            line.started.elapsed().as_millis(),
            line.who.unwrap_or("anonymous")
        );
        if let Some(reason) = line.reason {
            let _ = write!(text, " reason={reason:?}");
        }
        self.write(&text);
    }

    pub fn start(&self, address: SocketAddr, is_new: bool) {
        let store = if is_new { "new" } else { "existing" };
        self.write(&format!(
            "start version={} address={address} store={store}",
            env!("CARGO_PKG_VERSION")
        ));
    }

    pub fn stop(&self) {
        self.write("stop");
    }

    /// Work that no request asked for has failed.
    pub fn failed(&self, what: &str, why: &str) {
        self.write(&format!("failed {what} reason={why:?}"));
    }

    /// What an engine used for one question that no request asked for.
    pub fn used(&self, what: &str, used: &Used) {
        self.write(&format!(
            "used for {what} model={} input={} output={} cache_read={} cache_write={}",
            word(&used.model),
            used.input,
            used.output,
            used.cache_read,
            used.cache_write
        ));
    }

    /// Notes that a live feed opened, and that it closed when the answer is dropped.
    pub fn feed(self: &Arc<Self>) -> FeedLine {
        self.write("feed opened");
        FeedLine {
            log: Arc::clone(self),
            started: Instant::now(),
        }
    }
}

pub(crate) struct FeedLine {
    log: Arc<Log>,
    started: Instant,
}

impl Drop for FeedLine {
    fn drop(&mut self) {
        self.log.write(&format!(
            "feed closed after {}s",
            self.started.elapsed().as_secs()
        ));
    }
}

/// Text from a request as one word of a line.
fn word(raw: &str) -> String {
    let mut word: String = raw
        .chars()
        .take(200)
        .map(|c| if c.is_ascii_graphic() { c } else { '_' })
        .collect();
    if raw.chars().nth(200).is_some() {
        word.push('…');
    }
    word
}

#[cfg(test)]
mod tests {
    use super::*;
    use hopper_host::PrivateFolder;

    #[test]
    fn a_new_day_removes_the_oldest_and_leaves_other_files() {
        let temporary = PrivateFolder::new().expect("make a folder");
        let folder = temporary.path().to_owned();
        for name in [
            "requests-2000-01-01.log",
            "requests-2000-01-02.log",
            "requests-2000-01-03.log",
            "other.log",
        ] {
            fs::write(folder.join(name), "x").expect("write");
        }
        let log = Log::open(folder.clone(), || 2);
        log.failed("backup", "two\nlines \"quoted\"");
        let mut names: Vec<_> = fs::read_dir(&folder)
            .expect("list")
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        let today = format!("requests-{}.log", day(now()));
        assert_eq!(names, ["other.log", "requests-2000-01-03.log", &today]);
        let text = fs::read_to_string(folder.join(today)).expect("read");
        assert_eq!(text.lines().count(), 1);
        assert!(text.ends_with(" failed backup reason=\"two\\nlines \\\"quoted\\\"\"\n"));
    }

    #[test]
    fn a_path_is_one_word() {
        assert_eq!(word("/a b\n\u{2028}é"), "/a_b___");
        assert_eq!(word(&"a".repeat(300)).chars().count(), 201);
    }
}
