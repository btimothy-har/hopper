//! Reads a conversation from the file that Claude Code keeps it in: one JSON object a line, only ever added to.

use hopper_engine::lines::{self, milliseconds, text};
use hopper_engine::{EngineError, Entry, EntryKind, Page, Position};
use serde_json::Value;
use std::path::Path;

pub fn read(path: &Path, from: Position) -> Result<Page, EngineError> {
    lines::read(path, from, add)
}

pub fn newest(path: &Path) -> Result<Vec<Entry>, EngineError> {
    lines::newest(path, add)
}

/// What a run printed, a message a line in the form of the file. It leaves out what it was asked.
pub fn streamed(asked: &str, printed: &str) -> Vec<Entry> {
    let mut entries = vec![Entry {
        at: None,
        kind: EntryKind::Told {
            text: asked.to_owned(),
        },
    }];
    for line in printed.lines() {
        // The last line of a run that was stopped may be cut off.
        if let Ok(line) = serde_json::from_str(line) {
            add(&line, &mut entries);
        }
    }
    entries
}

/// The words of a message, whose content is a text or a list of blocks.
fn words(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => {
            let texts = blocks.iter().filter_map(|block| match block {
                Value::String(text) => Some(text.as_str()),
                _ => (block["type"] == "text").then(|| text(block, "text")),
            });
            texts.collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    }
}

/// Claude Code says before and after a post how it came. Only the post is worth reading.
fn unframed(words: &str) -> &str {
    let Some(rest) = words.strip_prefix("The hopper plugin sent a message") else {
        return words;
    };
    let post = rest.split_once('\n').map_or(rest, |(_, post)| post);
    post.rsplit_once("\n\nThis is how Claude Code surfaces")
        .map_or(post, |(post, _)| post)
}

/// Leaves out what Claude Code answered to a command of the person's, which the agent did not do.
fn tell(words: &str, push: &mut impl FnMut(EntryKind)) {
    if !words.trim().is_empty() && !words.starts_with("<local-command-") {
        push(EntryKind::Told {
            text: unframed(words).to_owned(),
        });
    }
}

fn add(line: &Value, entries: &mut Vec<Entry>) {
    // What a subagent said is no part of the agent's own conversation.
    if line["isSidechain"] == true {
        return;
    }
    let at = milliseconds(text(line, "timestamp"));
    let mut push = |kind| entries.push(Entry { at, kind });
    let content = &line["message"]["content"];
    match text(line, "type") {
        "user" if line["isCompactSummary"] == true => push(EntryKind::Shortened {
            summary: words(content),
        }),
        // Claude Code's own remarks, which nobody told the agent.
        "user" if line["isMeta"] == true => {}
        "user" => {
            for block in content.as_array().into_iter().flatten() {
                if block["type"] == "tool_result" {
                    push(EntryKind::Returned {
                        call: text(block, "tool_use_id").to_owned(),
                        text: words(&block["content"]),
                        failed: block["is_error"] == true,
                    });
                }
            }
            tell(&words(content), &mut push);
        }
        // A post that joined a turn, what the server says of where the agent stands, and a post that waited for
        // somebody to type.
        "attachment" => {
            let attachment = &line["attachment"];
            match text(attachment, "type") {
                "queued_command" => tell(&words(&attachment["prompt"]), &mut push),
                "plugin_note" | "hook_additional_context" => {
                    tell(&words(&attachment["content"]), &mut push);
                }
                _ => {}
            }
        }
        "assistant" if line["isApiErrorMessage"] == true => push(EntryKind::Failed {
            text: words(content),
        }),
        "assistant" => {
            for block in content.as_array().into_iter().flatten() {
                match text(block, "type") {
                    "text" if !text(block, "text").trim().is_empty() => push(EntryKind::Said {
                        text: text(block, "text").to_owned(),
                    }),
                    "thinking" if !text(block, "thinking").trim().is_empty() => {
                        push(EntryKind::Thought {
                            text: text(block, "thinking").to_owned(),
                        });
                    }
                    "tool_use" => push(EntryKind::Called {
                        call: text(block, "id").to_owned(),
                        tool: text(block, "name").to_owned(),
                        arguments: block["input"].clone(),
                    }),
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_failed_turn_keeps_its_reason() {
        let mut entries = Vec::new();
        let content = json!([{"type": "text", "text": "No credit"}]);
        add(
            &json!({"type": "assistant", "isApiErrorMessage": true, "message": {"content": content}}),
            &mut entries,
        );
        assert_eq!(
            entries[0].kind,
            EntryKind::Failed {
                text: "No credit".into()
            }
        );
    }
}
