//! What the checkers did: a file for each run of a check, in a folder of its own beside the store. Keys are hidden
//! before anything is written, and only the person's account can read a file.
//!
//! A file is named after its run, so the store has nothing to say of it. How old it is decides when it goes.

use crate::attachments::{remove, written_at};
use crate::folders::{make_folder, write_private};
use hopper_domain::blueprints::{Account, Call, Ran, account};
use hopper_domain::hiding::{HIDDEN, hide, is_a_key};
use hopper_domain::leftovers::is_left_over;
use hopper_engine::{EngineError, Entry, EntryKind, Page, Position, lines};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(crate) struct Records {
    folder: PathBuf,
}

impl Records {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.jsonl"))
    }

    /// Where a record is, if there is one.
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        Some(self.path(name)).filter(|path| path.is_file())
    }

    /// `env` is what the engine ran in. Whatever has a telling name there is hidden wherever it turns up.
    pub fn keep(
        &self,
        name: &str,
        entries: Vec<Entry>,
        env: &[(String, String)],
    ) -> Result<(), String> {
        let known = env.iter().filter(|(name, value)| is_a_key(name, value));
        let known: Vec<String> = known.map(|(_, value)| value.clone()).collect();
        let mut text = String::new();
        for entry in entries {
            let entry = without_keys(entry, &known);
            text += &serde_json::to_string(&entry).map_err(|e| e.to_string())?;
            text.push('\n');
        }
        make_folder(&self.folder)?;
        write_private(&self.path(name), text.as_bytes())
    }

    pub fn read(&self, name: &str, from: Position) -> Result<Page, EngineError> {
        lines::read(&self.path(name), from, |line, entries| {
            entries.extend(serde_json::from_value::<Entry>(line.clone()));
        })
    }

    /// What the time of a run went on that ended at `ended_at`. It says no more than the record does, so what is hidden
    /// there is hidden here.
    pub fn account(&self, name: &str, ended_at: i64) -> Result<Account, EngineError> {
        let mut calls: Vec<Call> = Vec::new();
        // Where in `calls` one stands that has no answer yet.
        let mut open: HashMap<String, usize> = HashMap::new();
        let mut from = Position::default();
        loop {
            let page = self.read(name, from)?;
            for Entry { at, kind } in page.entries {
                match kind {
                    EntryKind::Called {
                        call,
                        tool,
                        arguments,
                    } => {
                        open.insert(call, calls.len());
                        let (about, is_command) = about(&arguments);
                        calls.push(Call {
                            tool,
                            about,
                            is_command,
                            ran: Ran::Unanswered { from: at },
                        });
                    }
                    EntryKind::Returned { call, .. } => {
                        if let Some(answered) = open.remove(&call) {
                            let ran = &mut calls[answered].ran;
                            *ran = match (*ran, at) {
                                (Ran::Unanswered { from: Some(from) }, Some(to)) => {
                                    Ran::Took { from, to }
                                }
                                _ => Ran::NotKept,
                            };
                        }
                    }
                    EntryKind::Told { .. }
                    | EntryKind::Said { .. }
                    | EntryKind::Thought { .. }
                    | EntryKind::Shortened { .. }
                    | EntryKind::Failed { .. } => {}
                }
            }
            if page.next == from {
                return Ok(account(&calls, ended_at));
            }
            from = page.next;
        }
    }

    /// Clears away what was written `days` ago or earlier.
    pub fn clear(&self, days: u32, at: i64) -> Result<(), String> {
        let entries = match fs::read_dir(&self.folder) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("read {}: {e}", self.folder.display())),
            Ok(entries) => entries,
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            let is_ours = |path: &Path| {
                let end = path.extension().and_then(|end| end.to_str());
                // The second is what a server left that was killed while it wrote.
                matches!(end, Some("jsonl" | "part"))
            };
            if is_ours(&path) && is_left_over(written_at(&path).unwrap_or(at), days, at) {
                remove(&path)?;
            }
        }
        Ok(())
    }
}

/// What tells a call from others of its tool: its command, or the first text that it was given. Also says whether it is
/// a command.
fn about(arguments: &Value) -> (String, bool) {
    let command = arguments["command"].as_str();
    let mut fields = arguments
        .as_object()
        .into_iter()
        .flat_map(|all| all.values());
    let about = command.or_else(|| fields.find_map(Value::as_str));
    (about.unwrap_or_default().to_owned(), command.is_some())
}

fn without_keys(entry: Entry, known: &[String]) -> Entry {
    let hide = |text: String| hide(&text, known);
    let kind = match entry.kind {
        EntryKind::Told { text } => EntryKind::Told { text: hide(text) },
        EntryKind::Said { text } => EntryKind::Said { text: hide(text) },
        EntryKind::Thought { text } => EntryKind::Thought { text: hide(text) },
        EntryKind::Called {
            call,
            tool,
            arguments,
        } => EntryKind::Called {
            call,
            tool,
            arguments: without_keys_in(arguments, known),
        },
        EntryKind::Returned { call, text, failed } => EntryKind::Returned {
            call,
            text: hide(text),
            failed,
        },
        EntryKind::Shortened { summary } => EntryKind::Shortened {
            summary: hide(summary),
        },
        EntryKind::Failed { text } => EntryKind::Failed { text: hide(text) },
    };
    Entry { at: entry.at, kind }
}

fn without_keys_in(value: Value, known: &[String]) -> Value {
    match value {
        Value::String(text) => Value::String(hide(&text, known)),
        Value::Array(all) => {
            let all = all.into_iter().map(|one| without_keys_in(one, known));
            Value::Array(all.collect())
        }
        Value::Object(fields) => {
            let fields = fields.into_iter().map(|(name, value)| {
                let value = match value {
                    Value::String(text) if is_a_key(&name, &text) => HIDDEN.into(),
                    other => without_keys_in(other, known),
                };
                (hide(&name, known), value)
            });
            Value::Object(fields.collect())
        }
        plain => plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::DAY;
    use hopper_host::PrivateFolder;
    use serde_json::json;
    use std::os::unix::fs::PermissionsExt;

    /// Made up, and in two parts so that no scanner takes this file for a leak.
    const KEYS: [&str; 3] = [
        "no-form-at-all",
        "beside-its-name",
        concat!("ghp", "_madeupmadeupmadeup1"),
    ];

    #[test]
    fn no_kind_of_key_is_in_the_file_wherever_it_was_printed() {
        let temporary = PrivateFolder::new().expect("make a folder");
        let records = Records::new(temporary.path().join("checks"));
        let [known, named, formed] = KEYS;
        let all = format!("{known}, password: {named}, {formed}");
        let env = [("MY_SECRET", known), ("PLACE", "a readable value")]
            .map(|(name, value)| (name.to_owned(), value.to_owned()));
        let kinds = [
            EntryKind::Told { text: all.clone() },
            EntryKind::Said { text: all.clone() },
            EntryKind::Thought { text: all.clone() },
            EntryKind::Called {
                call: "c".into(),
                tool: "shell".into(),
                arguments: json!({"command": all, "token": named, "more": [{"deep": all}]}),
            },
            EntryKind::Returned {
                call: "c".into(),
                text: format!("a readable value and {all}"),
                failed: false,
            },
            EntryKind::Shortened {
                summary: all.clone(),
            },
            EntryKind::Failed { text: all },
        ];
        let entries = kinds.map(|kind| Entry { at: Some(1), kind }).to_vec();
        records.keep("one", entries, &env).expect("kept");

        let path = records.find("one").expect("a file");
        let text = fs::read_to_string(&path).expect("read");
        for key in KEYS {
            assert!(!text.contains(key), "{key}: {text}");
        }
        assert!(text.contains("a readable value and [hidden], password: [hidden], [hidden]"));
        let mode = fs::metadata(&path).expect("a file").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let page = records.read("one", Position::default()).expect("a page");
        assert_eq!(page.entries.len(), 7);
        let rest = records.read("one", page.next).expect("a page");
        assert_eq!(rest.entries, []);
    }

    #[test]
    fn an_account_is_made_from_the_record_and_hides_what_it_hides() {
        let temporary = PrivateFolder::new().expect("make a folder");
        let records = Records::new(temporary.path().to_owned());
        let [known, named, formed] = KEYS;
        let env = [("MY_SECRET".to_owned(), known.to_owned())];
        let called = |at, call: &str, arguments| Entry {
            at: Some(at),
            kind: EntryKind::Called {
                call: call.into(),
                tool: "shell".into(),
                arguments,
            },
        };
        let returned = |at, call: &str, text: String| Entry {
            at: Some(at),
            kind: EntryKind::Returned {
                call: call.into(),
                text,
                failed: false,
            },
        };
        // The key of a known form begins before the place where the command is cut, and ends after it.
        let cut = format!("{} {formed} --password={named}", "x".repeat(110));
        let entries = vec![
            called(
                10,
                "a",
                json!({"cwd": "/", "command": format!("curl {known}\nmore")}),
            ),
            called(20, "b", json!({"command": cut})),
            // Longer than a page of a record, so the answers are read later than the calls.
            returned(30, "a", "long ".repeat(1_000_000)),
            returned(50, "b", String::new()),
            called(60, "c", json!({"n": 1, "path": "sum.txt"})),
        ];
        records.keep("one", entries, &env).expect("kept");

        let account = records.account("one", 100).expect("an account");
        let rows = account.longest.iter();
        let rows: Vec<_> = rows.map(|row| (row.about.as_str(), row.ms)).collect();
        let hidden = format!("{} [hidden]…", "x".repeat(110));
        assert_eq!(
            rows,
            [(hidden.as_str(), Some(30)), ("curl [hidden]…", Some(20))]
        );
        assert!(account.overlaps);
        let [left] = &account.unanswered[..] else {
            panic!("{:?}", account.unanswered);
        };
        assert_eq!(
            (left.about.as_str(), left.before_end_ms),
            ("sum.txt", Some(40))
        );
        let missing = records.account("two", 100);
        assert_eq!(missing, Err(EngineError::NoConversation));
    }

    #[test]
    fn a_record_goes_by_its_age_and_with_0_days_never() {
        let temporary = PrivateFolder::new().expect("make a folder");
        let records = Records::new(temporary.path().to_owned());
        records.clear(30, 0).expect("nothing there is fine");
        records.keep("one", Vec::new(), &[]).expect("kept");
        fs::write(temporary.path().join("mine.txt"), "x").expect("write");
        let written = written_at(&records.path("one")).expect("a time");
        for (days, later, is_there) in [(0, 900, true), (30, 29, true), (30, 30, false)] {
            records.clear(days, written + later * DAY).expect("clear");
            assert_eq!(records.find("one").is_some(), is_there, "{days} {later}");
        }
        assert!(temporary.path().join("mine.txt").exists());
    }
}
