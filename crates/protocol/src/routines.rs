use hopper_domain::WorksiteKey;
use hopper_domain::routines::{Days, TimeOfDay};
use serde::{Deserialize, Serialize};

/// What the person wants the worksite's Foreman to look at, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routine {
    pub id: i64,
    pub worksite: WorksiteKey,
    pub name: String,
    pub words: String,
    /// The name of the channel that the Foreman posts in when there is something to say.
    pub channel: String,
    /// The routine rests while its channel is archived.
    pub channel_archived: bool,
    pub days: Days,
    /// What the clocks of `zone` show when it is due.
    pub time: TimeOfDay,
    pub zone: String,
    /// When it is due next. Absent while it is switched off.
    pub next_at: Option<i64>,
    /// When it was last handed to a Foreman. What came of that is not known.
    pub last_run_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutinesResponse {
    pub routines: Vec<Routine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditRoutine {
    /// Whether it is switched on. Switching it on again counts from now.
    pub on: bool,
}
