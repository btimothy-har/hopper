//! Who may open and close floors and jobs, and what a job may be called.

use crate::text::one_line;
use crate::tickets::words;
use crate::{Caller, FloorId, Refusal, WorksiteKey};
use std::fmt;
use std::time::Duration;

const MAX_NAME: usize = 40;
/// What agents call the foreman where they name a job otherwise.
pub const FOREMAN: &str = "foreman";

words!(
    /// How strong a model a job is given. Which one that is, the person sets.
    JobLevel {
        High = "high",
        Default = "default",
        Low = "low",
    }
);

/// An agent that somebody wants to open, restart or close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Post<'a> {
    Foreman,
    /// The operator of a job of this floor.
    Operator(&'a FloorId),
}

/// The person runs every agent, and a foreman the jobs of its own floor.
pub fn check_runs(caller: &Caller, agent: Post<'_>) -> Result<(), Refusal> {
    match (caller, agent) {
        (Caller::Human, _) => Ok(()),
        (Caller::Foreman { floor, .. }, Post::Operator(of)) if floor == of => Ok(()),
        _ => Err(Refusal::forbidden(
            "only the person, and for a Job its Foreman, may open, restart or close an agent",
        )),
    }
}

/// What an agent is up to, as far as the person is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It works, starts, or cannot be seen right now.
    Busy,
    /// Its turn is over and nothing is wrong.
    AtRest,
    /// The person ended it, so they know.
    Stopped,
    /// It does not go on without the person: something waits at its terminal, its turn failed or its program ended.
    Stuck,
}

/// Whether an agent waits for the person, or an operator for its foreman. One that is at rest does while it holds
/// tickets, since a turn's end is not the work's. It does not when it waits for something that is shown by itself or
/// comes by itself: an answer to a held blueprint, or the result of a check.
pub fn waits_for_person(standing: Standing, holds_tickets: bool, waits_elsewhere: bool) -> bool {
    match standing {
        Standing::Busy | Standing::Stopped => false,
        Standing::AtRest => holds_tickets && !waits_elsewhere,
        Standing::Stuck => true,
    }
}

/// How a job is, in the words of whatever holds the terminals. Hopper concludes nothing from the time that passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Working,
    /// Its turn is over, which does not say that its work is.
    Idle,
    /// Something waits for an answer at its terminal.
    Blocked,
    /// Its turn failed.
    Error,
    /// Its working copy is being made, or its engine has not called yet.
    Starting,
    /// Its program does not run any more, and the job is still open.
    Ended,
    /// The person ended its program, and the job is still open.
    Stopped,
    /// Nobody can tell right now.
    Unseen,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Working => "working",
            Self::Idle => "idle",
            Self::Blocked => "blocked",
            Self::Error => "error",
            Self::Starting => "starting",
            Self::Ended => "ended",
            Self::Stopped => "stopped by the person",
            Self::Unseen => "cannot be seen",
        }
    }
}

/// How many jobs are how: "Jobs: 2 working, 1 idle, 1 ended". `None` without a job.
pub fn jobs_line(mut jobs: Vec<Status>) -> Option<String> {
    jobs.sort_unstable();
    let counts: Vec<String> = jobs
        .chunk_by(|a, b| a == b)
        .map(|same| format!("{} {}", same.len(), same[0].as_str()))
        .collect();
    (!counts.is_empty()).then(|| format!("Jobs: {}", counts.join(", ")))
}

/// What keeps an operator from going on, so that its foreman has to hear of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trouble {
    /// Its program does not run any more.
    Ended,
    /// The person ended its program.
    Stopped,
    /// Its turn failed.
    Failed,
    /// Something waits for an answer at its terminal.
    Waits,
    /// Its turn is over and its work is not.
    Idle,
}

impl Trouble {
    pub const ALL: [Self; 5] = [
        Self::Ended,
        Self::Stopped,
        Self::Failed,
        Self::Waits,
        Self::Idle,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ended => "job_ended",
            Self::Stopped => "job_stopped",
            Self::Failed => "job_failed",
            Self::Waits => "job_waits",
            Self::Idle => "job_idle",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.as_str() == raw)
    }

    /// What a foreman is told. `line` is why it ended, or what its terminal says.
    pub fn told(self, job: &str, line: &str) -> String {
        let shown = match line {
            "" => String::new(),
            line => format!(": \"{line}\""),
        };
        match self {
            Self::Ended => format!(
                "The Operator of {job} does not run any more. {line}. If it has a ticket, start it again with \
                 reopen_job, and it goes on where it was. If that did not help before, see read_screen, close the \
                 Job and assign the ticket to another one. Say there which branch has the work so far. Without a \
                 ticket, close the Job."
            ),
            Self::Stopped => format!(
                "The person stopped the Operator of {job}. Leave it stopped: only they start it again. Its Job keeps \
                 its tickets, so give them to nobody else unless the person asks for it."
            ),
            Self::Failed => format!(
                "The last turn of the Operator of {job} failed{shown}. See read_screen. It goes on when you write to \
                 it in its ticket."
            ),
            Self::Waits => format!(
                "Something at the terminal of the Operator of {job} waits for an answer{shown}. It takes no posts \
                 until somebody answers there, so see read_screen, and tell the person in a \
                 channel."
            ),
            Self::Idle => format!(
                "The Operator of {job} has ended its turn, and its ticket is neither finished nor blocked. Read the \
                 ticket, and answer there what it asked or tell it what to do next."
            ),
        }
    }
}

/// How long something has to last before a foreman hears of it. Most of it passes by itself: the next post starts a
/// turn, and whoever sits at the terminal answers there.
pub const TROUBLE_LASTS_MS: i64 = 30_000;

/// Whether something that began at `since` has lasted long enough. Without a time it is old.
pub fn has_lasted(since: Option<i64>, now: i64) -> bool {
    since.is_none_or(|since| now - since >= TROUBLE_LASTS_MS)
}

/// How often the checkout of a foreman at rest is brought up to date.
pub const LOOK_EVERY_MS: i64 = 300_000;

/// The last time that somebody looked whether a checkout is up to date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looked {
    pub at: i64,
    /// Since when its foreman had been at rest.
    pub rests_since: Option<i64>,
}

/// Whether to look again: after every turn, since that may have merged something, and now and then.
pub fn look_due(last: Option<Looked>, rests_since: Option<i64>, now: i64) -> bool {
    last.is_none_or(|last| last.rests_since != rests_since || now - last.at >= LOOK_EVERY_MS)
}

/// The pauses between the tries of a start to reach the remote. A drop mostly lasts seconds.
const PAUSES: [Duration; 2] = [Duration::from_secs(2), Duration::from_secs(5)];
/// When no new try begins any more. A remote that hangs has used this up with its first one.
const PATIENCE: Duration = Duration::from_secs(15);

/// How long a start pauses before it asks a remote again that gave no answer, after so many tries and since the first
/// one began. `None` when it goes on without the remote.
pub fn ask_again_after(tries: usize, since_first: Duration) -> Option<Duration> {
    let pause = *PAUSES.get(tries.checked_sub(1)?)?;
    may_ask_again(since_first + pause).then_some(pause)
}

/// Whether another try may begin now. Asked right before it does, since other work in the repository may come between.
pub fn may_ask_again(since_first: Duration) -> bool {
    since_first < PATIENCE
}

/// What a person reads of a starting agent while its set-up command runs. The limit in it is the host's.
pub const SETTING_UP_LINE: &str = "Running the worksite's set-up command, for at most 10 minutes.";

/// A set-up command that did not succeed in a foreman's new checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetupFailed {
    /// One line that says how it ended.
    pub why: String,
    /// Hopper was being stopped while it ran, so the next start runs it again.
    pub runs_again: bool,
}

impl SetupFailed {
    pub fn told_foreman(&self) -> String {
        let Self { why, runs_again } = self;
        if *runs_again {
            return format!(
                "The worksite's set-up command was stopped before it ended: {why}. What it installs may be missing \
                 here. It runs again when you next start. Go on without it."
            );
        }
        format!(
            "The worksite's set-up command failed in your folder: {why}. What it installs may be missing here, and it \
             is not run again in this folder. Go on without it. If you need it, tell the person what failed: they find \
             the command under Settings, Worksites."
        )
    }
}

/// What a foreman is told when the set-up command of its new checkout left files that git does not ignore.
pub const SETUP_LEFT_FILES: &str = "The worksite's set-up command left files in your folder that git does not ignore. \
    Your folder is not brought up to date while they are there. See `git status`, and drop them if you do not need \
    them. Tell the person: the command should leave only files that git ignores.";

/// What a start found out about its remote that somebody is to hear of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    Unreached(Unreached),
    OtherDefault(OtherDefault),
}

/// The remote's default branch is no longer the one that work starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherDefault {
    pub remote: String,
    /// The branch that work starts from.
    pub from: String,
    /// The one that the remote names now.
    pub to: String,
}

impl OtherDefault {
    /// What a foreman is told of it. The branches are left out: others chose their names, and the words hold a command.
    pub fn told_foreman(&self) -> String {
        let remote = &self.remote;
        format!(
            "The remote `{remote}` has another default branch than this repository's record says, so work still starts \
             from the old one. Tell the person in a channel. To follow the remote, they run `git fetch {remote} && git \
             remote set-head {remote} -a` in the repository."
        )
    }
}

/// Work that started without its remote, since that gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreached {
    pub remote: String,
    /// What git said, in one line.
    pub why: String,
    pub from: Known,
}

impl Unreached {
    /// What an operator is told of its new working copy.
    pub fn told_operator(&self) -> String {
        let Self { remote, why, from } = self;
        format!(
            "Your working copy may be behind: the remote `{remote}` could not be reached when it was made ({why}). It \
             starts from {from}. Go on with your work. Before you hand it in, run `git fetch {remote}` and merge the \
             remote's default branch into yours. If the remote is still away then, say so in your ticket."
        )
    }

    /// What a foreman is told of its new checkout.
    pub fn told_foreman(&self) -> String {
        let Self { remote, why, from } = self;
        format!(
            "Your folder may be behind: the remote `{remote}` could not be reached when it was made ({why}). It starts \
             from {from}, and is brought up to date between your turns once the remote answers. A Job that starts \
             meanwhile may be behind too, and its Operator is told."
        )
    }
}

/// What such work starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Known {
    /// What was fetched last of the remote's default branch.
    Fetched,
    /// This local branch, since nothing was ever fetched.
    Local(String),
}

impl fmt::Display for Known {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fetched => f.write_str("what was fetched last"),
            Self::Local(name) => write!(
                f,
                "the local branch `{name}`, since nothing was ever fetched"
            ),
        }
    }
}

/// What a checkout would lose if it followed the default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsaved {
    Changes,
    Commits,
}

/// Why a foreman's checkout does not follow the default branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftBehind {
    /// How many commits it lacks.
    pub by: u32,
    pub because: Unsaved,
}

impl LeftBehind {
    /// What its foreman is told.
    pub fn told(self) -> String {
        let s = if self.by == 1 { "" } else { "s" };
        let has = match self.because {
            Unsaved::Changes => "files that are not committed",
            Unsaved::Commits => "commits that are not on the default branch",
        };
        format!(
            "Your folder is {} commit{s} behind the default branch and stays there, because it has {has}. Save what \
             is worth keeping, and drop the rest. The folder is brought up to date after that turn.",
            self.by
        )
    }
}

/// A job's name, as people and agents will see it.
pub fn job_name(raw: &str) -> Result<String, Refusal> {
    let name = one_line(raw, MAX_NAME, || {
        format!("a Job's name is one line of 1 to {MAX_NAME} characters")
    })?;
    if name.eq_ignore_ascii_case(FOREMAN) {
        return Err(Refusal::invalid(format!(
            "no Job is called {FOREMAN}: agents know the Foreman by that word"
        )));
    }
    Ok(name)
}

/// A floor closes after its jobs, so that no operator is left without one.
pub fn check_floor_may_close(open_jobs: u32) -> Result<(), Refusal> {
    if open_jobs == 0 {
        return Ok(());
    }
    Err(Refusal::conflict(format!(
        "this Foreman still has {open_jobs} open Job(s): close them first"
    )))
}

/// How long the name of a terminal gets. What holds them allows 32, and this leaves room to tell two apart.
const LONGEST_NAME: usize = 27;

/// What an agent's terminal is called wherever terminals are listed: `job-swift`, or `foreman-` and the worksite's
/// folder. It is for reading. Two agents may come out with the same one, and nothing finds a terminal by it.
pub fn terminal_name(worksite: &WorksiteKey, job: Option<&str>) -> String {
    let (kind, what) = match job {
        Some(name) => ("job", name),
        None => ("foreman", worksite.folder_name()),
    };
    short(&format!("{kind}-{}", plain_words(what)))
}

/// What a person's view of a job is called, where it is listed below its foreman: the job's name.
pub fn view_name(job: &str) -> String {
    let name = plain_words(job);
    // A `t` and a number is an address of a terminal, and no name may look like one.
    let after = name.strip_prefix('t').and_then(|rest| rest.chars().next());
    if name.is_empty() || after.is_some_and(|c| c.is_ascii_digit()) {
        return short(&format!("job-{name}"));
    }
    short(&name)
}

fn plain_words(text: &str) -> String {
    let words = text.split(|c: char| !c.is_ascii_alphanumeric());
    let words: Vec<String> = words
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    words.join("-")
}

fn short(name: &str) -> String {
    let end = name.len().min(LONGEST_NAME);
    name[..end].trim_end_matches('-').to_owned()
}

/// What this program would start an agent of one role with: a mark for each engine, and the name of the folder that
/// each engine's files are unpacked into.
#[derive(Debug, Clone, Default)]
pub struct HandedOut {
    pub marks: Vec<String>,
    pub folders: Vec<String>,
}

/// Whether a Restart would give a running agent something else than it started with. `mark` and `folder` are what it
/// started with. One from 0.4.1 or earlier has no mark, and its folder is all there is to go by.
pub fn is_outdated(mark: Option<&str>, folder: Option<&str>, now: &HandedOut) -> bool {
    let gone = |all: &[String], one: &str| !all.iter().any(|current| current == one);
    match mark {
        Some(mark) => gone(&now.marks, mark),
        None => folder.is_some_and(|folder| gone(&now.folders, folder)),
    }
}

/// How many Jobs one search answers with, unless it asks for fewer or more.
pub const JOBS_FOUND: usize = 5;
pub const MAX_JOBS_FOUND: usize = 20;
pub const MAX_JOB_SEARCH: usize = 200;

/// Checks a search for Jobs, and says how many it wants.
pub fn check_job_search(words: Option<&str>, limit: Option<usize>) -> Result<usize, Refusal> {
    if words.is_some_and(|words| words.chars().count() > MAX_JOB_SEARCH) {
        return Err(Refusal::invalid(format!(
            "search with at most {MAX_JOB_SEARCH} characters of words"
        )));
    }
    match limit.unwrap_or(JOBS_FOUND) {
        limit @ 1..=MAX_JOBS_FOUND => Ok(limit),
        _ => Err(Refusal::invalid(format!(
            "a limit is 1 to {MAX_JOBS_FOUND}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{AgentId, JobId, RefusalKind};

    #[test]
    fn the_mark_says_whether_a_restart_changes_something_and_the_folder_stands_in() {
        let now = HandedOut {
            marks: vec!["m".into()],
            folders: vec!["f".into()],
        };
        assert!(!is_outdated(Some("m"), Some("old"), &now));
        assert!(is_outdated(Some("old"), Some("f"), &now));
        assert!(!is_outdated(None, Some("f"), &now));
        assert!(is_outdated(None, Some("old"), &now));
        // Nothing to go by names nobody.
        assert!(!is_outdated(None, None, &now));
    }

    #[test]
    fn a_remote_without_an_answer_is_asked_three_times_and_never_after_fifteen_seconds() {
        let after = |tries, ms| ask_again_after(tries, Duration::from_millis(ms));
        let seconds = |n| Some(Duration::from_secs(n));
        for (what, pause, expected) in [
            ("one that fails at once", after(1, 0), seconds(2)),
            ("and again", after(2, 2_100), seconds(5)),
            ("after the third try", after(3, 7_200), None),
            ("the last moment", after(2, 9_999), seconds(5)),
            ("a try that would begin too late", after(2, 10_000), None),
            ("one that hangs", after(1, 120_000), None),
        ] {
            assert_eq!(pause, expected, "{what}");
        }
    }

    #[test]
    fn whoever_starts_without_the_remote_is_told_why_and_how_to_catch_up() {
        let unreached = |from| Unreached {
            remote: "origin".into(),
            why: "fatal: no route".into(),
            from,
        };
        assert_eq!(
            unreached(Known::Fetched).told_operator(),
            "Your working copy may be behind: the remote `origin` could not be reached when it was made (fatal: no \
             route). It starts from what was fetched last. Go on with your work. Before you hand it in, run `git fetch \
             origin` and merge the remote's default branch into yours. If the remote is still away then, say so in \
             your ticket."
        );
        assert_eq!(
            unreached(Known::Local("main".into())).told_foreman(),
            "Your folder may be behind: the remote `origin` could not be reached when it was made (fatal: no route). \
             It starts from the local branch `main`, since nothing was ever fetched, and is brought up to date between \
             your turns once the remote answers. A Job that starts meanwhile may be behind too, and its Operator is \
             told."
        );
    }

    #[test]
    fn a_foreman_hears_of_another_default_branch_and_what_the_person_can_run() {
        let other = OtherDefault {
            remote: "origin".into(),
            from: "main".into(),
            to: "develop".into(),
        };
        assert_eq!(
            other.told_foreman(),
            "The remote `origin` has another default branch than this repository's record says, so work still starts \
             from the old one. Tell the person in a channel. To follow the remote, they run `git fetch origin && git \
             remote set-head origin -a` in the repository."
        );
    }

    #[test]
    fn jobs_are_counted_by_how_they_are() {
        use Status::{Blocked, Ended, Idle, Stopped, Unseen, Working};
        assert_eq!(jobs_line(vec![]), None);
        assert_eq!(
            jobs_line(vec![Stopped, Ended, Working, Idle, Blocked, Working]).as_deref(),
            Some("Jobs: 2 working, 1 idle, 1 blocked, 1 ended, 1 stopped by the person")
        );
        assert_eq!(
            jobs_line(vec![Unseen, Unseen]).as_deref(),
            Some("Jobs: 2 cannot be seen")
        );
    }

    #[test]
    fn a_terminal_has_a_name_to_read() {
        let worksite = WorksiteKey::parse("/work/My.Repo_2").expect("a worksite");
        assert_eq!(terminal_name(&worksite, None), "foreman-my-repo-2");
        for (job, name) in [
            ("swift", "job-swift"),
            (" Fix the  log-in! ", "job-fix-the-log-in"),
            ("überall", "job-berall"),
            ("船", "job"),
            (
                "a very long name for one job",
                "job-a-very-long-name-for-on",
            ),
            ("twenty-two-letters-xxx yes", "job-twenty-two-letters-xxx"),
        ] {
            assert_eq!(terminal_name(&worksite, Some(job)), name);
            assert!(name.len() <= LONGEST_NAME);
        }
    }

    #[test]
    fn a_view_is_called_after_its_job() {
        for (job, name) in [
            ("swift", "swift"),
            ("Fix the log-in", "fix-the-log-in"),
            ("t7", "job-t7"),
            ("tern", "tern"),
            ("船", "job"),
        ] {
            assert_eq!(view_name(job), name);
        }
    }

    #[test]
    fn a_name_is_one_short_line() {
        assert_eq!(job_name("  kestrel "), Ok("kestrel".into()));
        assert_eq!(job_name(&"é".repeat(40)), Ok("é".repeat(40)));
        for bad in [
            "",
            "  ",
            "Foreman",
            "two\nlines",
            "a\u{1b}[2J",
            &"x".repeat(41),
        ] {
            assert_eq!(job_name(bad).unwrap_err().kind, RefusalKind::Invalid);
        }
    }

    #[test]
    fn an_agent_waits_when_it_is_stuck_or_stopped_with_open_work() {
        for (holds, asks) in [(false, false), (false, true), (true, false), (true, true)] {
            assert!(!waits_for_person(Standing::Busy, holds, asks));
            assert!(!waits_for_person(Standing::Stopped, holds, asks));
            assert!(waits_for_person(Standing::Stuck, holds, asks));
            let at_rest = waits_for_person(Standing::AtRest, holds, asks);
            assert_eq!(at_rest, holds && !asks);
        }
    }

    #[test]
    fn trouble_is_told_once_it_lasts() {
        assert!(has_lasted(None, 0) && has_lasted(Some(1), TROUBLE_LASTS_MS + 1));
        assert!(!has_lasted(Some(2), TROUBLE_LASTS_MS + 1));
        for trouble in Trouble::ALL {
            assert_eq!(Trouble::parse(trouble.as_str()), Some(trouble));
            assert!(trouble.told("swift", "why").contains("swift"));
        }
        let ended = Trouble::Ended.told("swift", "Its program ended by itself");
        assert!(
            ended.contains("by itself. If it has a ticket, start it again"),
            "{ended}"
        );
        assert_eq!(
            Trouble::Stopped.told("heron", ""),
            "The person stopped the Operator of heron. Leave it stopped: only they start it again. Its Job keeps its \
             tickets, so give them to nobody else unless the person asks for it."
        );
    }

    #[test]
    fn a_checkout_is_looked_at_after_each_turn_and_now_and_then() {
        let last = Some(Looked {
            at: 10,
            rests_since: Some(5),
        });
        assert!(look_due(None, Some(5), 10));
        assert!(!look_due(last, Some(5), 9 + LOOK_EVERY_MS));
        assert!(look_due(last, Some(5), 10 + LOOK_EVERY_MS));
        assert!(look_due(last, Some(11), 12));
        let left = LeftBehind {
            by: 1,
            because: Unsaved::Changes,
        };
        assert!(left.told().contains("is 1 commit behind"));
    }

    #[test]
    fn a_foreman_runs_the_jobs_of_its_own_floor_only() {
        let (own, other) = (FloorId::mint(1), FloorId::mint(2));
        let foreman = Caller::Foreman {
            agent: AgentId::mint(1),
            floor: own.clone(),
        };
        let operator = Caller::Operator {
            agent: AgentId::mint(2),
            job: JobId::mint(1),
            floor: own.clone(),
            worksite: WorksiteKey::parse("/work/repo").unwrap(),
        };
        let all = [Post::Foreman, Post::Operator(&own), Post::Operator(&other)];
        let may = |caller| all.map(|agent| check_runs(caller, agent).is_ok());
        assert_eq!(may(&Caller::Human), [true, true, true]);
        assert_eq!(may(&foreman), [false, true, false]);
        assert_eq!(may(&operator), [false, false, false]);
    }

    #[test]
    fn a_floor_closes_after_its_jobs() {
        assert_eq!(check_floor_may_close(0), Ok(()));
        let refused = check_floor_may_close(2).unwrap_err();
        assert_eq!(refused.kind, RefusalKind::Conflict);
    }
}
