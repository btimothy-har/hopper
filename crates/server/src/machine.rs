//! What the crew needs from the machine: working copies, terminals, the person's environment and an engine. A trait, so
//! that the crew's own rules can be tested without any of them.

use crate::Folders;
use crate::engines::{Engines, Runs, Work};
use crate::settings::SettingsFile;
use crate::waits::Times;
use hopper_domain::fleet::{Finding, LeftBehind, SetupFailed};
use hopper_domain::leftovers::{Thing, Touch};
use hopper_domain::outbox::Outcome;
use hopper_domain::routines::Zones;
use hopper_domain::walkthroughs::{Compared, FileChange, NamedChange};
use hopper_domain::{FloorId, JobId, Refusal, SessionId, WorksiteKey};
use hopper_engine::{Engine, ModelChoice};
use hopper_host::git::{
    self, Checkout, Cleared, Context, FloorFolder, GitError, Recording, Removed, Repository, Setup,
    WorkingCopy,
};
use hopper_host::run::{self, SystemRunner};
use hopper_host::terminals::{
    Carries, Key, News, Session, Start, TerminalError, Terminals, core_socket,
};
use hopper_host::{SystemRandom, SystemZones, shell, unpack};
use hopper_protocol::Person;
use hopper_store::{AgentRecord, CopyRecord};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;

/// What git says of the change that a walkthrough shows.
pub(crate) struct Comparison {
    /// Each changed file, and those that a stop shows beside them.
    pub files: Vec<FileChange>,
    /// `None` when there is nothing that could have changed.
    pub shows: Option<Compared>,
    /// How many commits a named change has.
    pub commits: u32,
    /// The newest of them, each with its id and its title.
    pub newest: Vec<(String, String)>,
}

/// Why there is none.
pub(crate) enum NoComparison {
    /// What the agent named cannot be compared.
    Refused(Refusal),
    Git(String),
}

impl From<git::GitError> for NoComparison {
    fn from(e: git::GitError) -> Self {
        Self::Git(e.message)
    }
}

/// What the work in a working copy changes, as its files are now.
pub(crate) fn work_in(
    copy: &CopyRecord,
    shown: &BTreeSet<String>,
) -> Result<Comparison, NoComparison> {
    let folder = Path::new(&copy.path);
    let from = git::base_commit(folder, &copy.base, &SystemRunner)?;
    let to = git::capture_tree(folder, &SystemRunner)?;
    Ok(Comparison {
        files: git::changes(folder, (&from, &to), shown, &SystemRunner)?,
        shows: Some(Compared::Work { from }),
        commits: 0,
        newest: Vec::new(),
    })
}

/// A change that an agent named, in any checkout of the repository.
pub(crate) fn named_in(
    folder: &Path,
    change: &NamedChange,
    shown: &BTreeSet<String>,
) -> Result<Comparison, NoComparison> {
    let ends = git::ends(folder, change.from.as_ref(), &change.to, &SystemRunner)?
        .map_err(NoComparison::Refused)?;
    Ok(Comparison {
        files: git::changes(folder, (&ends.base, &ends.to), shown, &SystemRunner)?,
        shows: Some(Compared::Commits {
            pulls: change.pulls.clone(),
            from: ends.from,
            to: ends.to,
        }),
        commits: ends.commits,
        newest: ends.newest,
    })
}

/// An engine, and the environment its sessions run in.
#[derive(Clone)]
pub(crate) struct Ready {
    pub engine: Arc<dyn Engine>,
    pub env: Vec<(String, String)>,
}

impl Ready {
    /// Asked each time an engine is to work, since the person may remove it or sign out at any time.
    pub fn check(self) -> Result<Self, String> {
        self.engine.installed().map_err(|e| e.to_string())?;
        Ok(self)
    }
}

/// Waits for the next news of the sessions, for as long as it is told.
pub(crate) type Watching = Box<dyn FnMut(Duration) -> Option<News> + Send>;

/// Errors are words for the person.
pub(crate) trait Machine: Send + Sync {
    /// The engine that was the default before sessions had a name for theirs.
    fn earlier_engine(&self) -> String;
    /// The names of all engines there are, the first one first.
    fn engines(&self) -> Vec<String>;
    /// The time zones, and the one that this machine is in.
    fn zones(&self) -> &dyn Zones;
    /// How long the check of a blueprint's step may take.
    fn check_limit(&self) -> Duration;

    /// How long an answer to a call is waited for and looked for.
    fn answer_times(&self) -> Times {
        Times::default()
    }
    /// How long a routine waits for its foreman's checkout to be brought up to date.
    fn refresh_limit(&self) -> Duration {
        Duration::from_secs(20)
    }
    /// How long whoever closes or restarts an agent waits while it is looked whether its session is gone.
    fn look_limit(&self) -> Duration;
    /// The name of the engine that is to do this work in a worksite.
    fn engine_for(&self, worksite: &WorksiteKey, work: Work) -> String;
    /// What is set about a model on an engine, for work in a worksite.
    fn model_for(&self, worksite: &WorksiteKey, engine: &str, runs: Runs) -> ModelChoice;
    /// An engine by its name, to ask about it or to read a transcript. Whether it is installed is another question.
    fn engine(&self, name: &str) -> Result<Ready, String>;
    /// The same in the environment that the person's shell sets up now. Whatever runs the engine asks
    /// for it: the start of an agent, a check and a summary.
    fn engine_afresh(&self, name: &str) -> Result<Ready, String>;
    /// What the person's login shell sets up now, without what Hopper adds for an agent.
    fn env_afresh(&self) -> Result<Vec<(String, String)>, String>;
    /// Runs the command that sends a text, once and to its end, with this input and in this environment alone.
    fn send(&self, command: &str, input: &str, env: &[(String, String)]) -> Outcome;
    /// Unpacks the engine's files and answers with their folder.
    fn unpack(&self, engine: &dyn Engine) -> Result<PathBuf, String>;
    /// An engine for what it can say of itself without the person's environment, which takes a shell to learn.
    fn engine_unasked(&self, name: &str) -> Option<Arc<dyn Engine>>;
    /// What the program of a session was started with, without a word to what holds the terminals.
    fn carries(&self, pid: i32) -> Option<Carries>;
    /// Says beside it what there is to say of the remote.
    fn make_copy(
        &self,
        worksite: &WorksiteKey,
        job: &str,
        running: &dyn Fn(bool),
    ) -> Result<(CopyRecord, Option<Finding>), String>;
    /// Whether the person set that checkouts of a worksite leave some folders out.
    fn has_only_some_folders(&self, worksite: &WorksiteKey) -> bool;
    /// Says what became of it.
    fn remove_copy(&self, worksite: &WorksiteKey, copy: &CopyRecord) -> String;
    /// Removes the copy of a job that closes, and its branch when that has landed. `is_ours` is asked about any other
    /// branch the copy is on. Answers also with the ref that keeps each deleted branch, by the branch.
    fn close_copy(
        &self,
        worksite: &WorksiteKey,
        copy: &CopyRecord,
        is_ours: &dyn Fn(&str) -> bool,
    ) -> Result<(Removed, Vec<(String, String)>), String>;
    /// The main checkout of the repository a worksite is in, which names the repository from then on.
    fn repository(&self, worksite: &WorksiteKey) -> Result<String, String>;
    /// Whether that repository has a remote that work is pushed to.
    fn has_remote(&self, worksite: &WorksiteKey) -> Result<bool, String>;
    /// What a session's environment needs so that git records what it does to that repository. `count` is the
    /// `GIT_CONFIG_COUNT` that the environment has.
    fn recording(
        &self,
        repository: &str,
        job: Option<&JobId>,
        session: &SessionId,
        count: Option<&str>,
    ) -> Result<Vec<(String, String)>, String>;
    /// Hands over what was recorded since the last time. It is handed over again when `keep` fails.
    fn take_records(&self, keep: &dyn Fn(Vec<Touch>) -> Result<(), String>) -> Result<(), String>;
    /// The new name of a branch that was renamed.
    fn renamed(&self, repository: &str, branch: &str) -> Option<String>;
    /// Which of these are not there any more, given when each was made.
    fn missing(&self, repository: &str, things: &[(Thing, i64)]) -> Result<Vec<Thing>, String>;
    /// Clears a branch or worktree away, unless it is in use or was used after `since`.
    fn clear(&self, repository: &str, thing: &Thing, since: i64) -> Result<Cleared, String>;
    /// Lets go of the last commit of a deleted branch.
    fn forget_kept(&self, repository: &str, kept: &str) -> Result<(), String>;
    /// The folder a foreman works in, made when it is not there: a checkout of its own, or the worksite outside git
    /// and before the first commit.
    /// Says beside it what did not go well and does not keep the foreman from the folder.
    fn floor_folder(
        &self,
        worksite: &WorksiteKey,
        floor: &FloorId,
        running: &dyn Fn(bool),
    ) -> Result<FloorFolder, String>;
    /// Brings that checkout up to date, unless it would lose something. `may_move` is asked right before.
    fn refresh_floor_folder(
        &self,
        worksite: &WorksiteKey,
        floor: &FloorId,
        may_move: &dyn Fn() -> bool,
    ) -> Result<Option<LeftBehind>, String>;
    /// Says what became of that checkout, when there was one.
    fn remove_floor_folder(&self, worksite: &WorksiteKey, floor: &FloorId) -> Option<Removed>;
    /// Which of a worksite's working copies belong to the repository that `new` is in, the checkout of `floor` among
    /// them. Changes nothing.
    fn recognise(
        &self,
        worksite: &WorksiteKey,
        new: &WorksiteKey,
        copies: &[PathBuf],
        floor: Option<&FloorId>,
    ) -> Result<Recognised, String>;
    /// Has git work again in the working copies of the repository that a folder is in, and makes sure of it in `open`.
    fn reconnect(&self, folder: &WorksiteKey, open: &[PathBuf]) -> Result<(), String>;
    /// The files of a working copy as they are now, as a git tree.
    fn tree(&self, copy: &CopyRecord) -> Result<String, String>;
    /// Makes the files of a working copy what they were when that tree was taken.
    fn put_back(&self, copy: &CopyRecord, tree: &str) -> Result<(), String>;
    /// The commit that a working copy's branch started from.
    fn base(&self, copy: &CopyRecord) -> Result<String, String>;
    /// The files that differ between two trees.
    fn changed(&self, copy: &CopyRecord, from: &str, to: &str) -> Result<Vec<String>, String>;
    /// A change line by line, and the files of `shown` that it leaves alone: the one that is named, or else the agent's
    /// work as its files are now. A foreman has none.
    fn compare(
        &self,
        agent: &AgentRecord,
        named: Option<&NamedChange>,
        shown: &BTreeSet<String>,
    ) -> Result<Comparison, NoComparison>;
    /// Makes sure that something runs which can hold terminals. Never stops or restarts it.
    fn wake(&self) -> Result<(), String>;
    /// Where that listens.
    fn socket(&self) -> &Path;
    fn start(&self, start: &Start<'_>) -> Result<(), TerminalError>;
    fn end(&self, session: &SessionId) -> Result<(), TerminalError>;
    /// What runs of a session now, for whoever has to end it when this server cannot any more.
    fn note(&self, session: &SessionId) -> Result<String, TerminalError>;
    /// Ends a session with what was noted of it.
    fn end_noted(&self, session: &SessionId, noted: &str) -> Result<(), TerminalError>;
    fn list(&self) -> Result<Vec<Session>, TerminalError>;
    fn press(&self, session: &SessionId, key: Key) -> Result<(), TerminalError>;
    fn screen(&self, session: &SessionId) -> Result<String, TerminalError>;
    fn watch(&self) -> Watching;
}

pub(crate) struct Recognised {
    /// The working copies that belong to the repository in the new folder.
    pub own: Vec<PathBuf>,
    /// The main checkouts that the repository had, and that are not there any more.
    pub were: Vec<String>,
    /// The checkout that the floor has now.
    pub checkout: Option<PathBuf>,
}

pub(crate) struct RealMachine {
    terminals: Terminals,
    engines: Engines,
    /// What the person's login shell said last, for whatever runs no engine. A shell takes seconds to ask.
    env: Mutex<Option<Vec<(String, String)>>>,
    unpacked: PathBuf,
    copies: PathBuf,
    /// Calls this program from git's hooks.
    recorder: Vec<String>,
    records: PathBuf,
    /// Held while the records are read, so that they are handed over once.
    taking: Mutex<()>,
    settings: Arc<SettingsFile>,
    /// Holds `true` once the server was told to stop.
    stopping: watch::Receiver<bool>,
}

/// A signal that stops everything of the server at once reaches a set-up command and the server itself, in no order.
/// This is how long the server may be behind the command in hearing it.
const STOP_HEARD_WITHIN: Duration = Duration::from_secs(2);

/// Whether the server was told to stop, waiting for a while for the word of it.
fn told_to_stop(stopping: &watch::Receiver<bool>, within: Duration) -> bool {
    let until = Instant::now() + within;
    loop {
        if *stopping.borrow() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

impl RealMachine {
    pub fn new(
        folders: &Folders,
        settings: Arc<SettingsFile>,
        engines: Engines,
        stopping: watch::Receiver<bool>,
    ) -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|e| format!("find this program: {e}"))?;
        let socket = core_socket(|name| std::env::var_os(name)).ok_or("set HOME")?;
        let owner = folders.state().display().to_string();
        let launcher = vec![program.display().to_string(), crate::HOLD.to_owned()];
        let recorder = vec![program.display().to_string(), crate::RECORD.to_owned()];
        Ok(Self {
            terminals: Terminals::new(socket, &owner, launcher),
            engines,
            env: Mutex::new(None),
            unpacked: folders.state().join("engines"),
            copies: folders.state().join("copies"),
            recorder,
            records: folders.state().join("touched.log"),
            taking: Mutex::new(()),
            settings,
            stopping,
        })
    }

    fn with_git<T>(&self, work: impl FnOnce(&Context<'_>) -> T) -> T {
        self.with_checkout(Checkout::default(), work)
    }

    /// For what makes or finds the checkouts of a worksite.
    fn at_worksite<T>(
        &self,
        worksite: &WorksiteKey,
        work: impl FnOnce(&Context<'_>, &Path) -> T,
    ) -> T {
        let set = self.settings.now().copies.remove(worksite);
        let checkout = set.map_or_else(Checkout::default, |set| Checkout {
            folder: set.folder.map(PathBuf::from),
            only: set.only,
        });
        self.with_checkout(checkout, |ctx| work(ctx, Path::new(worksite.as_str())))
    }

    fn with_checkout<T>(&self, checkout: Checkout, work: impl FnOnce(&Context<'_>) -> T) -> T {
        work(&Context {
            runner: &SystemRunner,
            random: &SystemRandom,
            pause: &std::thread::sleep,
            clock: &std::time::Instant::now,
            now: SystemTime::now(),
            copies: self.copies.clone(),
            checkout,
            ssh_command: std::env::var("GIT_SSH_COMMAND").ok(),
        })
    }
}

fn copy_of(copy: &CopyRecord) -> WorkingCopy {
    WorkingCopy {
        path: PathBuf::from(&copy.path),
        branch: copy.branch.clone(),
        base: copy.base.clone(),
        subfolder: copy.subfolder.clone(),
    }
}

fn time(ms: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(u64::try_from(ms).unwrap_or(0))
}

impl RealMachine {
    fn ask_shell() -> Result<Vec<(String, String)>, String> {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_owned());
        shell::environment(&SystemRunner, &shell)
    }

    fn make(&self, name: &str, env: Vec<(String, String)>) -> Result<Ready, String> {
        let engine = self.engines.make(name, &env)?;
        Ok(Ready { engine, env })
    }

    /// What the shell said last. An answer that did not come is asked for again the next time.
    fn env(&self) -> Result<Vec<(String, String)>, String> {
        let mut known = self.env.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(env) = known.as_ref() {
            return Ok(env.clone());
        }
        Ok(known.insert(Self::ask_shell()?).clone())
    }

    /// Every engine is asked, since an agent can have changed to another one. None needs the person's environment for it.
    fn subagents(&self) -> impl Fn(&Path) -> Option<String> {
        let names = self.engines.names();
        let engines: Vec<_> = names
            .filter_map(|name| self.engines.make(name, &[]).ok())
            .collect();
        move |inside| engines.iter().find_map(|one| one.subagents_branch(inside))
    }

    /// By the name that [`Machine::repository`] gave it. A folder that is not there now may be on a disk that is not
    /// plugged in.
    fn in_repository<T>(
        &self,
        repository: &str,
        work: impl FnOnce(&Context<'_>, &Repository) -> Result<T, GitError>,
    ) -> Result<T, String> {
        self.with_git(|ctx| {
            let found = git::find_repository(ctx, Path::new(repository))?;
            work(ctx, &found)
        })
        .map_err(|e| e.message)
    }
}

impl Machine for RealMachine {
    fn earlier_engine(&self) -> String {
        self.engines.earlier().to_owned()
    }

    fn engine_for(&self, worksite: &WorksiteKey, work: Work) -> String {
        let settings = self.settings.now();
        let set = settings.engine_for(worksite, work);
        set.unwrap_or(self.engines.first()).to_owned()
    }

    fn model_for(&self, worksite: &WorksiteKey, engine: &str, runs: Runs) -> ModelChoice {
        self.settings.now().model_for(worksite, engine, runs)
    }

    fn engines(&self) -> Vec<String> {
        self.engines.names().map(str::to_owned).collect()
    }

    fn zones(&self) -> &dyn Zones {
        &SystemZones
    }

    fn check_limit(&self) -> Duration {
        Duration::from_secs(self.settings.now().check_minutes.saturating_mul(60))
    }

    /// A look asks the terminals several things, and each may take as long as this. Nobody sits before all of them.
    fn look_limit(&self) -> Duration {
        Duration::from_secs(10)
    }

    fn engine(&self, name: &str) -> Result<Ready, String> {
        self.make(name, self.env()?)
    }

    fn engine_afresh(&self, name: &str) -> Result<Ready, String> {
        self.make(name, self.env_afresh()?)
    }

    fn env_afresh(&self) -> Result<Vec<(String, String)>, String> {
        // Not under the lock, so that agents that start together do not wait for each other's shells.
        let env = Self::ask_shell()?;
        *self.env.lock().unwrap_or_else(PoisonError::into_inner) = Some(env.clone());
        Ok(env)
    }

    fn send(&self, command: &str, input: &str, env: &[(String, String)]) -> Outcome {
        run::send(command, input, env)
    }

    fn unpack(&self, engine: &dyn Engine) -> Result<PathBuf, String> {
        let files = engine.files();
        let files: Vec<(&str, &[u8])> = files.iter().map(|f| (f.path, f.contents)).collect();
        unpack::unpack(&self.unpacked, &files)
            .map_err(|e| format!("unpack the engine's files: {e}"))
    }

    fn engine_unasked(&self, name: &str) -> Option<Arc<dyn Engine>> {
        self.engines.make(name, &[]).ok()
    }

    fn carries(&self, pid: i32) -> Option<Carries> {
        hopper_host::terminals::carries_of(pid, &self.unpacked)
    }

    fn has_only_some_folders(&self, worksite: &WorksiteKey) -> bool {
        let set = self.settings.now().copies.remove(worksite);
        set.is_some_and(|set| set.only.is_some())
    }

    fn make_copy(
        &self,
        worksite: &WorksiteKey,
        job: &str,
        running: &dyn Fn(bool),
    ) -> Result<(CopyRecord, Option<Finding>), String> {
        let env = self.env()?;
        let command = self.settings.now().setup.remove(worksite);
        let setup = command.as_ref().map(|command| {
            (
                Setup {
                    command,
                    env: &env,
                    running,
                },
                job,
            )
        });
        self.at_worksite(worksite, |ctx, folder| {
            let repository = git::find_repository(ctx, folder)?;
            git::make_copy(ctx, &repository, folder, setup)
        })
        .map(|(copy, found)| {
            let copy = CopyRecord {
                path: copy.path.display().to_string(),
                branch: copy.branch,
                base: copy.base,
                subfolder: copy.subfolder,
            };
            (copy, found)
        })
        .map_err(|e| e.message)
    }

    fn remove_copy(&self, worksite: &WorksiteKey, copy: &CopyRecord) -> String {
        let record = copy_of(copy);
        self.with_git(
            |ctx| match git::find_repository(ctx, Path::new(worksite.as_str())) {
                Ok(repository) => git::remove_copy(ctx, &repository, &record).line,
                Err(e) => format!("Its working copy stays at {}: {}", copy.path, e.message),
            },
        )
    }

    fn close_copy(
        &self,
        worksite: &WorksiteKey,
        copy: &CopyRecord,
        is_ours: &dyn Fn(&str) -> bool,
    ) -> Result<(Removed, Vec<(String, String)>), String> {
        self.in_repository(worksite.as_str(), |ctx, repository| {
            let copy = copy_of(copy);
            Ok(git::close_copy(
                ctx,
                repository,
                &copy,
                is_ours,
                &self.subagents(),
            ))
        })
        .map_err(|why| format!("Its working copy stays at {}: {why}", copy.path))
    }

    fn repository(&self, worksite: &WorksiteKey) -> Result<String, String> {
        self.in_repository(worksite.as_str(), |_, repository| {
            Ok(repository.main.display().to_string())
        })
    }

    fn has_remote(&self, worksite: &WorksiteKey) -> Result<bool, String> {
        self.in_repository(worksite.as_str(), git::has_remote)
    }

    fn recording(
        &self,
        repository: &str,
        job: Option<&JobId>,
        session: &SessionId,
        count: Option<&str>,
    ) -> Result<Vec<(String, String)>, String> {
        let recording = Recording {
            program: &self.recorder,
            file: &self.records,
            job,
            session,
        };
        self.in_repository(repository, |ctx, repository| {
            git::recording_env(ctx, repository, &recording, count)
        })
    }

    fn take_records(&self, keep: &dyn Fn(Vec<Touch>) -> Result<(), String>) -> Result<(), String> {
        let _taking = self.taking.lock().unwrap_or_else(PoisonError::into_inner);
        git::take_records(&self.records, |touches| {
            keep(touches).map_err(GitError::new)
        })
        .map_err(|e| e.message)
    }

    fn renamed(&self, repository: &str, branch: &str) -> Option<String> {
        self.in_repository(repository, |ctx, repository| {
            Ok(git::renamed(ctx, repository, branch))
        })
        .ok()?
    }

    fn missing(&self, repository: &str, things: &[(Thing, i64)]) -> Result<Vec<Thing>, String> {
        let present = self.in_repository(repository, git::present)?;
        let is_missing = |(thing, made): &&(Thing, i64)| match thing {
            Thing::Branch(name) => !present.has_branch(name),
            Thing::Worktree(path) => !present.has_worktree(Path::new(path), time(*made)),
            Thing::Kept(_) => false,
        };
        let missing = things.iter().filter(is_missing);
        Ok(missing.map(|(thing, _)| thing.clone()).collect())
    }

    fn clear(&self, repository: &str, thing: &Thing, since: i64) -> Result<Cleared, String> {
        self.in_repository(repository, |ctx, repository| match thing {
            Thing::Branch(name) => git::clear_branch(ctx, repository, name, time(since)),
            Thing::Worktree(path) => {
                git::clear_worktree(ctx, repository, Path::new(path), time(since))
            }
            Thing::Kept(_) => Err(GitError::new("what is kept is let go, not cleared")),
        })
    }

    fn forget_kept(&self, repository: &str, kept: &str) -> Result<(), String> {
        self.in_repository(repository, |ctx, repository| {
            git::forget_kept(ctx, repository, kept)
        })
    }

    fn floor_folder(
        &self,
        worksite: &WorksiteKey,
        floor: &FloorId,
        running: &dyn Fn(bool),
    ) -> Result<FloorFolder, String> {
        // A shell that does not answer must not keep the foreman from its folder either.
        let env = self.env();
        let command = self.settings.now().setup.remove(worksite);
        let setup = match (&command, &env) {
            (Some(command), Ok(env)) => Some(Setup {
                command,
                env,
                running,
            }),
            _ => None,
        };
        let stopping = || told_to_stop(&self.stopping, STOP_HEARD_WITHIN);
        let setup = setup.map(|setup| (setup, &stopping as &dyn Fn() -> bool));
        let mut found = self
            .at_worksite(worksite, |ctx, folder| {
                git::floor_folder(ctx, folder, floor, setup)
            })
            .map_err(|e| e.message)?;
        if let (Some(_), Err(why)) = (command, env) {
            found.setup_failed = Some(SetupFailed {
                why,
                runs_again: false,
            });
        }
        Ok(found)
    }

    fn refresh_floor_folder(
        &self,
        worksite: &WorksiteKey,
        floor: &FloorId,
        may_move: &dyn Fn() -> bool,
    ) -> Result<Option<LeftBehind>, String> {
        self.at_worksite(worksite, |ctx, folder| {
            git::refresh_floor_folder(ctx, folder, floor, may_move)
        })
        .map_err(|e| e.message)
    }

    fn remove_floor_folder(&self, worksite: &WorksiteKey, floor: &FloorId) -> Option<Removed> {
        self.at_worksite(worksite, |ctx, folder| {
            git::remove_floor_folder(ctx, folder, floor, &self.subagents())
        })
    }

    fn recognise(
        &self,
        worksite: &WorksiteKey,
        new: &WorksiteKey,
        copies: &[PathBuf],
        floor: Option<&FloorId>,
    ) -> Result<Recognised, String> {
        self.at_worksite(worksite, |ctx, folder| {
            let checkout = floor.and_then(|floor| git::floor_checkout(ctx, folder, floor));
            let all: Vec<PathBuf> = copies.iter().chain(&checkout).cloned().collect();
            let found = git::recognise(ctx, Path::new(new.as_str()), &all)?;
            let were = found.were.iter().map(|main| main.display().to_string());
            Ok(Recognised {
                own: found.own,
                were: were.collect(),
                checkout,
            })
        })
        .map_err(|e: GitError| e.message)
    }

    fn reconnect(&self, folder: &WorksiteKey, open: &[PathBuf]) -> Result<(), String> {
        self.with_git(|ctx| git::reconnect(ctx, Path::new(folder.as_str()), open))
            .map_err(|e| e.message)
    }

    fn tree(&self, copy: &CopyRecord) -> Result<String, String> {
        git::capture_tree(Path::new(&copy.path), &SystemRunner).map_err(|e| e.message)
    }

    fn put_back(&self, copy: &CopyRecord, tree: &str) -> Result<(), String> {
        git::put_back(Path::new(&copy.path), tree, &SystemRunner).map_err(|e| e.message)
    }

    fn base(&self, copy: &CopyRecord) -> Result<String, String> {
        git::base_commit(Path::new(&copy.path), &copy.base, &SystemRunner).map_err(|e| e.message)
    }

    fn changed(&self, copy: &CopyRecord, from: &str, to: &str) -> Result<Vec<String>, String> {
        git::changed_paths(Path::new(&copy.path), from, to, &SystemRunner).map_err(|e| e.message)
    }

    fn compare(
        &self,
        agent: &AgentRecord,
        named: Option<&NamedChange>,
        shown: &BTreeSet<String>,
    ) -> Result<Comparison, NoComparison> {
        if let Some(copy) = &agent.copy {
            return match named {
                Some(change) => named_in(Path::new(&copy.path), change, shown),
                None => work_in(copy, shown),
            };
        }
        let Person::Foreman { floor_id, .. } = &agent.person else {
            return Err(NoComparison::Git("there is no working copy".into()));
        };
        let folder = self.at_worksite(&agent.worksite, |ctx, folder| {
            git::floor_checkout(ctx, folder, floor_id).unwrap_or_else(|| folder.to_owned())
        });
        if let Some(change) = named {
            return named_in(&folder, change, shown);
        }
        // Outside git, and before the first commit, there is nothing to show.
        let files = match git::base_commit(&folder, "HEAD", &SystemRunner) {
            Ok(head) => git::changes(&folder, (&head, &head), shown, &SystemRunner)?,
            Err(_) => Vec::new(),
        };
        Ok(Comparison {
            files,
            shows: None,
            commits: 0,
            newest: Vec::new(),
        })
    }

    fn wake(&self) -> Result<(), String> {
        self.terminals.wake(&SystemRunner, || self.env())
    }

    fn socket(&self) -> &Path {
        self.terminals.socket()
    }

    fn start(&self, start: &Start<'_>) -> Result<(), TerminalError> {
        self.terminals.start(start)
    }

    fn end(&self, session: &SessionId) -> Result<(), TerminalError> {
        self.terminals.end(session)
    }

    fn note(&self, session: &SessionId) -> Result<String, TerminalError> {
        self.terminals.note(session)
    }

    fn end_noted(&self, session: &SessionId, noted: &str) -> Result<(), TerminalError> {
        self.terminals.end_noted(session, noted)
    }

    fn list(&self) -> Result<Vec<Session>, TerminalError> {
        self.terminals.list()
    }

    fn press(&self, session: &SessionId, key: Key) -> Result<(), TerminalError> {
        self.terminals.press(session, key)
    }

    fn screen(&self, session: &SessionId) -> Result<String, TerminalError> {
        self.terminals.screen(session)
    }

    fn watch(&self) -> Watching {
        let watch = self.terminals.watch();
        Box::new(move |limit| watch.next(limit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_that_is_heard_late_still_counts() {
        let (stop, stopping) = watch::channel(false);
        assert!(!told_to_stop(&stopping, Duration::from_millis(50)));
        let late = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            stop.send_replace(true);
            stop
        });
        assert!(told_to_stop(&stopping, Duration::from_secs(20)));
        drop(late.join());
    }
}
