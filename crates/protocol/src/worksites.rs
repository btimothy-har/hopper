use crate::Person;
use hopper_domain::WorksiteKey;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worksite {
    pub key: WorksiteKey,
    /// What to call it on screen. The folder's own name unless the person chose another.
    pub label: String,
    /// The folders it was in before, by which old addresses still name it.
    #[serde(default)]
    pub former: Vec<WorksiteKey>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorksitesResponse {
    /// The active ones.
    pub worksites: Vec<Worksite>,
    pub inactive: Vec<Worksite>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorksiteAction {
    MakeInactive,
    MakeActive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActOnWorksite {
    pub worksite: WorksiteKey,
    pub action: WorksiteAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddWorksite {
    pub key: WorksiteKey,
    #[serde(default)]
    pub label: Option<String>,
}

/// Another name for a worksite. Its folder stays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameWorksite {
    pub worksite: WorksiteKey,
    pub label: String,
}

/// Asks what it would mean to have a worksite in another folder. Nothing is changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookAtFolder {
    pub worksite: WorksiteKey,
    pub folder: WorksiteKey,
}

/// What another folder is to a worksite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderKin {
    /// The repository that the worksite is in, which was moved or renamed.
    Same,
    /// A clone or a copy of it.
    Clone,
    /// Nobody can tell. The person has to say that they are sure.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderLook {
    pub kin: FolderKin,
    /// The agents that run, which are restarted once.
    pub restarts: Vec<Person>,
    /// The Foreman is open and gets a new checkout, since its own belongs to the other repository.
    pub new_checkout: bool,
}

/// The folder that a worksite is in from now on. The person moved or renamed the repository themselves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeFolder {
    pub worksite: WorksiteKey,
    pub folder: WorksiteKey,
    /// Another name along with it. A blank one is the new folder's own. Without it the name stays.
    #[serde(default)]
    pub label: Option<String>,
    /// The person's word that it is the same repository, for when nobody can tell.
    #[serde(default)]
    pub sure: bool,
}

/// Whether a worksite's folder is on the machine now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderResponse {
    pub is_there: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportWorksite {
    pub worksite: WorksiteKey,
}

/// A worksite's file, ready to be fetched for an hour.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Export {
    /// Fetch it under this.
    pub id: String,
    /// In bytes.
    pub size: u64,
    /// The names of the Jobs that are open. They do not come along, and what they did not push stays behind.
    pub open_jobs: Vec<String>,
}

/// What is in a worksite's file that was sent. Nothing of it is taken in yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Import {
    /// Take it in under this, within an hour.
    pub id: String,
    pub name: String,
    /// Where the worksite was on the other machine.
    pub folder: String,
    pub made_at: i64,
    pub channels: u32,
    pub tickets: u32,
    pub posts: u32,
    pub notes: u32,
    pub routines: u32,
    /// The names of the Jobs that were open when the file was made. They are closed here, and their tickets go back to
    /// the queue.
    pub open_jobs: Vec<String>,
    /// The command that ran in every new working copy there. It runs here only when `TakeIn` says so.
    pub setup: Option<String>,
    /// Whether the other machine had a folder of its own for working copies. That one stays there.
    pub had_copies_folder: bool,
}

/// Takes a worksite in that was sent before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TakeIn {
    /// The clone of its repository on this machine.
    pub folder: WorksiteKey,
    /// Whether the set-up command in the file shall run here too.
    #[serde(default)]
    pub with_setup: bool,
}
