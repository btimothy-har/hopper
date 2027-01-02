//! What every agent can look up when it needs it, and the brief of a subagent that argues against a plan. They name no
//! engine. What an engine needs said in its own words is in that engine's folder: how to work a browser, and the head
//! of the subagent. references/engines.md has more.

pub const WRITING_TESTS: &[u8] = include_bytes!("../skills/writing-tests/SKILL.md");
pub const PULL_REQUEST: &[u8] = include_bytes!("../skills/pull-request/SKILL.md");
pub const PUBLISHING: &[u8] = include_bytes!("../skills/publishing/SKILL.md");
pub const WALKTHROUGH: &[u8] = include_bytes!("../skills/walkthrough/SKILL.md");
pub const OUTBOX: &[u8] = include_bytes!("../skills/outbox/SKILL.md");
pub const MERGING: &[u8] = include_bytes!("../skills/merging/SKILL.md");
pub const BROWSER_CHECKS: &[u8] = include_bytes!("../skills/browser-checks/SKILL.md");
/// What sends a text of the outbox. They lie beside its skill.
pub const GITHUB_REVIEW: &str = include_str!("../skills/outbox/github-review.sh");
pub const GITHUB_COMMENT: &str = include_str!("../skills/outbox/github-comment.sh");
pub const GITHUB_RELEASE: &str = include_str!("../skills/outbox/github-release.sh");
/// The same by the names that the skill has for them. The server finds them here, since an agent does not always learn
/// where its skills are.
pub const OUTBOX_SCRIPTS: [(&str, &str); 3] = [
    ("github-review.sh", GITHUB_REVIEW),
    ("github-comment.sh", GITHUB_COMMENT),
    ("github-release.sh", GITHUB_RELEASE),
];
/// What the subagent is told. The recipe puts its engine's head before it.
pub const DEVILS_ADVOCATE: &str = include_str!("../subagents/devils-advocate.md");

/// The skills as files, each in the folder of the role that it is for: `every` has what all agents get, and `foreman`
/// what a Foreman gets besides. The engine's own `$driving` is beside the skill that sends to it.
#[macro_export]
macro_rules! skill_files {
    (every: $every:literal, foreman: $foreman:literal, driving: $driving:expr) => {
        [
            $crate::File {
                path: concat!($every, "/skills/writing-tests/SKILL.md"),
                contents: $crate::skills::WRITING_TESTS,
            },
            $crate::File {
                path: concat!($every, "/skills/pull-request/SKILL.md"),
                contents: $crate::skills::PULL_REQUEST,
            },
            $crate::File {
                path: concat!($every, "/skills/publishing/SKILL.md"),
                contents: $crate::skills::PUBLISHING,
            },
            $crate::File {
                path: concat!($every, "/skills/walkthrough/SKILL.md"),
                contents: $crate::skills::WALKTHROUGH,
            },
            $crate::File {
                path: concat!($every, "/skills/outbox/SKILL.md"),
                contents: $crate::skills::OUTBOX,
            },
            $crate::File {
                path: concat!($every, "/skills/outbox/github-review.sh"),
                contents: $crate::skills::GITHUB_REVIEW.as_bytes(),
            },
            $crate::File {
                path: concat!($every, "/skills/outbox/github-comment.sh"),
                contents: $crate::skills::GITHUB_COMMENT.as_bytes(),
            },
            $crate::File {
                path: concat!($every, "/skills/outbox/github-release.sh"),
                contents: $crate::skills::GITHUB_RELEASE.as_bytes(),
            },
            $crate::File {
                path: concat!($every, "/skills/browser-checks/SKILL.md"),
                contents: $crate::skills::BROWSER_CHECKS,
            },
            $crate::File {
                path: concat!($every, "/skills/browser-checks/driving.md"),
                contents: $driving,
            },
            $crate::File {
                path: concat!($foreman, "/skills/merging/SKILL.md"),
                contents: $crate::skills::MERGING,
            },
        ]
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use hopper_domain::outbox;
    use hopper_domain::walkthroughs::{ChangeKind, FileChange, Part, Shown, check, told};

    /// An engine passes over a head that it cannot read, and the agent then has no word of what the skill is for.
    #[test]
    fn every_skill_says_its_name_and_when_to_use_it() {
        for (name, contents) in [
            ("writing-tests", WRITING_TESTS),
            ("pull-request", PULL_REQUEST),
            ("publishing", PUBLISHING),
            ("walkthrough", WALKTHROUGH),
            ("outbox", OUTBOX),
            ("merging", MERGING),
            ("browser-checks", BROWSER_CHECKS),
        ] {
            let text = std::str::from_utf8(contents).expect("words");
            let head = text.strip_prefix("---\n").expect("a head");
            let (head, _) = head.split_once("\n---\n").expect("the end of the head");
            let about = head.strip_prefix(&format!("name: {name}\ndescription: "));
            let about: String =
                serde_json::from_str(about.expect("its name first")).expect("one text in quotes");
            assert!(about.contains("Use "), "{name}: {about}");
        }
    }

    /// Only a Foreman merges.
    #[test]
    fn merging_is_the_one_skill_for_a_foreman_only() {
        let files = skill_files!(every: "every", foreman: "foreman", driving: b"");
        let of = |role: &str| -> Vec<&str> {
            let paths = files.iter().filter_map(|file| {
                let path = file.path.strip_prefix(role)?.strip_prefix("/skills/")?;
                path.strip_suffix("/SKILL.md")
            });
            paths.collect()
        };
        assert_eq!(of("foreman"), ["merging"]);
        let every = [
            "writing-tests",
            "pull-request",
            "publishing",
            "walkthrough",
            "outbox",
            "browser-checks",
        ];
        assert_eq!(of("every"), every);
    }

    /// What the rules make of a text, whatever its lines say.
    fn filed(draft: &mut outbox::Draft) -> outbox::Content {
        let name = draft.script_name().expect("a script");
        let script = OUTBOX_SCRIPTS.iter().find(|(one, _)| *one == name);
        draft.add_script(script.expect("one of ours").1);
        let found = |one: outbox::Wanted| {
            Ok(outbox::Found {
                commit: one.change.to.as_str().repeat(6)[..40].to_owned(),
                code: (one.first..=one.last).map(|n| format!("+{n}")).collect(),
            })
        };
        let wanted = draft.wanted().expect("its lines are clear");
        let found: Vec<_> = wanted.into_iter().map(found).collect();
        outbox::check(draft, &found).expect("it is taken")
    }

    #[test]
    fn the_examples_of_a_text_for_the_outbox_are_taken() {
        let text = std::str::from_utf8(OUTBOX).expect("words");
        let examples: Vec<&str> = text
            .split("```json\n")
            .skip(1)
            .map(|rest| rest.split_once("```").expect("its end").0)
            .collect();
        let [whole, answer] = examples.as_slice() else {
            panic!("not two: {examples:?}");
        };
        let mut draft = hopper_protocol::read_outbox_draft(whole).expect("a payload");
        let content = filed(&mut draft);
        let sentence = "Tomas asked you to review how reminders are sent, and this asks him for one change before he \
                        merges.";
        assert_eq!(outbox::purpose(&content.context), sentence);
        assert!(text.contains(&format!("\"{sentence}\" A list shows")));
        assert!(
            content
                .command
                .starts_with("pull=repos/reed/reminders/pulls/63 event=COMMENT\n# Sends")
        );
        assert!(content.last_line);

        // The other is a remark, in a text that says nothing else.
        let mut all: serde_json::Value = serde_json::from_str(whole).expect("JSON");
        all["text"] = serde_json::Value::Null;
        all["remarks"] = serde_json::from_str(&format!("[{answer}]")).expect("JSON");
        let mut draft = hopper_protocol::read_outbox_draft(&all.to_string()).expect("a payload");
        let content = filed(&mut draft);
        let answers = content.remarks[0]
            .answers
            .as_ref()
            .expect("what it answers");
        assert_eq!(answers.who, "Nora Lind");
    }

    #[test]
    fn the_skill_names_the_scripts_that_there_are() {
        let text = std::str::from_utf8(OUTBOX).expect("words");
        let rows = text
            .lines()
            .filter(|line| line.starts_with("| ") && line.contains(".sh` |"));
        let named: Vec<&str> = rows.filter_map(|row| row.split('`').nth(1)).collect();
        assert_eq!(named, OUTBOX_SCRIPTS.map(|(name, _)| name));
        for (name, script) in OUTBOX_SCRIPTS {
            // The line that goes before it has to fit too.
            assert!(script.chars().count() + 500 < outbox::MAX_COMMAND, "{name}");
        }
    }

    /// Agents write what the example shows, so it has to be one that fits as it stands.
    #[test]
    fn the_example_of_a_walkthrough_is_one() {
        let text = std::str::from_utf8(WALKTHROUGH).expect("words");
        let (_, rest) = text.split_once("```json\n").expect("the example");
        let (example, _) = rest.split_once("```").expect("its end");
        let draft = hopper_protocol::read_draft(example).expect("a payload");
        let mut lines = vec![" # a line".to_owned(); 31];
        lines[15] = "+    key = sha256(picture)".into();
        let change = FileChange {
            path: "src/thumbs.py".into(),
            was: None,
            kind: ChangeKind::Changed,
            added: 1,
            removed: 0,
            cut: None,
            parts: vec![Part {
                now: 1,
                before: 1,
                lines,
            }],
        };
        let changes = [change];
        let checked = check(&draft, &[], &changes).expect("it is taken");
        assert_eq!(told(&checked, &[], &changes), Vec::<String>::new());

        // So has the one that names a change.
        let (_, rest) = rest.split_once("```json\n").expect("another example");
        let (example, _) = rest.split_once("```").expect("its end");
        let draft = hopper_protocol::read_draft(example).expect("a payload");
        check(&draft, &[], &changes).expect("it is taken");
        let named = draft.change().expect("it is taken").expect("a change");
        assert_eq!(named.to.as_str(), "7113638");
        assert!(!named.pulls.is_empty());

        // The kinds that it lists are the ones there are.
        let kinds = text.lines().filter_map(|line| line.strip_prefix("| `"));
        let kinds = kinds.filter_map(|line| line.split_once("` |"));
        let listed: Vec<&str> = kinds
            .map(|(kind, _)| kind)
            .filter(|k| *k != "kind")
            .collect();
        assert_eq!(listed, Shown::KINDS);
        assert!(!text.contains(" note"), "a comment is no note");
    }
}
