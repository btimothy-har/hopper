//! What leaves the outbox: exactly the version that the person approved, and the line that says so.

use super::draft::remarks_at;
use super::{Content, Remark};

pub const AFTER_REVIEW: &str = "[posted by an AI agent, after human review]";
pub const AFTER_EDITS: &str = "[posted by an AI agent, after human edits]";
/// How every such line begins, also one that an agent wrote itself.
const BEGINS: &str = "[posted by an AI agent";

/// A text and its remarks as others will read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoingOut {
    /// The one that the remarks are at which answer nobody. `None` without any.
    pub commit: Option<String>,
    pub text: String,
    pub remarks: Vec<Remark>,
}

/// Takes the last line off, where somebody wrote one or more: Hopper knows which is true.
pub(super) fn without_last_line(text: &str) -> &str {
    let mut text = text.trim_end();
    loop {
        let start = text.rfind('\n').map_or(0, |at| at + 1);
        let last = text[start..].trim();
        if !(last.starts_with(BEGINS) && last.ends_with(']')) {
            return text;
        }
        text = text[..start].trim_end();
    }
}

/// Adds the last line: under the text, or under each remark where there is no text. `is_edited` says that the person
/// made this version.
pub fn going_out(content: &Content, is_edited: bool) -> GoingOut {
    let mut out = GoingOut {
        commit: remarks_at(&content.remarks).next().map(str::to_owned),
        text: content.text.clone(),
        remarks: content.remarks.clone(),
    };
    if content.last_line {
        let line = if is_edited { AFTER_EDITS } else { AFTER_REVIEW };
        let add = |text: &mut String| *text = format!("{text}\n\n{line}");
        if out.text.is_empty() {
            out.remarks.iter_mut().for_each(|one| add(&mut one.text));
        } else {
            add(&mut out.text);
        }
    }
    out
}
