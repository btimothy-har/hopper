//! The way to the agents' terminals: one command that does whatever is still missing.

use crate::client;
use crate::install::Place as Installed;
use hopper_domain::fleet::view_name;
use hopper_domain::{AgentId, FloorId, SessionId, WorksiteKey};
use hopper_host::SystemRandom;
use hopper_host::git::{self, Checkout, Context};
use hopper_host::run::SystemRunner;
use hopper_host::terminals::{
    After, KeysAsPressed, TerminalError, View, has_pressed_enter, mark_trouble,
};
use hopper_protocol::{
    AddWorksite, Agent, AgentState, AgentTerminal, AgentsResponse, Person, StartForeman,
    WorksitesResponse,
};
use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::io::{IsTerminal, stdin, stdout};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime};

/// How long the server and the terminals may disagree about an agent, for example while it is being restarted.
const SETTLING: Duration = Duration::from_secs(30);
const LOOK_AGAIN: Duration = Duration::from_millis(200);

/// The command that a view runs. It is for this program alone, so the help leaves it out.
pub const VIEW: &str = "view";
/// How often the views below a Foreman's are compared with the open Jobs.
const IN_STEP: Duration = Duration::from_secs(1);

/// The one way in. It opens the Floor of the current folder. In a workspace of the app the Foreman gets a tab there,
/// with its Operators listed below it. Any other terminal is put on the Foreman, or on the Operator of `job`.
pub fn open(job: Option<&str>) -> Result<(), String> {
    let here = Path::new(".").canonicalize();
    let here = here.map_err(|e| format!("this folder cannot be read: {e}"))?;
    let hopper = Hopper::reach()?;
    if let Some(name) = job.map(str::trim) {
        needs_a_terminal()?;
        let operator = hopper.operator(name, &here)?;
        let again = format!("hopper open {}", quoted(name));
        return hopper.sit_with(&operator, &again);
    }
    let key = hopper.worksite_around(&here)?;
    // Both answer with what is there when there is one.
    let worksite = AddWorksite {
        key: key.clone(),
        label: None,
    };
    hopper.post::<serde_json::Value>("/api/v1/worksites", &worksite)?;
    let agent: Agent = hopper.post(
        "/api/v1/foremen",
        &StartForeman {
            worksite: key.clone(),
        },
    )?;
    let id = agent_id(&agent)?;
    if let Some(window) = hopper.installed.window() {
        let look = Look::new()?;
        let program = look.program(id);
        let view = View {
            of: id.as_str(),
            name: &format!("view-{}", &id.as_str()[id.as_str().len() - 8..]),
            program: &program,
            cwd: Path::new(key.as_str()),
            env: &look.env,
        };
        let shown = window.show(&SystemRunner, &view, "floor");
        if shown.map_err(|why| why.to_string())? {
            return Ok(());
        }
    }
    needs_a_terminal()?;
    hopper.sit_with(&agent, "hopper open")
}

/// What runs in a view: this terminal shows one agent for as long as that is open, also while it has ended. The view of
/// a Foreman keeps those of its Operators below it.
pub fn view(id: &str) -> Result<(), String> {
    needs_a_terminal()?;
    let id = AgentId::parse(id).map_err(|refusal| refusal.message)?;
    let mut keeps_in_step = false;
    // Opening the Foreman starts it. An Operator that ended is started when somebody asks for that.
    let mut may_start = None;
    loop {
        let parted = Hopper::reach().and_then(|hopper| {
            let now: AgentTerminal = hopper.get(&format!("/api/v1/agents/{id}/terminal"))?;
            if let Person::Foreman { floor_id, .. } = &now.agent.person
                && !keeps_in_step
            {
                keeps_in_step = true;
                let floor = floor_id.clone();
                std::thread::spawn(move || keep_in_step(&floor));
            }
            let is_foreman = matches!(now.agent.person, Person::Foreman { .. });
            hopper.talk_to(&now.agent, may_start.unwrap_or(is_foreman))
        });
        match parted {
            Ok(Parted::Left | Parted::Closed) => return Ok(()),
            Ok(Parted::Ended { why }) => {
                say!("It has ended. {why}. Press Enter to start it again");
            }
            Err(why) => say!("{why}. Press Enter to try again"),
        }
        mark_trouble(true);
        may_start = Some(loop {
            if has_pressed_enter(IN_STEP) {
                break true;
            }
            if has_started(&id) {
                break false;
            }
        });
        mark_trouble(false);
    }
}

/// Why an agent's program does not run, while it can be started again.
fn why_ended(state: &AgentState) -> Option<String> {
    match state {
        AgentState::Ended { why, .. } => Some(why.clone()),
        AgentState::Stopped => Some("You stopped it".to_owned()),
        _ => None,
    }
}

/// Whether an agent that had ended was started or closed by somebody else.
fn has_started(id: &AgentId) -> bool {
    let now = Hopper::find()
        .and_then(|hopper| hopper.get::<AgentTerminal>(&format!("/api/v1/agents/{id}/terminal")));
    now.is_ok_and(|now| why_ended(&now.agent.state).is_none())
}

/// Lists every open Job of a Floor below this terminal, for as long as this program runs. The view of a Job that is
/// closed ends by itself. While the server is away nothing changes.
fn keep_in_step(floor: &FloorId) {
    let Ok(look) = Look::new() else { return };
    loop {
        if let Ok(hopper) = Hopper::find()
            && let Some(window) = hopper.installed.window()
            && let Ok(mut jobs) = hopper.open_jobs()
        {
            jobs.retain(
                |job| matches!(&job.person, Person::Operator { floor_id, .. } if floor_id == floor),
            );
            let found: Vec<_> = jobs
                .iter()
                .filter_map(|job| {
                    let id = agent_id(job).ok()?;
                    let name = view_name(job_name(job)?);
                    Some((id, name, look.program(id), job.worksite.as_str()))
                })
                .collect();
            let views: Vec<View<'_>> = found
                .iter()
                .map(|(id, name, program, worksite)| View {
                    of: id.as_str(),
                    name,
                    program,
                    cwd: Path::new(*worksite),
                    env: &look.env,
                })
                .collect();
            // What is missing is tried again the next time.
            let _ = window.nest(&views);
        }
        sleep(IN_STEP);
    }
}

/// How a view is started: this very program, with what it needs of this environment to find the same server and app.
struct Look {
    program: String,
    env: BTreeMap<String, String>,
}

impl Look {
    fn new() -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| format!("find this program: {e}"))?;
        let is_wanted = |name: &str| {
            matches!(name, "PATH" | "HOME" | "HOPPER_HOME") || name.starts_with("XDG_")
        };
        Ok(Self {
            program: program.display().to_string(),
            env: std::env::vars()
                .filter(|(name, _)| is_wanted(name))
                .collect(),
        })
    }

    fn program(&self, id: &AgentId) -> Vec<String> {
        vec![self.program.clone(), VIEW.to_owned(), id.to_string()]
    }
}

/// Lists the open Jobs of every worksite.
pub fn jobs() -> Result<(), String> {
    let jobs = Hopper::reach()?.open_jobs()?;
    if jobs.is_empty() {
        say!("No Job is open. The Foreman opens them: `hopper open`");
        return Ok(());
    }
    let rows: Vec<[String; 5]> = jobs.iter().map(row).collect();
    let titles = ["JOB", "LEVEL", "TICKETS", "WORKSITE", "STATE"].map(str::to_owned);
    let width = |column: usize| {
        let cells = rows.iter().chain([&titles]);
        cells.map(|row| row[column].chars().count()).max()
    };
    let [name, level, tickets, worksite] =
        [0, 1, 2, 3].map(|column| width(column).unwrap_or_default());
    for row in [&titles].into_iter().chain(&rows) {
        let [a, b, c, d, state] = row;
        say!("{a:name$}  {b:level$}  {c:tickets$}  {d:worksite$}  {state}");
    }
    Ok(())
}

fn row(job: &Agent) -> [String; 5] {
    let tickets: Vec<String> = job.holds.iter().map(|t| format!("#{}", t.number)).collect();
    let state = match &job.state {
        AgentState::Starting { .. } => "starting".to_owned(),
        AgentState::Idle | AgentState::Done => "at rest".to_owned(),
        AgentState::Working => "working".to_owned(),
        AgentState::Blocked { .. } => "waits for you at its terminal".to_owned(),
        AgentState::Failed { line } => format!("failed: {line}"),
        AgentState::Unknown => "unknown".to_owned(),
        AgentState::Ended { why, again: None } => format!("ended: {why}"),
        AgentState::Ended { why, .. } => format!("ended, and Hopper starts it again: {why}"),
        AgentState::Stopped => "stopped by you".to_owned(),
        AgentState::Closed { .. } => "closed".to_owned(),
    };
    let state = match job.checking {
        Some(step) => format!("{state}, step {step} is being checked"),
        None => state,
    };
    [
        job_name(job).unwrap_or_default().to_owned(),
        job.level.map_or("", |level| level.as_str()).to_owned(),
        tickets.join(" "),
        job.worksite.folder_name().to_owned(),
        state,
    ]
}

fn job_name(agent: &Agent) -> Option<&str> {
    match &agent.person {
        Person::Operator { job, .. } => Some(&job.name),
        _ => None,
    }
}

/// Whether a folder is in the agent's worksite or in its working copy.
fn is_at(agent: &Agent, folder: &Path) -> bool {
    let copy = agent.copy.as_ref().map(|copy| Path::new(&copy.path));
    folder.starts_with(agent.worksite.as_str()) || copy.is_some_and(|copy| folder.starts_with(copy))
}

fn needs_a_terminal() -> Result<(), String> {
    if stdin().is_terminal() && stdout().is_terminal() {
        Ok(())
    } else {
        Err("this puts you at an agent's terminal, so run it in a terminal".to_owned())
    }
}

/// How a person and an agent's terminal parted.
enum Parted {
    /// The person left, and the agent goes on.
    Left,
    /// The agent is closed for good.
    Closed,
    Ended {
        why: String,
    },
}

fn agent_id(agent: &Agent) -> Result<&AgentId, String> {
    match &agent.person {
        Person::Foreman { agent_id, .. } | Person::Operator { agent_id, .. } => Ok(agent_id),
        Person::Human | Person::Program => Err("that is no agent".to_owned()),
    }
}

/// What an agent is called in a sentence.
fn who(agent: &Agent) -> String {
    match job_name(agent) {
        Some(name) => format!("The Operator of {name}"),
        None => format!("The Foreman of {}", agent.worksite.folder_name()),
    }
}

/// The worksite in a repository that is nearest around a folder.
fn nearest(
    keys: impl Iterator<Item = WorksiteKey>,
    here: &Path,
    main: &Path,
) -> Option<WorksiteKey> {
    let around = keys.filter(|key| {
        let folder = Path::new(key.as_str());
        here.starts_with(folder) && folder.starts_with(main)
    });
    around.max_by_key(|key| key.as_str().len())
}

fn worksite_key(folder: &Path) -> Result<WorksiteKey, String> {
    if folder.parent().is_none() {
        let why = "a Foreman needs a folder, and not the whole disk: go to one first";
        return Err(why.to_owned());
    }
    let text = folder.to_str().ok_or("that folder's name is not text")?;
    WorksiteKey::parse(text).map_err(|refusal| refusal.message)
}

/// A word as a shell takes it.
fn quoted(word: &str) -> String {
    let is_plain = |c: char| c.is_alphanumeric() || "/._-+@".contains(c);
    if !word.is_empty() && !word.starts_with('-') && word.chars().all(is_plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

/// The server on this machine, which answers.
struct Hopper {
    installed: Installed,
    address: String,
    key: String,
}

impl Hopper {
    /// The server that runs, if one does.
    fn find() -> Result<Self, String> {
        let installed = Installed::find()?;
        Ok(Self {
            address: installed.address()?,
            key: installed.folders.read_key()?,
            installed,
        })
    }

    /// Starts the server when it is installed and does not run.
    fn reach() -> Result<Self, String> {
        let installed = Installed::find()?;
        let address = match installed.address() {
            Ok(address) => address,
            Err(_) if installed.is_installed() => {
                say_err!("Starting Hopper's server.");
                installed.start()?
            }
            Err(_) => {
                let why = "Hopper's server does not run and is not installed: run `hopper install`";
                return Err(why.to_owned());
            }
        };
        let key = installed.folders.read_key()?;
        Ok(Self {
            installed,
            address,
            key,
        })
    }

    fn ask<T: DeserializeOwned>(&self, method: &str, path: &str, body: &str) -> Result<T, String> {
        let answer = client::request(&self.address, method, path, Some(&self.key), body)?;
        serde_json::from_slice(&answer)
            .map_err(|e| format!("the server is of another version ({e}): run `hopper install`"))
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        self.ask("GET", path, "")
    }

    fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl serde::Serialize,
    ) -> Result<T, String> {
        let body = serde_json::to_string(body).map_err(|e| e.to_string())?;
        self.ask("POST", path, &body)
    }

    fn open_jobs(&self) -> Result<Vec<Agent>, String> {
        let mut all: AgentsResponse = self.get("/api/v1/agents")?;
        all.agents.retain(|agent| job_name(agent).is_some());
        Ok(all.agents)
    }

    /// The worksite that somebody in this folder means: the nearest one in the repository, or the repository's main
    /// checkout. Outside a repository it is the folder itself.
    fn worksite_around(&self, here: &Path) -> Result<WorksiteKey, String> {
        let context = Context {
            runner: &SystemRunner,
            random: &SystemRandom,
            pause: &std::thread::sleep,
            clock: &std::time::Instant::now,
            now: SystemTime::now(),
            copies: PathBuf::new(),
            checkout: Checkout::default(),
            ssh_command: None,
        };
        let Ok(repository) = git::find_repository(&context, here) else {
            return worksite_key(here);
        };
        let known: WorksitesResponse = self.get("/api/v1/worksites")?;
        // An inactive one counts, so that it is said to be inactive and no other is added in its place.
        let keys = known.worksites.into_iter().chain(known.inactive);
        let keys = keys.map(|worksite| worksite.key);
        match nearest(keys, here, &repository.main) {
            Some(nearest) => Ok(nearest),
            None => worksite_key(&repository.main),
        }
    }

    /// The Operator of an open Job. When several have the name, it is the one whose folder this is.
    fn operator(&self, name: &str, here: &Path) -> Result<Agent, String> {
        let mut found = self.open_jobs()?;
        found.retain(|agent| job_name(agent) == Some(name));
        if found.len() > 1 && found.iter().any(|agent| is_at(agent, here)) {
            found.retain(|agent| is_at(agent, here));
        }
        match found.as_slice() {
            [] => Err("no open Job has that name: `hopper jobs` lists them".to_owned()),
            [_] => Ok(found.remove(0)),
            several => {
                let folders: Vec<&str> = several.iter().map(|a| a.worksite.as_str()).collect();
                Err(format!(
                    "several Jobs have that name: run this again in the folder of one of them ({})",
                    folders.join(", ")
                ))
            }
        }
    }

    /// Puts the person's own terminal on an agent until they leave. `again` is the command that comes back here.
    fn sit_with(&self, agent: &Agent, again: &str) -> Result<(), String> {
        let who = who(agent);
        match self.talk_to(agent, true)? {
            Parted::Left => say!("{who} goes on. `{again}` brings you back"),
            Parted::Closed => return Err(format!("{who} was closed")),
            Parted::Ended { why } => say!("{who} has ended. {why}. `{again}` starts it again"),
        }
        Ok(())
    }

    /// Puts this terminal on an agent, and on the next terminal it gets, until the person leaves or the agent ends.
    /// `may_start` is about an agent that has ended before that. What the person types while there is no terminal is for
    /// the next one.
    fn talk_to(&self, agent: &Agent, may_start: bool) -> Result<Parted, String> {
        let keys = KeysAsPressed::here();
        let parted = self.follow(agent, may_start);
        // After leaving, what is typed is for the shell.
        if let Some(keys) = &keys
            && !matches!(parted, Ok(Parted::Left))
        {
            keys.forget();
        }
        parted
    }

    fn follow(&self, agent: &Agent, may_start: bool) -> Result<Parted, String> {
        let who = who(agent);
        let id = agent_id(agent)?;
        let path = |what: &str| format!("/api/v1/agents/{id}/{what}");
        let mut left_behind: Option<SessionId> = None;
        let mut has_restarted = false;
        let mut said: Option<String> = None;
        let mut since = Instant::now();
        loop {
            let is_settling = since.elapsed() < SETTLING;
            let now: AgentTerminal = match self.get(&path("terminal")) {
                Ok(now) => now,
                // A server that is being upgraded is back in a moment.
                Err(_) if left_behind.is_some() && is_settling => {
                    sleep(LOOK_AGAIN);
                    continue;
                }
                Err(why) => return Err(why),
            };
            let waits = waits_line(&who, &now.agent.state);
            // Whoever sits at it waits for its next terminal. Whoever comes now has it started at once.
            let comes_back = matches!(now.agent.state, AgentState::Ended { again: Some(_), .. });
            let why = why_ended(&now.agent.state);
            if let Some(why) = why.filter(|_| !(comes_back && left_behind.is_some())) {
                if has_restarted && left_behind.is_none() {
                    return Err(format!("{who} does not start. {why}"));
                }
                if left_behind.is_some() || !may_start {
                    return Ok(Parted::Ended { why });
                }
                self.ask::<Agent>("POST", &path("restart"), "")?;
                has_restarted = true;
                since = Instant::now();
                continue;
            }
            match (now.agent.state, now.session) {
                (AgentState::Closed { .. }, _) => return Ok(Parted::Closed),
                (state, Some(session)) if left_behind.as_ref() != Some(&session) => {
                    let terminals = self.installed.terminals_at(now.socket.into());
                    match terminals.attach(&session) {
                        Ok(After::Left) => return Ok(Parted::Left),
                        Ok(After::Ended) => {
                            left_behind = Some(session);
                            since = Instant::now();
                            continue;
                        }
                        // It is known a moment before it is there, and until the server has seen that it ended.
                        Err(
                            TerminalError::NoSuchSession
                            | TerminalError::HasEnded
                            | TerminalError::NoCore
                            | TerminalError::CoreUnreachable(_),
                        ) if is_settling => {}
                        Err(why) => {
                            return Err(match state {
                                AgentState::Failed { line } => format!("{who}: {line}"),
                                _ => format!("{who}: {why}"),
                            });
                        }
                    }
                }
                (_, Some(_)) if !is_settling => {
                    return Err(format!("{who} lost its terminal"));
                }
                // It has no terminal yet. A working copy can take minutes to make.
                _ => {}
            }
            if said.as_ref() != Some(&waits) {
                say_err!("{waits}");
                said = Some(waits);
            }
            sleep(LOOK_AGAIN);
        }
    }
}

/// What is printed of an agent that has no terminal yet.
fn waits_line(who: &str, state: &AgentState) -> String {
    match state {
        AgentState::Starting { line: Some(line) } => line.clone(),
        AgentState::Ended { why, .. } => format!("{who} has ended. {why}. Hopper starts it again."),
        _ => format!("{who} is starting."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_start_that_waits_for_the_set_up_command_says_so_in_place_of_starting() {
        let line = Some("Running the worksite's set-up command.".to_owned());
        let waits = waits_line("kestrel", &AgentState::Starting { line });
        assert_eq!(waits, "Running the worksite's set-up command.");
        let waits = waits_line("kestrel", &AgentState::Starting { line: None });
        assert_eq!(waits, "kestrel is starting.");
    }

    #[test]
    fn a_job_says_which_step_is_checked_beside_what_it_does() {
        let state = |state: AgentState, checking| {
            let person = json!({"kind": "operator", "agent_id": "ag_0000000000000002",
                "floor_id": "fl_0000000000000001",
                "job": {"id": "jb_0000000000000001", "name": "kestrel"}});
            let [.., shown] = row(&Agent {
                person: serde_json::from_value(person).expect("an operator"),
                worksite: worksite_key(Path::new("/work")).expect("a worksite"),
                conversation_id: 1,
                state,
                since: None,
                holds: Vec::new(),
                copy: None,
                level: None,
                checking,
                outdated: false,
            });
            shown
        };
        let working = state(AgentState::Working, Some(2));
        assert_eq!(working, "working, step 2 is being checked");
        assert_eq!(state(AgentState::Working, None), "working");
        // The call was cut off, and the check goes on.
        let at_rest = state(AgentState::Idle, Some(2));
        assert_eq!(at_rest, "at rest, step 2 is being checked");
    }

    #[test]
    fn a_command_can_be_copied_as_it_is_shown() {
        for (word, shown) in [
            ("/work/my.repo", "/work/my.repo"),
            ("fix-login", "fix-login"),
            ("fix the login", "'fix the login'"),
            ("it's", r"'it'\''s'"),
            ("$HOME", "'$HOME'"),
            ("~", "'~'"),
            ("-x", "'-x'"),
        ] {
            assert_eq!(quoted(word), shown);
        }
    }

    #[test]
    fn the_nearest_worksite_around_a_folder_is_the_one_that_is_meant() {
        let key = |path| worksite_key(Path::new(path)).expect("a worksite");
        let keys = [key("/work/repo"), key("/work/repo/web"), key("/work")];
        let here = Path::new("/work/repo/web/src");
        let found = nearest(keys.into_iter(), here, Path::new("/work/repo"));
        assert_eq!(found, Some(key("/work/repo/web")));
    }

    #[test]
    fn the_whole_disk_is_no_worksite() {
        assert!(worksite_key(Path::new("/")).is_err());
        assert!(worksite_key(Path::new("/work")).is_ok());
    }
}
