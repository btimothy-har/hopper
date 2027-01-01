use crate::{Refusal, text::breaks_a_line};
use std::fmt;

/// Refuses what an inactive worksite does not take: whatever would start an agent or cost a model run.
pub fn check_active(is_inactive: bool) -> Result<(), Refusal> {
    if is_inactive {
        return Err(Refusal::conflict(
            "that worksite is here and inactive: make it active in Settings, under Worksites",
        ));
    }
    Ok(())
}

/// The folder that a floor, its tickets and its scratchpad belong to: a normalised absolute path, compared byte for
/// byte. The rules never touch the disk with it. It does not say which machine the folder is on: two machines with the
/// same path would look like one worksite. That is fine while everything runs on one, and nothing tells them apart yet.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String", into = "String")
)]
pub struct WorksiteKey(String);

impl WorksiteKey {
    pub fn parse(raw: &str) -> Result<Self, Refusal> {
        let refuse = |why: &str| Err(Refusal::invalid(format!("a worksite {why}")));
        if raw.chars().any(breaks_a_line) {
            return refuse("must not contain control characters or line breaks");
        }
        if raw.trim().is_empty() {
            return refuse("must be non-empty");
        }
        if raw.trim() != raw {
            return refuse("must not have leading or trailing whitespace");
        }
        if !raw.starts_with('/') {
            return refuse("must be an absolute path");
        }
        if raw.ends_with('/') {
            return refuse("must not end with '/'");
        }
        for segment in raw[1..].split('/') {
            match segment {
                "" | "." | ".." => {
                    return refuse("must be a normalised path without '//', '.' or '..' segments");
                }
                ".git" => return refuse("must not point inside or end in a git folder"),
                _ => {}
            }
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The folder's own name, for display when no floor gives the worksite a label.
    pub fn folder_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }
}

impl fmt::Display for WorksiteKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for WorksiteKey {
    type Error = Refusal;

    fn try_from(raw: String) -> Result<Self, Refusal> {
        Self::parse(&raw)
    }
}

impl From<WorksiteKey> for String {
    fn from(worksite: WorksiteKey) -> String {
        worksite.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normalised_absolute_folders() {
        for (raw, name) in [
            ("/work/repo", "repo"),
            ("/work/app/packages/web", "web"),
            ("/work/my.project", "my.project"),
            ("/work/site.git", "site.git"),
            ("/work/with space", "with space"),
        ] {
            let worksite = WorksiteKey::parse(raw).expect(raw);
            assert_eq!(worksite.as_str(), raw);
            assert_eq!(worksite.folder_name(), name);
        }
    }

    #[test]
    fn rejects_every_other_shape() {
        for (raw, why) in [
            ("", "non-empty"),
            ("   ", "non-empty"),
            (" /work/repo", "leading or trailing whitespace"),
            ("/work/repo ", "leading or trailing whitespace"),
            ("/work/repo\n", "line breaks"),
            ("/work/\0repo", "control characters"),
            ("/work/\trepo", "control characters"),
            ("folder:/work/notes", "absolute path"),
            ("repo-a", "absolute path"),
            ("./repo", "absolute path"),
            ("/work/repo/", "must not end with '/'"),
            ("/", "must not end with '/'"),
            ("/work//repo", "normalised"),
            ("/work/./repo", "normalised"),
            ("/work/../repo", "normalised"),
            ("/work/repo/.git", "git folder"),
            ("/work/repo/.git/modules/sub", "git folder"),
        ] {
            let refusal = WorksiteKey::parse(raw).expect_err(raw);
            assert!(
                refusal.message.contains(why),
                "{raw:?}: expected {why:?} in {:?}",
                refusal.message
            );
        }
    }

    #[test]
    fn unicode_line_breaks_are_refused() {
        // With one of these a worksite would print as two lines.
        for raw in [
            "/work/re\u{2028}po",
            "/work/re\u{2029}po",
            "/work/re\u{85}po",
        ] {
            assert!(WorksiteKey::parse(raw).is_err(), "raw={raw:?}");
        }
    }
}
