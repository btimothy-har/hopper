use crate::{Person, TicketRef};
use hopper_domain::walkthroughs::{
    ChangeKind, Compared, Cut, Draft, FileChange, FileType, Place, Stop, WalkthroughNumber,
};
use hopper_domain::{Refusal, WorksiteKey};
use serde::{Deserialize, Serialize};
use serde_json::error::Category;

/// A walkthrough as a list shows it. It never changes, and what people say about it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walkthrough {
    pub worksite: WorksiteKey,
    pub number: WalkthroughNumber,
    /// The ticket whose work it shows. Comments go into its conversation.
    pub ticket: TicketRef,
    pub title: String,
    pub author: Person,
    pub at: i64,
    /// The newest walkthrough of the same ticket, when it is another one.
    pub newer: Option<WalkthroughNumber>,
    pub stop_count: u32,
    /// The comments that were sent, answers among them.
    pub sent: u32,
    /// The person's comments that wait to be sent.
    pub unsent: u32,
    /// What others wrote after `read_through`.
    pub unread: u32,
    /// The newest comment that the person has read, or 0.
    pub read_through: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkthroughsResponse {
    /// The newest first.
    pub walkthroughs: Vec<Walkthrough>,
    /// The limit cut the list short.
    pub more: bool,
    /// What others wrote and the person has not read, in all that fit, also in those that the limit left out.
    pub unread: u32,
}

/// A walkthrough with all but the content of its files and the lines of its diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkthroughDetail {
    pub walkthrough: Walkthrough,
    /// Which change it shows. `None` for a plan of a Foreman, and for one from before this was kept.
    pub shows: Option<Compared>,
    pub stops: Vec<Stop>,
    pub files: Vec<WalkthroughFile>,
    /// What the change did to each file, by path, and the files that a stop shows and that did not change.
    pub changes: Vec<ChangedFile>,
    /// In the order of their numbers.
    pub comments: Vec<Comment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkthroughFile {
    /// As the things name it in `file`.
    pub name: String,
    #[serde(rename = "type")]
    pub kind: FileType,
    /// In bytes.
    pub size: u64,
}

/// A file of the diff without its lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedFile {
    pub path: String,
    /// Where it was before, when it moved.
    pub was: Option<String>,
    pub kind: ChangeKind,
    pub added: u32,
    pub removed: u32,
    pub cut: Option<Cut>,
    /// The first stop that shows it, from 1. `None` for a file that no stop names.
    pub stop: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffResponse {
    pub files: Vec<FileChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    /// Counts from 1 in its walkthrough. One that was taken back leaves a gap.
    pub number: u32,
    pub author: Person,
    pub place: Place,
    /// The place in words, as agents are told of it.
    pub label: String,
    pub text: String,
    /// When it was written down.
    pub at: i64,
    /// `None` while only the person sees it.
    pub sent_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentsResponse {
    pub comments: Vec<Comment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeepComment {
    pub place: Place,
    pub text: String,
    /// As in `WritePost`.
    #[serde(default)]
    pub key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditComment {
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadComments {
    /// The newest one that was on the screen.
    pub through: u32,
}

/// The comments that a post brought into its ticket. Their words are with the walkthrough.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentComments {
    pub walkthrough: WalkthroughNumber,
    pub comments: Vec<u32>,
}

/// Reads what an agent wrote as `walkthrough.json`. What it may hold, `hopper_domain::walkthroughs::check` says.
pub fn read_draft(json: &str) -> Result<Draft, Refusal> {
    serde_json::from_str(json).map_err(|e| {
        let at = format!("line {}, column {}", e.line(), e.column());
        Refusal::invalid(match e.classify() {
            Category::Data => format!(
                "walkthrough.json has something at or before {at} that does not belong there: `stops`, `show`, \
                 `versions` and `steps` are lists, `points` and `change` are objects, and everything else is text"
            ),
            Category::Eof => "walkthrough.json ends too early: a bracket or a quote is not closed".into(),
            Category::Syntax | Category::Io => format!("walkthrough.json is no JSON at {at}: put that right"),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::read_draft;
    use hopper_domain::walkthroughs::{ChangeKind, File, FileChange, check};
    use serde_json::{Value, json};

    /// The tidy form of a payload is a payload too, which the same rules leave as it is.
    #[test]
    fn what_was_made_of_a_payload_reads_the_same_again() {
        let text = |kind: &str| json!({"kind": kind, "text": "a,b\n\"1\",2\n"});
        // Such a path is longer than a name may be.
        let long = format!("{}/a.rs", "d".repeat(300));
        let raw = json!({
            "title": "Hold the\nstock", "other": 1,
            "stops": [{"title": "One", "words": ["(A) a", "b"], "show": [
                {"kind": "table", "name": "Times", "from": "Run at 14:47", "points": {"(A)": 1},
                 "versions": [{"name": "Before", "text": "a"}, {"file": "./t.csv", "points": {"A": "x\ny"}}]},
                {"kind": "code", "file": "src/a.rs", "lines": 12},
                {"kind": "code", "versions": [{"file": "src/a.rs", "lines": ["1-2", "4"]}]},
                text("text"), text("diagram"), text("page"),
                {"kind": "Chart", "draw": "lines", "text": "a"},
                {"kind": "pictures", "steps": [{"file": "p.svg", "text": "One"}, {"file": "p.svg"}]},
                {"kind": "pictures", "file": "p.svg", "text": null},
                {"kind": "link", "url": "https://example.com/a?b=c"},
            ]}, {"title": "Two", "show": [
                {"kind": "code", "file": "a  b.rs"}, {"kind": "code", "file": long},
            ]}],
        });
        let file = |name: &str, content: &str| File {
            name: name.into(),
            content: content.into(),
        };
        let files = [file("t.csv", "a"), file("p.svg", "<svg/>")];
        let change = |path: &str| FileChange {
            path: path.into(),
            was: None,
            kind: ChangeKind::Unchanged,
            added: 0,
            removed: 0,
            cut: None,
            parts: vec![],
        };
        let changes = ["src/a.rs", "a  b.rs", &long].map(change);
        let tidy = |raw: &Value| {
            let draft = read_draft(&raw.to_string()).expect("reads");
            let checked = check(&draft, &files, &changes).expect("is taken");
            assert_eq!(checked.files.len(), 2);
            json!({"title": checked.title, "stops": checked.stops})
        };
        let once = tidy(&raw);
        assert_eq!(tidy(&once), once);
        let first = &once["stops"][0]["show"][0];
        assert_eq!(
            *first,
            json!({"kind": "table", "name": "Times", "from": "Run at 14:47", "versions": [
                {"name": "Before", "text": "a", "points": {"A": "1"}},
                {"name": "Version 2", "file": "t.csv", "points": {"A": "x\ny"}},
            ]})
        );
    }

    /// Nobody can put right what is kept. So whatever somebody writes, the tidy form of it is the tidy form of itself.
    #[test]
    fn whatever_is_taken_reads_the_same_again_however_odd_it_is() {
        let odd = [
            " a ",
            "a  b",
            "\ta\n\nb ",
            "a\u{1}b",
            "\u{85}a\u{2028}b",
            "\u{202e}a",
            "\u{a0}a\u{a0}",
            "\u{feff}a",
            "./ a",
            "a /.",
            "a/ b/ c",
            " ./a//b/",
            "./ ..",
            "..a",
            "\"a\\",
            "(A)",
            "1",
            "Version 1",
            "\0",
        ];
        let mut taken = 0;
        for one in odd {
            // The file is there under every name that the payload may mean.
            let names = [one, one.trim(), one.trim_start_matches("./"), "b/ c", "a/b"];
            let content = |name: &str| File {
                name: name.into(),
                content: "<svg/>".into(),
            };
            let files = names.map(content);
            let change = |name: &str| FileChange {
                path: name.into(),
                was: None,
                kind: ChangeKind::Unchanged,
                added: 0,
                removed: 0,
                cut: None,
                parts: vec![],
            };
            let changes = names.map(change);
            let text = json!({"kind": " Text ", "name": one, "from": one, "points": {one: one, "A": one},
                "versions": [{"text": one}, {"name": one, "text": [one, one], "points": {"(A)": one}}]});
            for thing in [
                text,
                json!({"kind": "text", "file": one}),
                json!({"kind": "code", "file": one, "lines": one}),
                json!({"kind": "pictures", "steps": [{"file": one, "text": one}]}),
                json!({"kind": "chart", "draw": one, "text": one}),
                json!({"kind": "link", "url": format!("{one}https://example.com/{one}")}),
            ] {
                let raw = json!({"title": one, "stops": [{"title": one, "words": [one, one], "show": [thing]}]});
                let tidy = |raw: &Value| {
                    let draft = read_draft(&raw.to_string()).expect("reads");
                    let checked = check(&draft, &files, &changes)?;
                    Ok::<_, hopper_domain::Refusal>(
                        json!({"title": checked.title, "stops": checked.stops}),
                    )
                };
                if let Ok(once) = tidy(&raw) {
                    taken += 1;
                    assert_eq!(tidy(&once).as_ref(), Ok(&once), "{raw}");
                }
            }
        }
        assert!(taken > odd.len(), "only {taken} were taken");
    }

    #[test]
    fn what_is_no_payload_is_refused_with_its_line() {
        for (raw, said) in [
            ("{\n\"title\": }", "no JSON at line 2"),
            ("{\"title\": \"a\"", "ends too early"),
            ("{\"stops\": \"secret\"}", "are lists"),
            (
                "{\"stops\": [{\"show\": [{\"text\": {\"a\": 1}}]}]}",
                "everything else is text",
            ),
        ] {
            let refusal = read_draft(raw).expect_err(raw).message;
            assert!(refusal.contains(said), "{refusal}");
            assert!(!refusal.contains("secret"), "{refusal}");
        }
    }
}
