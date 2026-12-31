//! How Hopper starts omp, reads what it wrote, and asks it one question.

mod transcript;
mod used;

use hopper_engine::lines;
use hopper_engine::wire::{KEY_VARIABLE, Reference, SERVER_VARIABLE};
use hopper_engine::{
    Answered, Can, Carried, Command, Engine, EngineError, Entry, File, Launch, ModelChoice, Models,
    OfferedModel, Once, Page, Position, Role, rules, skill_files, skills,
};
use hopper_host::PrivateFolder;
use hopper_host::run::{CommandRunner, RunOptions, SystemRunner, TIMED_OUT};
use serde_json::Value;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

const ADAPTER: &str = "omp/adapter.ts";
const SESSION: &str = "omp/session.yml";
const FOREMAN: &str = "omp/foreman.yml";
const FOREMAN_PROMPT: &str = "omp/foreman-prompt.md";
/// The folder with the skills that only a Foreman gets.
const FOREMAN_SKILLS: &str = "omp/foreman";
const SUBAGENTS: &str = "omp/subagents.ts";
const SUBAGENTS_CODE: &str = include_str!("../../adapter/subagents.ts");
const SUBAGENT_EFFORT: &str = "omp/subagent-effort.yml";
const SUBAGENT_EFFORT_SETTINGS: &str = include_str!("../subagent-effort.yml");
/// A Foreman's whole system prompt, as a template of omp's. The tail brings back what omp's own prompt lists.
static FOREMAN_TEMPLATE: LazyLock<String> =
    LazyLock::new(|| hopper_engine::FOREMAN_PROMPT.to_owned() + include_str!("../foreman-tail.md"));
/// Hopper's subagent. It works with what is set for subagents, or with its agent's model.
static DEVILS_ADVOCATE: LazyLock<String> = LazyLock::new(|| {
    include_str!("../devils-advocate-head.md").to_owned() + skills::DEVILS_ADVOCATE
});
/// omp's words for how hard a model thinks.
const EFFORTS: &[&str] = &[
    "off",
    "minimal",
    "low",
    "medium",
    "high",
    "xhigh",
    "max",
    "persistent",
    "auto",
];
const SESSION_SETTINGS: &str = include_str!("../session.yml");
const FOREMAN_SETTINGS: &str = include_str!("../foreman.yml");
const ONCE_SETTINGS: &str = include_str!("../once.yml");
/// A rule that omp puts into the system prompt of every agent that reads it, its subagents too.
const TEMPORARY_FILES: &str = "code/rules/hopper-temporary-files.md";
const TEMPORARY_FILES_RULE: &str = include_str!("../temporary-files.md");

/// The version that the contract tests last passed with. Older ones may lack what the adapter needs.
const OLDEST: [u32; 3] = [19, 8, 11];

/// Kept out of the way of anything that would ask a person.
const QUIET: [(&str, &str); 4] = [
    // No interactive option on the shell tool.
    ("PI_NO_PTY", "1"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_SSH_COMMAND", "ssh -oBatchMode=yes"),
    ("SSH_ASKPASS_REQUIRE", "never"),
];

/// What every session is started with besides its files, whatever it works on.
const FLAGS: [&str; 3] = [
    // Only the adapter: a dialog of the person's own extensions would wait for ever.
    "--no-extensions",
    // A title costs a request, and nobody sees it.
    "--no-title",
    // It would move to a temporary folder when the worksite is the person's home.
    "--allow-home",
];

/// What every session is started with, each before one of its files.
const FILE_FLAGS: [&str; 3] = ["--config", "--extension", "--plugin-dir"];
/// Before the file for subagents, which every session gets too.
const SUBAGENTS_FLAG: &str = "--extension";

/// What a Foreman is started with besides, each before one of its files.
const FOREMAN_FLAGS: [&str; 3] = ["--config", "--system-prompt-template", "--plugin-dir"];

#[derive(Debug, Clone)]
pub struct Recipe {
    program: String,
    env: Vec<(String, String)>,
}

/// omp reads what it knows of its models from the disk, but it may look for new ones first.
const LIST_LIMIT: Duration = Duration::from_secs(20);

/// One row of omp's list.
fn offered(row: &Value) -> Option<OfferedModel> {
    let name = row["selector"].as_str()?;
    let takes: Vec<&str> = row["thinking"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    // It lists no effort for a model that it has not tried yet. All words are possible then.
    let is_known = |word: &&&str| match **word {
        "off" | "auto" => true,
        word => takes.is_empty() || takes.contains(&word),
    };
    let thinks = row["reasoning"] == true;
    let efforts = EFFORTS.iter().filter(|_| thinks).filter(is_known);
    Some(OfferedModel {
        name: name.to_owned(),
        label: row["name"].as_str().unwrap_or(name).to_owned(),
        group: row["provider"].as_str().map(str::to_owned),
        efforts: efforts.map(|&word| word.to_owned()).collect(),
    })
}

impl Recipe {
    /// What settings call this engine.
    pub const NAME: &str = "omp";

    /// The program under its usual name, wherever the `PATH` in `env` has it. For callers that may not name it.
    pub fn from_env(env: &[(String, String)]) -> Self {
        Self::new("omp", env.to_vec())
    }

    /// `env` is the person's environment as their login shell sets it. omp runs in it when it answers one question. The
    /// host gives the same to a session.
    pub fn new(program: impl Into<String>, env: Vec<(String, String)>) -> Self {
        Self {
            program: program.into(),
            env,
        }
    }

    /// `options` may bring variables of its own.
    fn run(&self, args: &[&str], options: RunOptions<'_>) -> hopper_host::run::CommandOutput {
        let mut env: Vec<(&str, String)> = self
            .env
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()))
            .collect();
        env.extend(QUIET.map(|(name, value)| (name, value.to_owned())));
        env.extend_from_slice(options.env);
        SystemRunner.run(
            &self.program,
            args,
            RunOptions {
                env: &env,
                ..options
            },
        )
    }
}

fn version(said: &str) -> Option<[u32; 3]> {
    let digits = said.trim().rsplit(['/', ' ', 'v']).next()?;
    let digits = digits.split('-').next()?;
    let mut parts = digits.split('.').map(|part| part.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

fn real(folder: &Path) -> PathBuf {
    folder.canonicalize().unwrap_or_else(|_| folder.to_owned())
}

/// The folder that a conversation belongs to.
fn began_in(conversation: &Path) -> Option<PathBuf> {
    let lines = BufReader::new(std::fs::File::open(conversation).ok()?).lines();
    // It stands at the top, below a title.
    let start = lines.take(5).find_map(|line| {
        let entry: Value = serde_json::from_str(&line.ok()?).ok()?;
        (entry["type"] == "session").then_some(entry)
    })?;
    Some(real(Path::new(start["cwd"].as_str()?)))
}

/// Without a flag omp goes by the person's own settings. The two files are the ones for subagents.
fn flags(set: &Models, code: Option<&str>, effort: &str) -> Vec<String> {
    let has_effort = set.subagents.effort.is_some();
    let all = [
        ("--model", set.own.model.as_deref()),
        ("--thinking", set.own.effort.as_deref()),
        (SUBAGENTS_FLAG, code),
        ("--config", has_effort.then_some(effort)),
    ];
    let given = all
        .into_iter()
        .filter_map(|(flag, value)| Some([flag, value?]));
    given.flatten().map(str::to_owned).collect()
}

/// What `subagents.ts` reads. Empty where nothing is set, since the server's own environment may have a value.
fn subagents(set: &ModelChoice) -> [(String, String); 3] {
    let given = |value: &Option<String>| value.clone().unwrap_or_default();
    [
        ("HOPPER_SUBAGENT_MODEL", given(&set.model)),
        ("HOPPER_SUBAGENT_EFFORT", given(&set.effort)),
        ("HOPPER_EFFORTS", EFFORTS.join(",")),
    ]
    .map(|(name, value)| (name.to_owned(), value))
}

impl Engine for Recipe {
    fn can(&self) -> Can {
        Can {
            deliver_while_busy: true,
            tell_subagents_apart: true,
            efforts: EFFORTS,
            subagent_model: true,
            subagent_effort: true,
        }
    }

    fn installed(&self) -> Result<String, EngineError> {
        let said = self.run(&["--version"], RunOptions::default());
        if said.code == 127 {
            return Err(EngineError::NotInstalled(
                "omp was not found. Install it, or put it on the PATH of your login shell.".into(),
            ));
        }
        let found = version(&said.stdout).filter(|_| said.code == 0);
        let Some(found) = found else {
            return Err(EngineError::NotInstalled(format!(
                "omp did not say its version (exit code {}). Run `omp --version` to see why.",
                said.code
            )));
        };
        let dotted = |v: [u32; 3]| format!("{}.{}.{}", v[0], v[1], v[2]);
        if found < OLDEST {
            return Err(EngineError::NotInstalled(format!(
                "omp {} is too old. Hopper needs {} or newer: run `omp update`.",
                dotted(found),
                dotted(OLDEST)
            )));
        }
        Ok(dotted(found))
    }

    fn models(&self) -> Result<Vec<OfferedModel>, EngineError> {
        let said = self.run(
            &["models", "--json"],
            RunOptions {
                timeout: Some(LIST_LIMIT),
                ..RunOptions::default()
            },
        );
        let listed: Value = serde_json::from_str(&said.stdout).unwrap_or_default();
        let Some(rows) = listed["models"].as_array() else {
            return Err(EngineError::Failed(format!(
                "omp did not list its models (exit code {}). Run `omp models` to see why.",
                said.code
            )));
        };
        let chats = rows.iter().filter(|row| row["kind"] == "chat");
        Ok(chats.filter_map(offered).collect())
    }

    fn files(&self) -> Vec<File> {
        let own = [
            File {
                path: ADAPTER,
                contents: include_bytes!("../../adapter/adapter.ts"),
            },
            File {
                path: SESSION,
                contents: SESSION_SETTINGS.as_bytes(),
            },
            File {
                path: FOREMAN,
                contents: FOREMAN_SETTINGS.as_bytes(),
            },
            File {
                path: FOREMAN_PROMPT,
                contents: FOREMAN_TEMPLATE.as_bytes(),
            },
            File {
                path: SUBAGENTS,
                contents: SUBAGENTS_CODE.as_bytes(),
            },
            File {
                path: SUBAGENT_EFFORT,
                contents: SUBAGENT_EFFORT_SETTINGS.as_bytes(),
            },
            File {
                path: TEMPORARY_FILES,
                contents: TEMPORARY_FILES_RULE.as_bytes(),
            },
            File {
                path: "code/agents/devils-advocate.md",
                contents: DEVILS_ADVOCATE.as_bytes(),
            },
        ];
        let skills = skill_files!(every: "code", foreman: "omp/foreman", driving: include_bytes!("../driving.md"));
        own.into_iter()
            .chain(skills)
            .chain(rules::files())
            .collect()
    }

    fn carried(&self, role: Role) -> Carried {
        let mut files = self.files();
        if role == Role::Operator {
            files.retain(|file| !file.path.starts_with("omp/foreman"));
        }
        let quiet = QUIET.map(|(name, value)| format!("{name}={value}"));
        let own: &[&str] = match role {
            Role::Foreman => &FOREMAN_FLAGS,
            Role::Operator => &[],
        };
        let every = FILE_FLAGS.iter().chain([&SUBAGENTS_FLAG]).chain(&FLAGS);
        let flags = every.chain(own).map(|&flag| flag.to_owned());
        let efforts = format!("HOPPER_EFFORTS={}", EFFORTS.join(","));
        Carried {
            files,
            start: flags.chain(quiet).chain([efforts]).collect(),
        }
    }

    fn command(&self, launch: &Launch) -> Result<Command, EngineError> {
        let file = |path: &str| launch.files.join(path).display().to_string();
        // Only for the rules, the skills and the subagent in the last one. Of two rules or skills with one name the
        // agent has one: the person's own, or this one before a plugin's. For skills session.yml sees to it.
        let every = FILE_FLAGS
            .into_iter()
            .zip([SESSION, ADAPTER, rules::PARENT]);
        let mut args: Vec<String> = every
            .flat_map(|(flag, path)| [flag.to_owned(), file(path)])
            .collect();
        args.extend(FLAGS.map(str::to_owned));
        // The last one wins.
        match launch.role {
            Role::Foreman => {
                let files = [FOREMAN, FOREMAN_PROMPT, FOREMAN_SKILLS];
                let each = FOREMAN_FLAGS.into_iter().zip(files);
                args.extend(each.flat_map(|(flag, path)| [flag.to_owned(), file(path)]));
            }
            Role::Operator => {}
        }
        let models = &launch.models;
        args.extend(flags(
            models,
            Some(&file(SUBAGENTS)),
            &file(SUBAGENT_EFFORT),
        ));
        if let Some(conversation) = &launch.resume {
            // By the file and never by its id: omp asks a question when the id's folder is gone.
            if !Path::new(&conversation.0).is_file() {
                return Err(EngineError::NoConversation);
            }
            // omp works where a conversation began, whatever folder it is started in. A fork begins here.
            let goes_on = match began_in(Path::new(&conversation.0)) {
                Some(folder) if folder == real(&launch.cwd) => "--resume",
                _ => "--fork",
            };
            args.extend([goes_on.to_owned(), conversation.0.clone()]);
        }
        let mut env = QUIET
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .to_vec();
        env.push((SERVER_VARIABLE.to_owned(), launch.server.clone()));
        env.push((KEY_VARIABLE.to_owned(), launch.key.reveal().to_owned()));
        env.extend(subagents(&launch.models.subagents));
        Ok(Command {
            program: self.program.clone(),
            args,
            env,
        })
    }

    /// What it makes for a subagent is a repository of its own, and no worktree.
    fn subagents_branch(&self, _: &Path) -> Option<String> {
        None
    }

    fn transcript(&self, conversation: &Reference, from: Position) -> Result<Page, EngineError> {
        transcript::read(Path::new(&conversation.0), from)
    }

    fn newest(&self, conversation: &Reference) -> Result<Vec<Entry>, EngineError> {
        transcript::newest(Path::new(&conversation.0))
    }

    fn conversation_file(&self, conversation: &Reference) -> Result<PathBuf, EngineError> {
        lines::file(Path::new(&conversation.0))
    }

    fn run_once(&self, once: &Once) -> Answered {
        // Through files, since a prompt may be long and one that starts with `@` or `-` would mean something else.
        let write = || {
            let folder = PrivateFolder::new()?;
            let prompt = folder.write("prompt.md", &once.prompt)?;
            let schema = folder.write("schema.json", &once.schema.to_string())?;
            let session = folder.write("session.yml", SESSION_SETTINGS)?;
            let settings = folder.write("once.yml", ONCE_SETTINGS)?;
            let code = folder.write("subagents.ts", SUBAGENTS_CODE)?;
            let effort = folder.write("subagent-effort.yml", SUBAGENT_EFFORT_SETTINGS)?;
            // Without tools there are no subagents, and omp then refuses an extension.
            let code = once.cwd.is_some().then_some(code.as_str());
            let mut chosen = flags(&once.models, code, &effort);
            // One that can work in files is told what a session is told about its temporary ones.
            if once.cwd.is_some() {
                let rule = folder.path().join(TEMPORARY_FILES);
                if let Some(rules) = rule.parent() {
                    std::fs::create_dir_all(rules)?;
                }
                std::fs::write(rule, TEMPORARY_FILES_RULE)?;
                let plugin = folder.path().join(rules::PARENT).display().to_string();
                chosen.extend(["--plugin-dir".to_owned(), plugin]);
            }
            Ok((folder, prompt, [schema, session, settings], chosen))
        };
        let (folder, prompt, [schema, session, settings], chosen) = match write() {
            Ok(written) => written,
            Err(error) => {
                let error: io::Error = error;
                let why = format!("the question could not be written down: {error}");
                return EngineError::Failed(why).into();
            }
        };
        // omp says what it used and did only in its record of the conversation.
        let record = folder.path().join("record");
        let record_arg = record.display().to_string();
        let mut args = vec![
            "--print",
            "--config",
            &session,
            "--config",
            &settings,
            "--no-extensions",
            "--session-dir",
            &record_arg,
            "--no-title",
            "--allow-home",
            "--output-schema",
            &schema,
        ];
        if once.cwd.is_none() {
            args.push("--no-tools");
        }
        args.extend(chosen.iter().map(String::as_str));
        let env = subagents(&once.models.subagents);
        let env = env
            .each_ref()
            .map(|(name, value)| (name.as_str(), value.clone()));
        let said = self.run(
            &args,
            RunOptions {
                env: &env,
                // Without one, our own folder: nobody else's files may join in.
                cwd: Some(once.cwd.as_deref().unwrap_or(folder.path())),
                timeout: Some(once.limit),
                stdin_file: Some(Path::new(&prompt)),
                ends_with_us: true,
                ..RunOptions::default()
            },
        );
        let answer = match said.code {
            0 => serde_json::from_str(said.stdout.trim()).map_err(|_| {
                EngineError::Failed("omp answered with something that is not JSON".into())
            }),
            TIMED_OUT => Err(EngineError::TimedOut),
            4 => Err(EngineError::Failed(
                "omp gave no answer that fits the schema".into(),
            )),
            code => Err(EngineError::Failed(format!(
                "omp ended with exit code {code}"
            ))),
        };
        Answered {
            answer,
            used: used::read(&record),
            record: transcript::whole(&record),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_and_compared_as_numbers() {
        assert_eq!(version("omp/19.8.11\n"), Some([19, 8, 11]));
        assert_eq!(version("omp v19.10.0-canary.1"), Some([19, 10, 0]));
        assert_eq!(version("command not found"), None);
        assert!(version("omp/19.10.0") > Some(OLDEST));
    }

    /// A server that starts at login has a `PATH` of its own, which has next to nothing on it.
    #[test]
    fn the_program_is_found_on_the_path_of_the_persons_shell() {
        let temporary = hopper_host::PrivateFolder::new().expect("a folder");
        let folder = temporary.path().to_owned();
        let program = folder.join("omp");
        // Written by another process: Linux runs no file that is open for writing, and a program that another test
        // starts at that moment would hold it open.
        let script = "printf '#!/bin/sh\\necho omp/99.1.2\\n' >\"$0\" && chmod 755 \"$0\"";
        let written = hopper_rig::Apart::new(&[&folder], &folder.join("hopper"), &[])
            .command("/bin/sh")
            .args(["-c", script])
            .arg(&program)
            .output();
        assert!(written.unwrap().status.success());
        let env = |path: &Path| [("PATH".to_owned(), path.display().to_string())];
        let found = Recipe::from_env(&env(&folder)).installed();
        let missing = Recipe::from_env(&env(&folder.join("none"))).installed();
        assert!(found.unwrap().contains("99.1.2"));
        assert!(matches!(missing, Err(EngineError::NotInstalled(_))));
    }

    /// Or a flag that a start gains or loses would leave the agents that run without their mark.
    #[test]
    fn what_a_session_carries_has_every_flag_of_its_start() {
        let recipe = Recipe::new("omp", Vec::new());
        for role in [Role::Foreman, Role::Operator] {
            let launch = Launch {
                session: hopper_domain::SessionId::mint(1),
                role,
                cwd: PathBuf::from("/work"),
                files: PathBuf::from("/files"),
                resume: None,
                server: String::new(),
                key: hopper_engine::wire::Key::new("key"),
                models: Models::default(),
            };
            let flags = |words: Vec<String>| {
                let mut flags: Vec<String> =
                    words.into_iter().filter(|w| w.starts_with("--")).collect();
                flags.sort();
                flags
            };
            let started = recipe.command(&launch).expect("a command").args;
            assert_eq!(
                flags(recipe.carried(role).start),
                flags(started),
                "{role:?}"
            );
        }
    }

    #[test]
    fn a_missing_program_says_what_to_do() {
        let missing = Recipe::new("/nowhere/omp", Vec::new()).installed();
        assert!(
            matches!(missing, Err(EngineError::NotInstalled(why)) if why.contains("Install it"))
        );
    }
}
