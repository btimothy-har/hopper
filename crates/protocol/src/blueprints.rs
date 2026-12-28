use crate::Person;
use hopper_domain::WorksiteKey;
use hopper_domain::blueprints;
use serde::{Deserialize, Serialize};

/// A job's blueprint. A job has one at a time that is not over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blueprint {
    pub id: i64,
    pub worksite: WorksiteKey,
    /// Whose blueprint it is.
    pub operator: Person,
    #[serde(flatten)]
    pub blueprint: blueprints::Blueprint,
    pub created_at: i64,
    /// When anything about it changed last.
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlueprintsResponse {
    /// Those that are not over first, and the newest first among them.
    pub blueprints: Vec<Blueprint>,
}

/// What the time of one run of a check went on, by the record of what its checker did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckAccount {
    #[serde(flatten)]
    pub account: blueprints::Account,
}

/// What the person does to a blueprint. `hold` is the number of the hold that was on the screen, so that an answer
/// never meets a newer one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ActOnBlueprint {
    /// Has the operator go on, or the step checked again after a check without a result.
    Continue {
        hold: u32,
        #[serde(default)]
        text: String,
    },
    /// Lets it pass as it is, or agrees to a change.
    Approve {
        hold: u32,
        #[serde(default)]
        text: String,
    },
    /// Has it fixed after all, or leaves the blueprint as it was.
    Refuse { hold: u32, text: String },
    /// Ends the blueprint. What was done stays in the working copy.
    Stop { text: String },
}
