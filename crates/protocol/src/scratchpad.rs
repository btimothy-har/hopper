use hopper_domain::FloorId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Shown as `S12`. It counts by worksite, and no number is used again.
    pub id: i64,
    /// The floor that wrote it. Later floors at the same worksite read it too.
    pub floor_id: FloorId,
    pub text: String,
    /// Left out of a search's answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    pub standing_rule: bool,
    pub at: i64,
    pub struck_at: Option<i64>,
    pub struck_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntriesResponse {
    pub entries: Vec<Entry>,
    /// How many more matched than the limit allowed.
    pub more: usize,
}
