use hopper_domain::WorksiteKey;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worksite {
    pub key: WorksiteKey,
    /// What to call it on screen. The folder's own name unless the person chose another.
    pub label: String,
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
