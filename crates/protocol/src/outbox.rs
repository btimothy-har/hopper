use crate::{Person, TicketRef};
use hopper_domain::outbox::{Content, Draft, GoingOut, OutboxNumber, Place, Standing, going_out};
use hopper_domain::walkthroughs::Side;
use hopper_domain::{Refusal, WorksiteKey};
use serde::{Deserialize, Serialize};

/// A text in the outbox as a list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxText {
    pub worksite: WorksiteKey,
    pub number: OutboxNumber,
    /// The ticket that it belongs to. Comments go into its conversation.
    pub ticket: TicketRef,
    /// The title of its newest version, as are the next two.
    pub title: String,
    pub to: String,
    /// What it is for, in a sentence.
    pub purpose: String,
    /// The agent that filed it.
    pub author: Person,
    pub at: i64,
    /// When its newest version was filed.
    pub version_at: i64,
    pub standing: Standing,
    /// For how many milliseconds it could still be stopped when this was read. `None` unless it is approved. The clock
    /// of whoever reads it may be another one.
    pub stop_within: Option<u32>,
    /// The person's comments that wait to be sent.
    pub unsent: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxResponse {
    /// Those that are not over first, and the newest first among them.
    pub texts: Vec<OutboxText>,
    /// The limit cut the list short.
    pub more: bool,
    /// How many need the person, also of those that the limit left out.
    pub waiting: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxDetail {
    pub text: OutboxText,
    /// The newest last. That one is sent.
    pub versions: Vec<TextVersion>,
    /// On every version, in the order of their numbers.
    pub comments: Vec<TextComment>,
}

/// It never changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextVersion {
    /// Counts from 1 in its text.
    pub number: u32,
    /// An agent, or the person when they edited it.
    pub author: Person,
    pub at: i64,
    pub content: Content,
}

/// Only the person writes one. The next version is the answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextComment {
    /// Counts from 1 in its text. One that was taken back leaves a gap.
    pub number: u32,
    /// The version that it is about.
    pub version: u32,
    pub place: Place,
    /// The place in words, as agents are told of it.
    pub label: String,
    pub text: String,
    /// When it was written down.
    pub at: i64,
    /// `None` while only the person sees it.
    pub sent_at: Option<i64>,
}

/// The comments on a text that a post brought into its ticket. Their words are with the text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentTextComments {
    pub text: OutboxNumber,
    pub comments: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeepTextComment {
    pub version: u32,
    pub place: Place,
    pub text: String,
    /// As in `WritePost`.
    #[serde(default)]
    pub key: Option<String>,
}

/// What the person does to a text. `version` and `approvals` are those that were on the screen, so that a yes never meets
/// what they have not seen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ActOnText {
    /// Has it sent, for the first time or again.
    Approve {
        version: u32,
        approvals: u32,
    },
    Stop,
    /// Sends the comments that wait.
    SendBack,
    /// Says no for good. Comments that wait go along.
    Refuse {
        #[serde(default)]
        why: String,
    },
    /// Says whether it was sent, where nobody knew.
    Settle {
        approvals: u32,
        was_sent: bool,
    },
    /// Makes a version of the person's own from `on`. Remarks that are not named stay, and one without words is left out.
    Edit {
        on: u32,
        text: String,
        #[serde(default)]
        remarks: Vec<RemarkWords>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemarkWords {
    /// From 1, in the version that is edited.
    pub number: u32,
    pub text: String,
}

/// Reads what an agent wrote as `outbox.json`. What it may hold, `hopper_domain::outbox::check` says.
pub fn read_outbox_draft(json: &str) -> Result<Draft, Refusal> {
    crate::unread::read(
        json,
        "outbox.json",
        "`remarks` is a list, `change` and `answers` are objects, `last_line` is true or false, and everything else is \
         text",
    )
}

/// What the command of a text gets when it has remarks.
#[derive(Serialize)]
struct WithRemarks<'a> {
    commit: Option<&'a str>,
    text: &'a str,
    remarks: Vec<OneRemark<'a>>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum OneRemark<'a> {
    /// It stands where the other comment does.
    Answer { answers: &'a str, text: &'a str },
    AtLines {
        path: &'a str,
        side: Side,
        first: u32,
        last: u32,
        text: &'a str,
    },
}

/// What the command of a text gets on its standard input: the plain text, or JSON where there are remarks. `is_edited`
/// says that the person made this version.
pub fn for_the_command(content: &Content, is_edited: bool) -> Result<String, serde_json::Error> {
    let GoingOut {
        commit,
        text,
        remarks,
    } = going_out(content, is_edited);
    if remarks.is_empty() {
        return Ok(text);
    }
    let remarks = remarks.iter().map(|one| match &one.answers {
        Some(other) => OneRemark::Answer {
            answers: &other.id,
            text: &one.text,
        },
        None => OneRemark::AtLines {
            path: &one.path,
            side: one.side,
            first: one.first,
            last: one.last,
            text: &one.text,
        },
    });
    serde_json::to_string(&WithRemarks {
        commit: commit.as_deref(),
        text: &text,
        remarks: remarks.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use hopper_domain::outbox::{Found, check, is_sound};
    use serde_json::{Value, json};

    fn content(remarks: &Value) -> Content {
        let raw = json!({
            "title": "Review of pull request 63", "to": "Tomas Reed", "other": 1,
            "context": ["It asks for one change.", "He wrote it in two days."], "text": "Thank you.",
            "change": {"to": "aaaa"}, "command": ["jq .text |", "  send"], "remarks": remarks,
        });
        let draft = read_outbox_draft(&raw.to_string()).expect("reads");
        let found = |one: hopper_domain::outbox::Wanted| {
            let sign = if one.side == Side::Now { "+" } else { "-" };
            Ok(Found {
                commit: one.change.to.as_str().repeat(10),
                code: (one.first..=one.last)
                    .map(|n| format!("{sign}{n}"))
                    .collect(),
            })
        };
        let found: Vec<_> = draft
            .wanted()
            .expect("is clear")
            .into_iter()
            .map(found)
            .collect();
        check(&draft, &found).expect("is taken")
    }

    #[test]
    fn what_an_agent_wrote_reads_loosely_and_comes_back_as_it_is_kept() {
        let made = content(&json!([
            {"file": "src/a.ts", "line": 14, "text": ["One.", "Two."]},
            {"path": "src/a.ts", "lines": [3, 5], "side": "left", "text": "Why?", "change": {"to": "aaaa"}},
        ]));
        assert_eq!(
            made.context,
            "It asks for one change.\n\nHe wrote it in two days."
        );
        assert_eq!(made.command, "jq .text |\n  send");
        assert_eq!(made.remarks[0].text, "One.\n\nTwo.");
        assert_eq!((made.remarks[1].first, made.remarks[1].last), (3, 5));
        assert!(is_sound(&made));
        let kept = serde_json::to_string(&made).expect("writes");
        assert_eq!(serde_json::from_str::<Content>(&kept).expect("reads"), made);
    }

    #[test]
    fn what_is_no_text_is_refused_with_its_line() {
        for (raw, said) in [
            ("{\n\"title\": }", "outbox.json is no JSON at line 2"),
            ("{\"title\": \"a\"", "ends too early"),
            ("{\"remarks\": \"secret\"}", "`remarks` is a list"),
            (
                "{\"last_line\": \"secret\"}",
                "`last_line` is true or false",
            ),
        ] {
            let refusal = read_outbox_draft(raw).expect_err(raw).message;
            assert!(refusal.contains(said), "{refusal}");
            assert!(!refusal.contains("secret"), "{refusal}");
        }
    }

    #[test]
    fn a_command_gets_the_plain_text_or_json_with_the_remarks() {
        let said =
            |content: &Content, is_edited| for_the_command(content, is_edited).expect("writes");
        assert_eq!(
            said(&content(&json!([])), false),
            "Thank you.\n\n[posted by an AI agent, after human review]"
        );

        let both = content(&json!([
            {"path": "src/a.ts", "side": "before", "lines": "15-17", "text": "Why?"},
            {"path": "src/a.ts", "lines": 2, "text": "Done.", "change": {"to": "bbbb"},
             "answers": {"id": "T_1", "who": "Nora Lind", "text": "secret"}},
        ]));
        let found: Value = serde_json::from_str(&said(&both, true)).expect("is JSON");
        assert_eq!(
            found,
            json!({
                "commit": "a".repeat(40),
                "text": "Thank you.\n\n[posted by an AI agent, after human edits]",
                "remarks": [
                    {"path": "src/a.ts", "side": "before", "first": 15, "last": 17, "text": "Why?"},
                    {"answers": "T_1", "text": "Done."},
                ],
            })
        );
    }
}
