use hopper_domain::WorksiteKey;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Which engine does what, by name. Whatever is left out is decided elsewhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EngineChoice {
    pub foreman: Option<String>,
    pub operator: Option<String>,
    pub checker: Option<String>,
}

/// A model and how hard it thinks, in an engine's own words. What is left out is decided elsewhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelChoice {
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// What one engine works with in each role. What is left out the engine decides, but a job of level high or low takes what
/// `job_default` says, and the summary of a channel what `foreman` says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelsChoice {
    pub foreman: ModelChoice,
    pub job_high: ModelChoice,
    pub job_default: ModelChoice,
    pub job_low: ModelChoice,
    pub checker: ModelChoice,
    /// Whoever keeps the summaries of channels.
    pub summary: ModelChoice,
    pub subagents: ModelChoice,
}

/// What is set about the working copies of one worksite, for its jobs and its foremen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CopiesChoice {
    /// The folder they are made in. Without it they are with Hopper's own files.
    pub folder: Option<String>,
    /// The only folders of the repository that a copy has, besides the worksite's own. Without it a copy has
    /// everything.
    pub only: Option<Vec<String>>,
}

/// What the person's file of settings says, with the usual value for what it leaves out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsResponse {
    /// Where the file is on the machine that Hopper runs on.
    pub file: String,
    /// Names what the file held. A change says which one it was made from.
    pub version: String,
    /// Why the file cannot be read. The values here are then the last ones that could be, and nothing can be changed.
    pub problem: Option<String>,
    pub engines: EngineChoice,
    pub worksite_engines: BTreeMap<WorksiteKey, EngineChoice>,
    /// By the name of the engine.
    pub models: BTreeMap<String, ModelsChoice>,
    pub worksite_models: BTreeMap<WorksiteKey, BTreeMap<String, ModelsChoice>>,
    pub copies: BTreeMap<WorksiteKey, CopiesChoice>,
    pub check_minutes: u64,
    pub leftover_days: u32,
    pub backups: u32,
    pub log_days: u32,
    /// Changed only in the file.
    pub port: u16,
    /// The names besides this machine's own that the server answers to.
    pub hosts: Vec<String>,
    pub setup: BTreeMap<WorksiteKey, String>,
    /// The names of what the file says and the running server does not do yet, because it reads that when it starts.
    pub waits_for_restart: Vec<String>,
    /// The engines that this Hopper has, by name. The first does whatever nobody set. It knows them without asking
    /// their programs, so who shows the settings does not have to wait for `EnginesResponse`.
    pub known_engines: Vec<String>,
}

/// Changes what is named here and leaves the rest of the file. A map replaces the one that was there.
///
/// What could lock the person out has no field, so no browser can change it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditSettings {
    /// The version that the person looked at.
    pub version: String,
    #[serde(default)]
    pub engines: Option<EngineChoice>,
    #[serde(default)]
    pub worksite_engines: Option<BTreeMap<WorksiteKey, EngineChoice>>,
    #[serde(default)]
    pub models: Option<BTreeMap<String, ModelsChoice>>,
    #[serde(default)]
    pub worksite_models: Option<BTreeMap<WorksiteKey, BTreeMap<String, ModelsChoice>>>,
    #[serde(default)]
    pub copies: Option<BTreeMap<WorksiteKey, CopiesChoice>>,
    /// What runs in every new working copy of a worksite. One that is left out of the map has no command.
    #[serde(default)]
    pub setup: Option<BTreeMap<WorksiteKey, String>>,
    #[serde(default)]
    pub check_minutes: Option<u64>,
    #[serde(default)]
    pub leftover_days: Option<u32>,
    #[serde(default)]
    pub backups: Option<u32>,
    #[serde(default)]
    pub log_days: Option<u32>,
    #[serde(default)]
    pub hosts: Option<Vec<String>>,
}

/// An engine that this Hopper has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineState {
    pub name: String,
    pub version: Option<String>,
    /// Why it cannot work now, in words for the person who has to fix it.
    pub problem: Option<String>,
    /// What can be set about its models. `null` when nobody can say.
    pub offers: Option<ModelsOffered>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelsOffered {
    /// What this person can choose from, in the engine's order.
    pub models: Vec<OfferedModel>,
    /// Why the engine did not say which models there are, in words for the person.
    pub models_problem: Option<String>,
    /// Its words for how hard a model thinks, the least first.
    pub efforts: Vec<String>,
    /// Whether subagents can have a model of their own.
    pub subagent_model: bool,
    pub subagent_effort: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferedModel {
    /// What the settings say to choose it.
    pub name: String,
    /// What a person calls it.
    pub label: String,
    /// Who provides it, where the engine has several.
    pub group: Option<String>,
    /// The engine's words that this model takes. Empty when it cannot be told how hard to think.
    pub efforts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnginesResponse {
    /// The first does whatever nobody set.
    pub engines: Vec<EngineState>,
}
