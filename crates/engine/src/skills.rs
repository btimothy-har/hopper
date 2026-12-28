//! What every agent can look up when it needs it, and the brief of a subagent that argues against a plan. They name no
//! engine. What an engine needs said in its own words is in that engine's folder: how to work a browser, and the head
//! of the subagent. references/engines.md has more.

pub const WRITING_TESTS: &[u8] = include_bytes!("../skills/writing-tests/SKILL.md");
pub const PULL_REQUEST: &[u8] = include_bytes!("../skills/pull-request/SKILL.md");
pub const PUBLISHING: &[u8] = include_bytes!("../skills/publishing/SKILL.md");
pub const MERGING: &[u8] = include_bytes!("../skills/merging/SKILL.md");
pub const BROWSER_CHECKS: &[u8] = include_bytes!("../skills/browser-checks/SKILL.md");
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

    /// An engine passes over a head that it cannot read, and the agent then has no word of what the skill is for.
    #[test]
    fn every_skill_says_its_name_and_when_to_use_it() {
        for (name, contents) in [
            ("writing-tests", WRITING_TESTS),
            ("pull-request", PULL_REQUEST),
            ("publishing", PUBLISHING),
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
            "browser-checks",
        ];
        assert_eq!(of("every"), every);
    }
}
