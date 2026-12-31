//! How Hopper starts Claude Code, reads what it wrote, and asks it one question.

mod code_rules;
mod transcript;

use hopper_engine::lines;
use hopper_engine::wire::{KEY_VARIABLE, Reference, SERVER_VARIABLE};
use hopper_engine::{
    Answered, Can, Carried, Command, Engine, EngineError, Entry, File, Launch, ModelChoice,
    OfferedModel, Once, Page, Position, Role, Used, skill_files, skills,
};
use hopper_host::PrivateFolder;
use hopper_host::run::{CommandOutput, CommandRunner, RunOptions, SystemRunner, TIMED_OUT};
use serde_json::{Value, json};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

const ADAPTER: &str = "claude-code/adapter";
const FOREMAN_PROMPT: &str = "claude-code/foreman-prompt.md";
/// A plugin with the skills that only a Foreman gets. Their names start with its name, `hopper-foreman:`.
const FOREMAN_SKILLS: &str = "claude-code/foreman";

/// Hopper's subagent. It works with what is set for subagents, or with its agent's model.
static DEVILS_ADVOCATE: LazyLock<String> = LazyLock::new(|| {
    include_str!("../devils-advocate-head.md").to_owned() + skills::DEVILS_ADVOCATE
});

/// The version that the contract tests last passed with. Older ones may lack what the adapter needs.
const OLDEST: [u32; 3] = [2, 1, 355];

/// Kept out of the way of anything that would ask a person, or change it while it runs. Its terminal title stays on:
/// with `CLAUDE_CODE_DISABLE_TERMINAL_TITLE` it does not tell the terminal either whether it works or waits.
const QUIET: [(&str, &str); 5] = [
    // An agent runs on the person's plan. With a key it would be billed for every request instead.
    ("ANTHROPIC_API_KEY", ""),
    ("DISABLE_AUTOUPDATER", "1"),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_SSH_COMMAND", "ssh -oBatchMode=yes"),
    ("SSH_ASKPASS_REQUIRE", "never"),
];

/// For a run that answers once: what comes after its answer has nowhere to go.
const NOTHING_BESIDE: (&str, &str) = ("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS", "1");

/// How the adapter learns what subagents work with. Claude Code has no setting that counts for all of them.
const SUBAGENT_MODEL: &str = "HOPPER_SUBAGENT_MODEL";
const SUBAGENT_EFFORT: &str = "HOPPER_SUBAGENT_EFFORT";

/// Where the adapter finds the prompt that goes in the place of Claude Code's own. Empty for a role that keeps that one.
/// With `--system-prompt-file` Claude Code never asks the adapter, and the server's rules would not reach the model.
const PROMPT: &str = "HOPPER_PROMPT";

/// Without these Claude Code goes by the person's own settings.
fn flags(set: &ModelChoice) -> Vec<String> {
    let model = set.model.iter().map(|model| ["--model", model]);
    let effort = set.effort.iter().map(|effort| ["--effort", effort]);
    let both = model.chain(effort).flatten();
    both.map(str::to_owned).collect()
}

/// Without the ones that ask a person, wander off, or reach the person's phone and their other sessions.
const TOOLS: &str = "Agent,Bash,Edit,Glob,Grep,LSP,NotebookEdit,Read,Skill,TaskCreate,TaskGet,\
                     TaskList,TaskStop,TaskUpdate,TodoWrite,WebFetch,WebSearch,Write";
const CHECKER_TOOLS: &str = "Bash,Read,Edit,Write";

/// What every session is started with, whatever it works on.
const FLAGS: [&str; 4] = [
    "--permission-mode",
    "dontAsk",
    // A form from a server waits for ever.
    "--strict-mcp-config",
    "--no-chrome",
];

/// What a Foreman is started with besides, before the folder of its skills.
const FOREMAN_FLAG: &str = "--plugin-dir";

/// The settings of every session and check, before the person's own plugins are turned off.
fn fixed_settings() -> Value {
    let allowed: Vec<&str> = TOOLS.split(',').chain(["mcp__hopper"]).collect();
    json!({
        "permissions": {"defaultMode": "dontAsk", "allow": allowed},
        "worktree": {"baseRef": "head"},
        "promptSuggestionEnabled": false,
    })
}

#[derive(Debug, Clone)]
pub struct Recipe {
    program: String,
    env: Vec<(String, String)>,
}

impl Recipe {
    /// What settings call this engine.
    pub const NAME: &str = "claude-code";

    /// The program under its usual name, wherever the `PATH` in `env` has it. For callers that may not name it.
    pub fn from_env(env: &[(String, String)]) -> Self {
        Self::new("claude", env.to_vec())
    }

    /// `env` is the person's environment as their login shell sets it. Claude Code runs in it when it answers one
    /// question. The host gives the same to a session.
    pub fn new(program: impl Into<String>, env: Vec<(String, String)>) -> Self {
        Self {
            program: program.into(),
            env,
        }
    }

    fn run(&self, args: &[&str], options: RunOptions<'_>) -> CommandOutput {
        let mut env: Vec<(&str, String)> = self
            .env
            .iter()
            .map(|(name, value)| (name.as_str(), value.clone()))
            .collect();
        let set = QUIET.into_iter().chain([NOTHING_BESIDE]);
        env.extend(set.map(|(name, value)| (name, value.to_owned())));
        SystemRunner.run(
            &self.program,
            args,
            RunOptions {
                env: &env,
                ..options
            },
        )
    }

    /// The settings of one session or check in `cwd`: ours, with the person's own plugins off. They stay installed, and
    /// on everywhere else. The ones a repository turns on for everybody who works in it stay on here too.
    fn settings(&self, cwd: &Path) -> Value {
        let listed = self.run(
            &["plugin", "list", "--json"],
            RunOptions {
                cwd: Some(cwd),
                timeout: Some(Duration::from_secs(20)),
                ..RunOptions::default()
            },
        );
        // Without the list the agent works all the same, with more in its prompt than it needs.
        let listed: Vec<Value> = serde_json::from_str(&listed.stdout).unwrap_or_default();
        let theirs = listed.iter().filter_map(|plugin| {
            let id = plugin["id"].as_str()?;
            let stays = id.ends_with("@builtin") || plugin["projectEnabled"] == true;
            (!stays).then(|| (id.to_owned(), Value::Bool(false)))
        });
        let mut settings = fixed_settings();
        settings["enabledPlugins"] = Value::Object(theirs.collect());
        settings
    }

    /// Only when it says so itself: an answer that cannot be read is left to the session, which then says what is
    /// wrong.
    fn is_signed_out(&self) -> bool {
        let said = self.run(&["auth", "status", "--json"], RunOptions::default());
        let said: Option<Value> = serde_json::from_str(&said.stdout).ok();
        said.is_some_and(|said| said["loggedIn"] == false)
    }
}

/// One model of the list. `default` is no model of its own: a blank setting means it, or what the person chose.
fn offered(row: &Value) -> Option<OfferedModel> {
    let name = row["value"].as_str().filter(|name| *name != "default")?;
    let efforts = row["supportedEffortLevels"].as_array();
    let efforts = efforts.into_iter().flatten().filter_map(Value::as_str);
    Some(OfferedModel {
        name: name.to_owned(),
        label: row["displayName"].as_str().unwrap_or(name).to_owned(),
        group: None,
        efforts: efforts.map(str::to_owned).collect(),
    })
}

/// What each model used, its subagents' share in it.
fn used(result: &Value) -> Vec<Used> {
    let models = result["modelUsage"].as_object().into_iter().flatten();
    let used = models.map(|(model, usage)| {
        let tokens = |name: &str| usage[name].as_u64().unwrap_or(0);
        Used {
            model: model.clone(),
            input: tokens("inputTokens"),
            output: tokens("outputTokens"),
            cache_read: tokens("cacheReadInputTokens"),
            cache_write: tokens("cacheCreationInputTokens"),
        }
    });
    used.collect()
}

/// Reads `2.1.355 (Claude Code)`.
fn version(said: &str) -> Option<[u32; 3]> {
    let digits = said.split_whitespace().next()?.split('-').next()?;
    let mut parts = digits.split('.').map(|part| part.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

/// A folder with one file in it, and where that is.
fn written(name: &str, text: &str) -> io::Result<(PrivateFolder, String)> {
    let folder = PrivateFolder::new()?;
    let path = folder.write(name, text)?;
    Ok((folder, path))
}

impl Engine for Recipe {
    fn can(&self) -> Can {
        Can {
            deliver_while_busy: true,
            tell_subagents_apart: true,
            efforts: &["low", "medium", "high", "xhigh", "max"],
            subagent_model: true,
            subagent_effort: true,
        }
    }

    fn installed(&self) -> Result<String, EngineError> {
        let said = self.run(&["--version"], RunOptions::default());
        if said.code == 127 {
            return Err(EngineError::NotInstalled(
                "Claude Code was not found. Install it, or put `claude` on the PATH of your login \
                 shell."
                    .into(),
            ));
        }
        let found = version(&said.stdout).filter(|_| said.code == 0);
        let Some(found) = found else {
            return Err(EngineError::NotInstalled(format!(
                "Claude Code did not say its version (exit code {}). Run `claude --version` to \
                 see why.",
                said.code
            )));
        };
        let dotted = |v: [u32; 3]| format!("{}.{}.{}", v[0], v[1], v[2]);
        if found < OLDEST {
            return Err(EngineError::NotInstalled(format!(
                "Claude Code {} is too old. Hopper needs {} or newer: run `claude update`.",
                dotted(found),
                dotted(OLDEST)
            )));
        }
        if self.is_signed_out() {
            return Err(EngineError::NotInstalled(
                "Claude Code is signed out. Run `claude auth login` on this machine.".into(),
            ));
        }
        Ok(dotted(found))
    }

    /// Claude Code has no command for it, but it tells a program that starts it which models there are. No prompt is
    /// sent.
    fn models(&self) -> Result<Vec<OfferedModel>, EngineError> {
        let ask = json!({
            "type": "control_request",
            "request_id": "models",
            "request": {"subtype": "initialize"},
        });
        let failed = |why: String| {
            EngineError::Failed(format!("Claude Code did not list its models: {why}"))
        };
        let ask = written("models.json", &format!("{ask}\n"));
        let (folder, ask) = ask.map_err(|error| failed(error.to_string()))?;
        let said = self.run(
            &[
                "--print",
                "--input-format",
                "stream-json",
                "--output-format",
                "stream-json",
                "--verbose",
                "--strict-mcp-config",
                "--no-chrome",
                "--no-session-persistence",
            ],
            RunOptions {
                cwd: Some(folder.path()),
                timeout: Some(Duration::from_secs(20)),
                stdin_file: Some(Path::new(&ask)),
                ..RunOptions::default()
            },
        );
        let lines = said.stdout.lines();
        let mut lines = lines.filter_map(|line| serde_json::from_str::<Value>(line).ok());
        let answer = lines.find(|line| line["type"] == "control_response");
        let answer = answer.unwrap_or_default();
        let Some(rows) = answer["response"]["response"]["models"].as_array() else {
            return Err(failed(format!("exit code {}", said.code)));
        };
        Ok(rows.iter().filter_map(offered).collect())
    }

    fn files(&self) -> Vec<File> {
        let own = [
            File {
                path: "claude-code/adapter/.claude-plugin/plugin.json",
                contents: include_bytes!("../../adapter/.claude-plugin/plugin.json"),
            },
            File {
                path: "claude-code/adapter/hooks/hooks.json",
                contents: code_rules::hooks_file(),
            },
            File {
                path: "claude-code/adapter/hooks/adapter.ts",
                contents: include_bytes!("../../adapter/hooks/adapter.ts"),
            },
            File {
                path: "claude-code/foreman/.claude-plugin/plugin.json",
                contents: include_bytes!("../foreman-plugin.json"),
            },
            File {
                path: FOREMAN_PROMPT,
                contents: hopper_engine::FOREMAN_PROMPT.as_bytes(),
            },
            File {
                path: "claude-code/adapter/agents/devils-advocate.md",
                contents: DEVILS_ADVOCATE.as_bytes(),
            },
        ];
        let skills = skill_files!(
            every: "claude-code/adapter",
            foreman: "claude-code/foreman",
            driving: include_bytes!("../driving.md")
        );
        own.into_iter().chain(skills).collect()
    }

    fn carried(&self, role: Role) -> Carried {
        let mut files = self.files();
        if role == Role::Operator {
            files.retain(|file| !file.path.starts_with("claude-code/foreman"));
        }
        let quiet = QUIET.map(|(name, value)| format!("{name}={value}"));
        let own = (role == Role::Foreman).then_some(FOREMAN_FLAG);
        let flags = FLAGS.into_iter().chain([TOOLS]).chain(own);
        let flags = flags.map(str::to_owned);
        let settings = fixed_settings().to_string();
        Carried {
            files,
            start: flags.chain(quiet).chain([settings]).collect(),
        }
    }

    fn command(&self, launch: &Launch) -> Result<Command, EngineError> {
        let file = |path: &str| launch.files.join(path).display().to_string();
        let mut args = vec![
            "--plugin-dir".to_owned(),
            file(ADAPTER),
            "--settings".to_owned(),
            self.settings(&launch.cwd).to_string(),
            "--tools".to_owned(),
            TOOLS.to_owned(),
        ];
        args.extend(FLAGS.map(str::to_owned));
        args.extend(flags(&launch.models.own));
        if let Some(conversation) = &launch.resume {
            let path = Path::new(&conversation.0);
            if !path.is_file() {
                return Err(EngineError::NoConversation);
            }
            args.extend(["--resume".to_owned(), conversation.0.clone()]);
        }
        let mut env = QUIET
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .to_vec();
        env.push((SERVER_VARIABLE.to_owned(), launch.server.clone()));
        env.push((KEY_VARIABLE.to_owned(), launch.key.reveal().to_owned()));
        // Empty where nothing is set, since the server's own environment may have a value.
        let ModelChoice { model, effort } = launch.models.subagents.clone();
        env.push((SUBAGENT_MODEL.to_owned(), model.unwrap_or_default()));
        env.push((SUBAGENT_EFFORT.to_owned(), effort.unwrap_or_default()));
        let prompt = match launch.role {
            Role::Foreman => {
                args.extend([FOREMAN_FLAG.to_owned(), file(FOREMAN_SKILLS)]);
                file(FOREMAN_PROMPT)
            }
            Role::Operator => String::new(),
        };
        env.push((PROMPT.to_owned(), prompt));
        Ok(Command {
            program: self.program.clone(),
            args,
            env,
        })
    }

    /// The adapter makes them there. A subagent's own subagent has its copy inside the other's.
    fn subagents_branch(&self, inside: &Path) -> Option<String> {
        let name = inside.file_name()?.to_str()?;
        let is_its = name.starts_with("agent-") && inside.parent()?.ends_with(".claude/worktrees");
        is_its.then(|| format!("worktree-{name}"))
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
        // Through a file, since a prompt may be long and one that starts with `-` would mean something else.
        let (folder, prompt) = match written("prompt.md", &once.prompt) {
            Ok(written) => written,
            Err(error) => {
                let why = format!("the question could not be written down: {error}");
                return EngineError::Failed(why).into();
            }
        };
        // Without one, our own folder: nobody else's files may join in.
        let cwd = once.cwd.as_deref().unwrap_or(folder.path());
        let (schema, settings) = (once.schema.to_string(), self.settings(cwd).to_string());
        // It has no tool that starts a subagent.
        let chosen = flags(&once.models.own);
        let mut args = vec![
            "--print",
            "--output-format",
            // Each message as it comes, so that a run that is stopped has said what it did.
            "stream-json",
            "--verbose",
            "--json-schema",
            &schema,
            "--settings",
            &settings,
            "--permission-mode",
            "dontAsk",
            "--tools",
            if once.cwd.is_some() {
                CHECKER_TOOLS
            } else {
                ""
            },
            "--strict-mcp-config",
            "--no-chrome",
            "--no-session-persistence",
        ];
        args.extend(chosen.iter().map(String::as_str));
        let said = self.run(
            &args,
            RunOptions {
                cwd: Some(cwd),
                timeout: Some(once.limit),
                stdin_file: Some(Path::new(&prompt)),
                ends_with_us: true,
                ..RunOptions::default()
            },
        );
        let record = transcript::streamed(&once.prompt, &said.stdout);
        if said.code == TIMED_OUT {
            return Answered {
                record,
                ..EngineError::TimedOut.into()
            };
        }
        // It says what went wrong in the same form.
        let lines = said.stdout.lines().rev();
        let mut lines = lines.filter_map(|line| serde_json::from_str::<Value>(line).ok());
        let result = lines.find(|line| line["type"] == "result");
        let result = result.unwrap_or_default();
        let answer = match &result["structured_output"] {
            Value::Null if said.code == 0 => Err(EngineError::Failed(
                "Claude Code gave no answer that fits the schema".into(),
            )),
            Value::Null => Err(EngineError::Failed(format!(
                "Claude Code ended with exit code {}",
                said.code
            ))),
            fits => Ok(fits.clone()),
        };
        Answered {
            answer,
            used: used(&result),
            record,
        }
    }
}
