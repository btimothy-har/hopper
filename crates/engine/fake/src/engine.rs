use crate::script::{Script, Step};
use hopper_engine::wire::{KEY_VARIABLE, Reference, SERVER_VARIABLE};
use hopper_engine::{
    Answered, Can, Carried, Command, Engine, EngineError, Entry, EntryKind, File, Launch,
    OfferedModel, Once, Page, Position, Role, Used, lines,
};
use serde_json::Value;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Starts the program of this crate as if it were an engine.
#[derive(Debug, Clone)]
pub struct Fake {
    program: PathBuf,
    conversations: PathBuf,
}

impl Fake {
    /// `program` is the built `hopper-fake-engine`. Conversations are kept as files in a folder.
    pub fn new(program: impl Into<PathBuf>, conversations: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            conversations: conversations.into(),
        }
    }
}

fn failed(error: io::Error) -> EngineError {
    match error.kind() {
        io::ErrorKind::NotFound => EngineError::NoConversation,
        _ => EngineError::Failed(format!("a conversation could not be read: {error}")),
    }
}

impl Engine for Fake {
    fn can(&self) -> Can {
        Can {
            deliver_while_busy: true,
            tell_subagents_apart: true,
            efforts: &["little", "much"],
            subagent_model: false,
            subagent_effort: false,
        }
    }

    fn installed(&self) -> Result<String, EngineError> {
        if self.program.is_file() {
            Ok(env!("CARGO_PKG_VERSION").to_owned())
        } else {
            Err(EngineError::NotInstalled(
                "the fake engine is not built".to_owned(),
            ))
        }
    }

    fn models(&self) -> Result<Vec<OfferedModel>, EngineError> {
        Ok(vec![OfferedModel {
            name: "plain".into(),
            label: "Plain".into(),
            group: None,
            efforts: vec!["little".into()],
        }])
    }

    /// A test makes this another build by putting a file beside the program, with `.next` in place of its ending.
    fn files(&self) -> Vec<File> {
        let is_next = self.program.with_extension("next").exists();
        vec![File {
            path: "fake/adapter",
            contents: if is_next { b"next" } else { b"first" },
        }]
    }

    fn carried(&self, _: Role) -> Carried {
        Carried {
            files: self.files(),
            start: Vec::new(),
        }
    }

    fn command(&self, launch: &Launch) -> Result<Command, EngineError> {
        let conversations = self.conversations.display().to_string();
        let mut args = vec![conversations];
        args.extend(
            launch
                .resume
                .iter()
                .map(|conversation| conversation.0.clone()),
        );
        Ok(Command {
            program: self.program.display().to_string(),
            args,
            env: vec![
                (SERVER_VARIABLE.to_owned(), launch.server.clone()),
                (KEY_VARIABLE.to_owned(), launch.key.reveal().to_owned()),
            ],
        })
    }

    fn subagents_branch(&self, _: &Path) -> Option<String> {
        None
    }

    fn transcript(&self, conversation: &Reference, from: Position) -> Result<Page, EngineError> {
        let mut file = fs::File::open(&conversation.0).map_err(failed)?;
        file.seek(SeekFrom::Start(from.0)).map_err(failed)?;
        let mut text = String::new();
        file.read_to_string(&mut text).map_err(failed)?;
        // A line without an end is still being written.
        let whole = text.rfind('\n').map_or(0, |end| end + 1);
        let entries: Result<Vec<Entry>, _> =
            text[..whole].lines().map(serde_json::from_str).collect();
        Ok(Page {
            entries: entries.map_err(|error| EngineError::Failed(error.to_string()))?,
            next: Position(from.0 + whole as u64),
        })
    }

    fn newest(&self, conversation: &Reference) -> Result<Vec<Entry>, EngineError> {
        lines::newest(Path::new(&conversation.0), |line, entries| {
            entries.extend(serde_json::from_value::<Entry>(line.clone()));
        })
    }

    fn conversation_file(&self, conversation: &Reference) -> Result<PathBuf, EngineError> {
        lines::file(Path::new(&conversation.0))
    }

    fn run_once(&self, once: &Once) -> Answered {
        let script = Script::find_last(&once.prompt).unwrap_or_default();
        let busy: u64 = script
            .steps
            .iter()
            .map(|step| if let Step::Wait(ms) = step { *ms } else { 0 })
            .sum();
        let entry = |kind| Entry { at: None, kind };
        let mut record = vec![entry(EntryKind::Told {
            text: once.prompt.clone(),
        })];
        for (at, step) in script.steps.iter().enumerate() {
            if let Step::Call { tool, arguments } = step {
                let call = format!("call_{at}");
                record.push(entry(EntryKind::Called {
                    call: call.clone(),
                    tool: tool.clone(),
                    arguments: arguments.clone(),
                }));
                record.push(entry(EntryKind::Returned {
                    call,
                    text: "done".to_owned(),
                    failed: false,
                }));
            }
        }
        let end = Instant::now() + once.limit;
        let awaited = script.steps.iter().filter_map(|step| match step {
            Step::Until(path) => Some(path),
            _ => None,
        });
        for path in awaited {
            while !path.exists() && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        if u128::from(busy) > once.limit.as_millis() || Instant::now() >= end {
            return Answered {
                record,
                ..EngineError::TimedOut.into()
            };
        }
        let answer: Option<Value> = script.say.and_then(|say| serde_json::from_str(&say).ok());
        let needed = once.schema["required"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let answer = answer
            .filter(|answer| {
                needed
                    .iter()
                    .all(|name| name.as_str().is_some_and(|name| answer.get(name).is_some()))
            })
            .ok_or_else(|| EngineError::Failed("the answer does not fit the schema".to_owned()));
        let used = Used {
            model: "fake".to_owned(),
            input: 100,
            output: 10,
            cache_read: 0,
            cache_write: 0,
        };
        Answered {
            answer,
            used: vec![used],
            record,
        }
    }
}
