//! A machine that is only in memory, and a crew on it.

use super::*;
use crate::engines::Runs;
use crate::machine::{Comparison, NoComparison, Ready, Recognised, Watching, named_in, work_in};
use crate::records::Records;
use crate::waits::Times;
use hopper_domain::blueprints::Used;
use hopper_domain::fleet::SetupFailed;
use hopper_domain::outbox::Outcome;
use hopper_domain::routines::Zones;
use hopper_domain::walkthroughs::NamedChange;
use hopper_engine::wire::Reference;
use hopper_engine::{
    Answered, Can, Carried, Command, Entry, EntryKind, File, Launch, ModelChoice, OfferedModel,
    Page, Position, Role,
};
use hopper_host::git::{FloorFolder, Removed};
use hopper_host::terminals::{Carries, Start};
use hopper_protocol::AddWorksite;
use hopper_store::{AgentRecord, CopyRecord};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Instant;
use tokio::sync::watch;

pub(super) const LIMIT: Duration = Duration::from_secs(77);

/// What every question to the engine takes here.
pub(super) fn used() -> Used {
    Used {
        model: "m".into(),
        input: 100,
        output: 10,
        cache_read: 0,
        cache_write: 0,
    }
}

/// Knows one conversation, `talk`, with two entries.
pub(super) struct Scripted {
    pretend: Arc<Pretend>,
    name: String,
    /// Whether the shell was asked for this one. Nothing may run in what it said before.
    is_fresh: bool,
}

impl Engine for Scripted {
    fn can(&self) -> Can {
        Can {
            deliver_while_busy: true,
            tell_subagents_apart: true,
            efforts: &["little", "much"],
            subagent_model: true,
            subagent_effort: true,
        }
    }

    fn installed(&self) -> Result<String, EngineError> {
        match lock(&self.pretend.0).unusable.get(&self.name) {
            Some(why) => Err(EngineError::NotInstalled(why.clone())),
            None => Ok("1".into()),
        }
    }

    fn models(&self) -> Result<Vec<OfferedModel>, EngineError> {
        if self.name != "first" {
            return Err(EngineError::Failed("it kept its list".into()));
        }
        Ok(vec![OfferedModel {
            name: "plain".into(),
            label: "Plain".into(),
            group: None,
            efforts: vec!["little".into()],
        }])
    }

    fn carried(&self, role: Role) -> Carried {
        let mut files = self.files();
        if role == Role::Operator {
            files.retain(|file| file.path != "foreman");
        }
        Carried {
            files,
            start: vec![lock(&self.pretend.0).start_word.clone()],
        }
    }

    fn files(&self) -> Vec<File> {
        lock(&self.pretend.0).engine_files.clone()
    }

    fn command(&self, launch: &Launch) -> Result<Command, EngineError> {
        assert!(self.is_fresh, "an agent starts in an old environment");
        lock(&self.pretend.0).models.push(launch.models.clone());
        let resume = launch.resume.as_ref().map_or("new", |r| r.0.as_str());
        if resume == "lost" {
            return Err(EngineError::NoConversation);
        }
        lock(&self.pretend.0).worked.push(self.name.clone());
        Ok(Command {
            program: "engine".into(),
            args: vec![resume.to_owned()],
            env: vec![("KEY".into(), launch.key.reveal().to_owned())],
        })
    }

    fn subagents_branch(&self, _: &Path) -> Option<String> {
        None
    }

    fn transcript(&self, conversation: &Reference, from: Position) -> Result<Page, EngineError> {
        if conversation.0 == "unwritten" {
            return Err(EngineError::NoConversation);
        }
        let entries = ["one", "two"].map(|text| Entry {
            at: None,
            kind: EntryKind::Said {
                text: format!("{} {text}", conversation.0),
            },
        });
        let from = usize::try_from(from.0).expect("small").min(2);
        Ok(Page {
            entries: entries[from..].to_vec(),
            next: Position(2),
        })
    }

    fn newest(&self, conversation: &Reference) -> Result<Vec<Entry>, EngineError> {
        Ok(self.transcript(conversation, Position(0))?.entries)
    }

    fn conversation_file(&self, conversation: &Reference) -> Result<PathBuf, EngineError> {
        if ["unwritten", "gone"].contains(&conversation.0.as_str()) {
            return Err(EngineError::NoConversation);
        }
        Ok(PathBuf::from(format!("/talks/{}", conversation.0)))
    }

    /// Waits for an answer that a test puts there, and changes the files when the test says so.
    fn run_once(&self, once: &Once) -> Answered {
        assert!(self.is_fresh, "the engine runs in an old environment");
        lock(&self.pretend.0).asked.push(once.clone());
        lock(&self.pretend.0)
            .worked
            .push(format!("{} checks", self.name));
        let play = until("an answer", || lock(&self.pretend.0).answers.pop_front());
        let answer = play(&mut lock(&self.pretend.0));
        let looked = Entry {
            at: Some(5),
            kind: EntryKind::Said {
                text: "looked around with password: hunter2".into(),
            },
        };
        let record = lock(&self.pretend.0).record.take();
        Answered {
            answer,
            used: vec![used()],
            record: record.unwrap_or_else(|| vec![looked]),
        }
    }
}

/// The name of the folder that these files are unpacked into.
pub(super) fn folder_of(files: &[File]) -> String {
    let files: Vec<_> = files.iter().map(|f| (f.path, f.contents)).collect();
    hopper_host::unpack::name(&files)
}

pub(super) type Play =
    Box<dyn FnOnce(&mut Memory) -> Result<serde_json::Value, EngineError> + Send>;

/// What the command of a text does, given its command, its input and its environment.
pub(super) type Sends = Box<dyn FnOnce(&Sent) -> Outcome + Send>;

/// What one was run with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Sent {
    pub(super) command: String,
    pub(super) input: String,
    pub(super) env: Vec<(String, String)>,
}

#[derive(Default)]
pub(super) struct Memory {
    /// What the person's shell sets up now, or why it does not answer, and what keeps its next answer waiting.
    pub(super) shell: Option<Result<Vec<(String, String)>, String>>,
    pub(super) hold_shell: Option<Receiver<()>>,
    /// The commands of texts that ran, and what the next ones do. The others end well and say nothing.
    pub(super) sent: Vec<Sent>,
    pub(super) sends: VecDeque<Sends>,
    /// What the next check did, where that is not the same as always.
    pub(super) record: Option<Vec<Entry>>,
    /// Only what it says about models counts.
    pub(super) settings: crate::Settings,
    /// What each session was to work with.
    pub(super) models: Vec<Models>,
    pub(super) sessions: HashMap<SessionId, Session>,
    /// The engines' files, as this program has them, and the fixed word they are started with.
    pub(super) engine_files: Vec<File>,
    pub(super) start_word: String,
    /// What the command line of each session says of its start.
    pub(super) carries: HashMap<i32, Carries>,
    /// What each session was started with: its arguments, its folder and its key.
    pub(super) started: Vec<(Vec<String>, PathBuf, String)>,
    pub(super) pressed: Vec<Key>,
    /// What still ran of a session after its end.
    pub(super) not_ended: Option<String>,
    /// Why the next end of a session is refused, with its program still there.
    pub(super) will_not_end: Option<String>,
    /// Whether nobody hears which sessions there are.
    pub(super) no_list: bool,
    /// How often somebody looked at what runs of a session, and what each end was told of such a look.
    pub(super) looks: usize,
    pub(super) recalled: Vec<String>,
    /// What each session was told about recording.
    pub(super) recording: Vec<String>,
    pub(super) copies: Vec<String>,
    /// What git's hooks recorded and nobody has read yet.
    pub(super) recorded: Vec<Touch>,
    /// What is not in the repository any more.
    pub(super) missing: Vec<Thing>,
    pub(super) renamed: Option<String>,
    /// Whether the work of a job that closes has landed.
    pub(super) landed: bool,
    /// What was to be cleared away, and what comes of that. It is gone when nothing is said.
    pub(super) cleared: Vec<Thing>,
    pub(super) clearing: VecDeque<Cleared>,
    pub(super) forgotten: Vec<String>,
    /// Each time a foreman's checkout was to be brought up to date, and whether it might be moved.
    pub(super) refreshed: Vec<bool>,
    pub(super) left_behind: Option<LeftBehind>,
    /// Keeps the next refresh waiting until the other end is dropped.
    pub(super) hold_refresh: Option<Receiver<()>>,
    /// How many of the next refreshes get no answer from the remote.
    pub(super) refresh_fails: usize,
    /// How long a routine waits for a refresh, where a test wants less.
    pub(super) refresh_limit: Option<Duration>,
    pub(super) news: VecDeque<News>,
    /// Why the next copy cannot be made.
    pub(super) no_copy: Option<String>,
    /// The name of the job of each copy that was asked for.
    pub(super) copied_for: Vec<String>,
    /// How the set-up command fails in every checkout that is made then.
    pub(super) setup_fails: Option<SetupFailed>,
    /// Set when it leaves files that git does not ignore in every checkout that is made then.
    pub(super) setup_leaves_files: bool,
    /// What there is to say of the remote, for every folder that is made now.
    pub(super) found: Option<Finding>,
    /// The folders that foremen have.
    pub(super) floors: Vec<FloorId>,
    pub(super) unreachable: bool,
    /// Why what holds the terminals does not start, and how often it was seen to.
    pub(super) no_wake: Option<String>,
    pub(super) no_put_back: Option<String>,
    pub(super) woken: usize,
    /// Keeps the next look at what runs, or the next start, waiting until the other end is dropped.
    pub(super) hold_list: Option<Receiver<()>>,
    pub(super) hold_start: Option<Receiver<()>>,
    /// Keeps the next end of a session from answering, once its terminal is gone.
    pub(super) hold_end: Option<Receiver<()>>,
    /// Keeps the next checkout of a job that closes from being put away.
    pub(super) hold_close: Option<Receiver<()>>,
    /// Has the next checkout that is made run a set-up command, which goes on until the other end is dropped.
    pub(super) hold_setup: Option<Receiver<()>>,
    /// How long a look is waited for, where a test wants less than what `until` waits.
    pub(super) look_limit: Option<Duration>,
    /// The engine that is set for each kind of work. The others are done by `first`.
    pub(super) set: Vec<(Work, String)>,
    /// The engines that cannot be used, and why.
    pub(super) unusable: HashMap<String, String>,
    /// The engine of each start and each check.
    pub(super) worked: Vec<String>,
    /// What the engine was asked outside a session, and what it does with the next questions.
    pub(super) asked: Vec<Once>,
    pub(super) answers: VecDeque<Play>,
    /// How the files are, for every working copy.
    pub(super) files: String,
    /// Whether a new folder has none of a worksite's working copies, whether it is outside git, and the checkout that
    /// the floor has until then.
    pub(super) strange: bool,
    pub(super) plain: Option<WorksiteKey>,
    pub(super) checkout: Option<PathBuf>,
    /// The folders whose working copies were connected.
    pub(super) connected: Vec<WorksiteKey>,
    /// Whether the branch is part of the main one, so that git finds no change on it.
    pub(super) merged: bool,
}

#[derive(Default)]
pub(super) struct Pretend(pub(super) Mutex<Memory>);

impl Pretend {
    pub(super) fn reach(&self) -> Result<MutexGuard<'_, Memory>, TerminalError> {
        let memory = lock(&self.0);
        if memory.unreachable {
            return Err(TerminalError::CoreUnreachable("gone".into()));
        }
        Ok(memory)
    }

    /// Runs a set-up command where a test has one held.
    fn set_up(&self, running: &dyn Fn(bool)) {
        if lock(&self.0).hold_setup.is_some() {
            running(true);
            self.wait_at(|memory| &mut memory.hold_setup);
            running(false);
        }
    }

    /// Waits where a test holds the machine. Nothing is locked meanwhile, and whoever is held has taken the hold away.
    fn wait_at(&self, place: fn(&mut Memory) -> &mut Option<Receiver<()>>) {
        let hold = place(&mut lock(&self.0)).take();
        if let Some(hold) = hold {
            let _ = hold.recv();
        }
    }
}

pub(super) struct Shared(pub(super) Arc<Pretend>);

impl Shared {
    fn scripted(&self, name: &str, is_fresh: bool) -> Ready {
        Ready {
            engine: Arc::new(Scripted {
                pretend: Arc::clone(&self.0),
                name: name.to_owned(),
                is_fresh,
            }),
            env: vec![
                ("PATH".into(), "/bin".into()),
                ("KEY".into(), "theirs".into()),
            ],
        }
    }
}

pub(super) fn removed(line: String) -> Removed {
    Removed {
        path: PathBuf::from("/copy"),
        line,
        kept: false,
        patch_path: None,
        branch: None,
        new_branch: None,
        subagents: Vec::new(),
        ignored: 0,
    }
}

impl Machine for Shared {
    fn engines(&self) -> Vec<String> {
        vec!["first".into(), "second".into()]
    }

    fn zones(&self) -> &dyn Zones {
        &hopper_host::SystemZones
    }

    fn check_limit(&self) -> Duration {
        LIMIT
    }

    fn answer_times(&self) -> Times {
        Times {
            grace: Duration::from_millis(200),
            look: Duration::from_millis(5),
        }
    }

    fn look_limit(&self) -> Duration {
        let set = lock(&self.0.0).look_limit;
        set.unwrap_or(Duration::from_secs(60))
    }

    fn refresh_limit(&self) -> Duration {
        let set = lock(&self.0.0).refresh_limit;
        set.unwrap_or(Duration::from_secs(60))
    }

    fn earlier_engine(&self) -> String {
        "first".into()
    }

    fn engine_for(&self, _: &WorksiteKey, work: Work) -> String {
        let set = lock(&self.0.0).set.clone();
        let mut found = set.into_iter().filter(|(one, _)| *one == work);
        found.next().map_or("first".into(), |(_, name)| name)
    }

    fn model_for(&self, worksite: &WorksiteKey, engine: &str, runs: Runs) -> ModelChoice {
        lock(&self.0.0).settings.model_for(worksite, engine, runs)
    }

    fn engine(&self, name: &str) -> Result<Ready, String> {
        Ok(self.scripted(name, false))
    }

    fn engine_afresh(&self, name: &str) -> Result<Ready, String> {
        Ok(self.scripted(name, true))
    }

    fn env_afresh(&self) -> Result<Vec<(String, String)>, String> {
        self.0.wait_at(|memory| &mut memory.hold_shell);
        let set = lock(&self.0.0).shell.clone();
        set.unwrap_or_else(|| Ok(Vec::new()))
    }

    fn send(&self, command: &str, input: &str, env: &[(String, String)]) -> Outcome {
        let sent = Sent {
            command: command.to_owned(),
            input: input.to_owned(),
            env: env.to_vec(),
        };
        lock(&self.0.0).sent.push(sent.clone());
        let next = lock(&self.0.0).sends.pop_front();
        let ends = Outcome::Ended {
            code: 0,
            said: String::new(),
        };
        next.map_or(ends, |next| next(&sent))
    }

    fn engine_unasked(&self, name: &str) -> Option<Arc<dyn Engine>> {
        Some(self.scripted(name, false).engine)
    }

    fn carries(&self, pid: i32) -> Option<Carries> {
        lock(&self.0.0).carries.get(&pid).cloned()
    }

    fn unpack(&self, _: &dyn Engine) -> Result<PathBuf, String> {
        Ok(PathBuf::from("/files"))
    }

    fn make_copy(
        &self,
        _: &WorksiteKey,
        job: &str,
        running: &dyn Fn(bool),
    ) -> Result<(CopyRecord, Option<Finding>), String> {
        self.0.set_up(running);
        let mut memory = lock(&self.0.0);
        memory.copied_for.push(job.to_owned());
        if let Some(why) = memory.no_copy.take() {
            return Err(why);
        }
        // Folders that are there: the crew looks before it starts a program in one.
        let path = std::env::temp_dir().display().to_string();
        memory.copies.push(path.clone());
        let copy = CopyRecord {
            path,
            branch: "job/x".into(),
            base: "refs/heads/main".into(),
            subfolder: None,
        };
        Ok((copy, memory.found.clone()))
    }

    fn remove_copy(&self, _: &WorksiteKey, _: &CopyRecord) -> String {
        lock(&self.0.0).copies.pop();
        "removed".into()
    }

    fn close_copy(
        &self,
        worksite: &WorksiteKey,
        copy: &CopyRecord,
        is_ours: &dyn Fn(&str) -> bool,
    ) -> Result<(Removed, Vec<(String, String)>), String> {
        assert!(is_ours(&copy.branch), "it was noted when it was made");
        self.0.wait_at(|memory| &mut memory.hold_close);
        let line = self.remove_copy(worksite, copy);
        let landed = lock(&self.0.0).landed;
        let deleted = landed.then(|| (copy.branch.clone(), "refs/kept/x".to_owned()));
        Ok((removed(line), deleted.into_iter().collect()))
    }

    fn has_only_some_folders(&self, _: &WorksiteKey) -> bool {
        false
    }

    fn repository(&self, worksite: &WorksiteKey) -> Result<String, String> {
        if lock(&self.0.0).plain.as_ref() == Some(worksite) {
            return Err("it is not in a git repository".into());
        }
        Ok(worksite.to_string())
    }

    fn has_remote(&self, _: &WorksiteKey) -> Result<bool, String> {
        Ok(false)
    }

    fn recording(
        &self,
        repository: &str,
        job: Option<&JobId>,
        session: &SessionId,
        count: Option<&str>,
    ) -> Result<Vec<(String, String)>, String> {
        let job = job.map_or("no job", JobId::as_str);
        let words = format!("{repository} {job} {session} {}", count.unwrap_or("0"));
        Ok(vec![("RECORDING".into(), words)])
    }

    fn take_records(&self, keep: &dyn Fn(Vec<Touch>) -> Result<(), String>) -> Result<(), String> {
        let recorded = std::mem::take(&mut lock(&self.0.0).recorded);
        keep(recorded)
    }

    fn renamed(&self, _: &str, _: &str) -> Option<String> {
        lock(&self.0.0).renamed.clone()
    }

    fn missing(&self, _: &str, things: &[(Thing, i64)]) -> Result<Vec<Thing>, String> {
        let missing = lock(&self.0.0).missing.clone();
        let here = things.iter().map(|(thing, _)| thing);
        Ok(here
            .filter(|thing| missing.contains(thing))
            .cloned()
            .collect())
    }

    fn clear(&self, _: &str, thing: &Thing, _: i64) -> Result<Cleared, String> {
        let mut memory = lock(&self.0.0);
        memory.cleared.push(thing.clone());
        let usual = match thing {
            Thing::Worktree(_) => Cleared::Worktree { branch: None },
            Thing::Branch(name) => Cleared::Branch {
                kept: format!("refs/kept/{name}"),
            },
            Thing::Kept(_) => return Err("not this".into()),
        };
        Ok(memory.clearing.pop_front().unwrap_or(usual))
    }

    fn forget_kept(&self, _: &str, kept: &str) -> Result<(), String> {
        lock(&self.0.0).forgotten.push(kept.to_owned());
        Ok(())
    }

    fn floor_folder(
        &self,
        worksite: &WorksiteKey,
        floor: &FloorId,
        running: &dyn Fn(bool),
    ) -> Result<FloorFolder, String> {
        if !lock(&self.0.0).floors.contains(floor) {
            self.0.set_up(running);
        }
        let mut memory = lock(&self.0.0);
        let is_new = !memory.floors.contains(floor);
        if is_new {
            memory.floors.push(floor.clone());
        }
        Ok(FloorFolder {
            path: PathBuf::from(worksite.as_str()),
            found: memory.found.clone().filter(|_| is_new),
            setup_failed: memory.setup_fails.clone().filter(|_| is_new),
            setup_left_files: memory.setup_leaves_files && is_new,
        })
    }

    fn refresh_floor_folder(
        &self,
        _: &WorksiteKey,
        _: &FloorId,
        may_move: &dyn Fn() -> bool,
    ) -> Result<Option<LeftBehind>, String> {
        self.0.wait_at(|memory| &mut memory.hold_refresh);
        {
            let mut memory = lock(&self.0.0);
            if memory.refresh_fails > 0 {
                memory.refresh_fails -= 1;
                return Err("the remote gives no answer".into());
            }
        }
        let may = may_move();
        let mut memory = lock(&self.0.0);
        memory.refreshed.push(may);
        Ok(memory.left_behind)
    }

    fn remove_floor_folder(&self, _: &WorksiteKey, _: &FloorId) -> Option<Removed> {
        Some(removed("the floor's checkout was removed".into()))
    }

    fn recognise(
        &self,
        _: &WorksiteKey,
        _: &WorksiteKey,
        copies: &[PathBuf],
        floor: Option<&FloorId>,
    ) -> Result<Recognised, String> {
        let memory = lock(&self.0.0);
        let checkout = floor.and(memory.checkout.clone());
        let all = copies.iter().chain(&checkout).cloned();
        Ok(Recognised {
            own: all.filter(|_| !memory.strange).collect(),
            were: Vec::new(),
            checkout,
        })
    }

    fn reconnect(&self, folder: &WorksiteKey, _: &[PathBuf]) -> Result<(), String> {
        lock(&self.0.0).connected.push(folder.clone());
        Ok(())
    }

    fn tree(&self, _: &CopyRecord) -> Result<String, String> {
        Ok(lock(&self.0.0).files.clone())
    }

    fn put_back(&self, _: &CopyRecord, tree: &str) -> Result<(), String> {
        let mut memory = lock(&self.0.0);
        if let Some(why) = memory.no_put_back.clone() {
            return Err(why);
        }
        memory.files = tree.into();
        Ok(())
    }

    fn base(&self, _: &CopyRecord) -> Result<String, String> {
        let memory = lock(&self.0.0);
        Ok(if memory.merged {
            memory.files.clone()
        } else {
            "the-base".into()
        })
    }

    fn changed(&self, _: &CopyRecord, from: &str, to: &str) -> Result<Vec<String>, String> {
        Ok(vec![format!("{from}-{to}.rs")])
    }

    /// Of the real repository that a test put there.
    fn compare(
        &self,
        agent: &AgentRecord,
        named: Option<&NamedChange>,
        shown: &BTreeSet<String>,
    ) -> Result<Comparison, NoComparison> {
        let copy = agent.copy.as_ref().expect("a copy");
        match named {
            Some(change) => named_in(Path::new(&copy.path), change, shown),
            None => work_in(copy, shown),
        }
    }

    fn wake(&self) -> Result<(), String> {
        let mut memory = lock(&self.0.0);
        memory.woken += 1;
        memory.no_wake.clone().map_or(Ok(()), Err)
    }

    fn socket(&self) -> &Path {
        Path::new("/core.sock")
    }

    fn start(&self, start: &Start<'_>) -> Result<(), TerminalError> {
        self.0.wait_at(|memory| &mut memory.hold_start);
        let mut memory = self.0.reach()?;
        let key = start.env["KEY"].clone();
        memory.recording.push(start.env["RECORDING"].clone());
        memory
            .started
            .push((start.program.to_vec(), start.cwd.to_owned(), key));
        let pid = i32::try_from(memory.started.len()).expect("few");
        let session = Session {
            id: start.session.clone(),
            state: State::Unknown,
            since_ms: None,
            pid: Some(pid),
        };
        let carries = Carries {
            files: Some(folder_of(&memory.engine_files)),
            mark: Some(start.mark.to_owned()),
        };
        memory.carries.insert(pid, carries);
        memory.sessions.insert(session.id.clone(), session);
        Ok(())
    }

    fn end(&self, session: &SessionId) -> Result<(), TerminalError> {
        let mut memory = self.0.reach()?;
        if let Some(why) = memory.will_not_end.take() {
            return Err(TerminalError::Refused(why));
        }
        memory.sessions.remove(session);
        drop(memory);
        self.0.wait_at(|memory| &mut memory.hold_end);
        let mut memory = self.0.reach()?;
        match memory.not_ended.take() {
            Some(why) => Err(TerminalError::NotSeenToTheEnd(why)),
            None => Ok(()),
        }
    }

    fn note(&self, session: &SessionId) -> Result<String, TerminalError> {
        let mut memory = self.0.reach()?;
        memory.looks += 1;
        Ok(format!("look {} at {session}", memory.looks))
    }

    fn end_noted(&self, session: &SessionId, noted: &str) -> Result<(), TerminalError> {
        self.0.reach()?.recalled.push(noted.to_owned());
        self.end(session)
    }

    fn list(&self) -> Result<Vec<Session>, TerminalError> {
        self.0.wait_at(|memory| &mut memory.hold_list);
        let memory = self.0.reach()?;
        if memory.no_list {
            return Err(TerminalError::CoreUnreachable("no answer".into()));
        }
        Ok(memory.sessions.values().cloned().collect())
    }

    fn press(&self, _: &SessionId, key: Key) -> Result<(), TerminalError> {
        self.0.reach()?.pressed.push(key);
        Ok(())
    }

    fn screen(&self, session: &SessionId) -> Result<String, TerminalError> {
        match self.0.reach()?.sessions.get(session) {
            Some(_) => Ok("Pick a model\n> _\n\n".into()),
            None => Err(TerminalError::NoSuchSession),
        }
    }

    fn watch(&self) -> Watching {
        let shared = Arc::clone(&self.0);
        Box::new(move |_| {
            let news = lock(&shared.0).news.pop_front();
            if news.is_none() {
                std::thread::sleep(Duration::from_millis(5));
            }
            news
        })
    }
}

pub(super) struct World {
    pub(super) folder: PathBuf,
    pub(super) machine: Arc<Pretend>,
    pub(super) store: Arc<Store>,
    pub(super) crew: Arc<Crew>,
    pub(super) stop: watch::Sender<bool>,
    followers: Mutex<Vec<JoinHandle<()>>>,
}

impl World {
    pub(super) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("crew-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let store = Arc::new(Store::open(&folder.join("db")).expect("a store"));
        let machine = Arc::new(Pretend::default());
        let (stop, _) = watch::channel(false);
        let crew = Self::crew(&store, &machine, &folder);
        let world = Self {
            folder,
            machine,
            store,
            crew,
            stop,
            followers: Mutex::default(),
        };
        let worksite = AddWorksite {
            key: world.worksite(),
            label: None,
        };
        let added = world.store.add_worksite(&Caller::Human, &worksite, 1);
        added.expect("a worksite");
        world
    }

    pub(super) fn crew(store: &Arc<Store>, machine: &Arc<Pretend>, folder: &Path) -> Arc<Crew> {
        let machine = Arc::new(Shared(Arc::clone(machine)));
        let records = Records::new(folder.join("checks"));
        Crew::new(Arc::clone(store), machine, "http://here".into(), records).expect("a crew")
    }

    /// The server comes back over the same store and the same machine. The old one follows the sessions no more by then,
    /// or it could take the news that is for the new one.
    pub(super) fn restart_server(&mut self) {
        self.stop.send_replace(true);
        for follower in lock(&self.followers).drain(..) {
            follower.join().expect("the old server follows to its end");
        }
        self.stop = watch::channel(false).0;
        self.crew = Self::crew(&self.store, &self.machine, &self.folder);
    }

    pub(super) fn follow(&self) {
        let (crew, stopped) = (Arc::clone(&self.crew), self.stop.subscribe());
        let follower = std::thread::spawn(move || crew.follow(&stopped));
        lock(&self.followers).push(follower);
    }

    pub(super) fn worksite(&self) -> WorksiteKey {
        WorksiteKey::parse(&self.folder.display().to_string()).expect("a worksite")
    }

    pub(super) fn floor(&self) -> AgentId {
        let agent = self.crew.open_floor(&Caller::Human, &self.worksite());
        id(&agent.expect("a floor"))
    }

    pub(super) fn job(&self, name: &str) -> AgentId {
        let wanted = OpenJob {
            worksite: self.worksite(),
            name: name.into(),
            level: None,
        };
        id(&self.crew.open_job(&Caller::Human, &wanted).expect("a job"))
    }

    pub(super) fn memory(&self) -> MutexGuard<'_, Memory> {
        lock(&self.machine.0)
    }

    pub(super) fn news(&self, news: News) {
        self.memory().news.push_back(news);
    }

    /// Holds the next look at what runs. It goes on when what this returns is dropped.
    pub(super) fn hold_list(&self) -> Sender<()> {
        let (go_on, hold) = channel();
        self.memory().hold_list = Some(hold);
        go_on
    }

    /// Holds the next start in the same way.
    pub(super) fn hold_start(&self) -> Sender<()> {
        let (go_on, hold) = channel();
        self.memory().hold_start = Some(hold);
        go_on
    }

    /// Holds the next end in the same way, once the terminal is gone.
    pub(super) fn hold_end(&self) -> Sender<()> {
        let (go_on, hold) = channel();
        self.memory().hold_end = Some(hold);
        go_on
    }

    /// Holds a job that closes where its checkout is put away.
    pub(super) fn hold_close(&self) -> Sender<()> {
        let (go_on, hold) = channel();
        self.memory().hold_close = Some(hold);
        go_on
    }

    /// Holds the next refresh of a checkout in the same way.
    pub(super) fn hold_refresh(&self) -> Sender<()> {
        let (go_on, hold) = channel();
        self.memory().hold_refresh = Some(hold);
        go_on
    }

    /// Holds the set-up command of the next checkout in the same way.
    pub(super) fn hold_setup(&self) -> Sender<()> {
        let (go_on, hold) = channel();
        self.memory().hold_setup = Some(hold);
        go_on
    }

    /// Everything the machine has, as a new connection tells it.
    pub(super) fn all(&self) {
        let all = self.memory().sessions.values().cloned().collect();
        self.news(News::All(all));
    }

    /// The same, heard at once by a server that does not follow. So its clock tries nothing again in between.
    pub(super) fn hears_all(&self) {
        let all = self.memory().sessions.values().cloned().collect();
        self.crew.hear(News::All(all)).expect("a store");
    }

    /// The session of an agent, once the start is over. Until then the crew refuses to restart or close it.
    pub(super) fn session(&self, agent: &AgentId) -> SessionId {
        let session = until("a session", || {
            let record = self.store.agent(agent).expect("an agent");
            let session = session_of(&record).cloned();
            session.filter(|s| self.memory().sessions.contains_key(s))
        });
        drop(self.crew.locks_of(agent).hold());
        session
    }

    /// Its adapter calls from the conversation `talk`.
    pub(super) fn opened(&self, agent: &AgentId, talk: &str) -> SessionId {
        let session = self.session(agent);
        self.store
            .open_session(&session, talk, now())
            .expect("open");
        session
    }

    pub(super) fn becomes(&self, session: &SessionId, state: State) {
        let mut memory = self.memory();
        let pid = memory.sessions.get(session).and_then(|seen| seen.pid);
        let session = Session {
            id: session.clone(),
            state,
            since_ms: Some(7),
            pid,
        };
        memory.sessions.insert(session.id.clone(), session.clone());
        memory.news.push_back(News::One(session));
    }

    pub(super) fn state(&self, agent: &AgentId) -> AgentState {
        self.crew.agent(agent).expect("an agent").state
    }

    pub(super) fn reaches(&self, agent: &AgentId, wanted: &AgentState) {
        until(&format!("{wanted:?}"), || {
            (self.state(agent) == *wanted).then_some(())
        });
    }

    pub(super) fn ended(&self, agent: &AgentId) -> String {
        until("the end", || match self.state(agent) {
            AgentState::Ended { why } => Some(why),
            _ => None,
        })
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.stop.send_replace(true);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

pub(super) fn id(agent: &Agent) -> AgentId {
    match &agent.person {
        Person::Foreman { agent_id, .. } | Person::Operator { agent_id, .. } => agent_id.clone(),
        other => panic!("not an agent: {other:?}"),
    }
}

/// Waits for what is to come. The limit only ends a test that would hang. It is far off because every write to the
/// store waits for the disk, and that of a busy build machine can stand still for many seconds.
pub(super) fn until<T>(what: &str, mut look: impl FnMut() -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(Instant::now() < end, "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}
