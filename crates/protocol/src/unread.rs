//! JSON that an agent wrote into a file.

use hopper_domain::Refusal;
use serde::de::DeserializeOwned;
use serde_json::error::Category;

/// Reads it, or says where it is wrong without repeating any of it. `what` says which field is what.
pub(crate) fn read<T: DeserializeOwned>(json: &str, file: &str, what: &str) -> Result<T, Refusal> {
    serde_json::from_str(json).map_err(|e| {
        let at = format!("line {}, column {}", e.line(), e.column());
        Refusal::invalid(match e.classify() {
            Category::Data => {
                format!("{file} has something at or before {at} that does not belong there: {what}")
            }
            Category::Eof => {
                format!("{file} ends too early: a bracket or a quote is not closed")
            }
            Category::Syntax | Category::Io => {
                format!("{file} is no JSON at {at}: put that right")
            }
        })
    })
}
