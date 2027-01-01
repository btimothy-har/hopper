use crate::{Refusal, printable_line, text::breaks_a_line};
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

/// The working copy of an open job, as the machine finds it when its worksite is to have another folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenCopy<'a> {
    pub job: &'a str,
    /// Where it was made.
    pub is_there: bool,
    /// Of the repository that the new folder is in.
    pub comes_along: bool,
}

/// Whether a worksite may go to another folder. What is in that folder is the person's choice. Only the unfinished
/// work of an open job holds the worksite where it is.
pub fn check_new_folder(open: &[OpenCopy<'_>]) -> Result<(), Refusal> {
    let names = |which: &dyn Fn(&OpenCopy<'_>) -> bool| {
        let named = open.iter().filter(|copy| which(copy)).map(|copy| copy.job);
        named.collect::<Vec<_>>().join(", ")
    };
    let gone = names(&|copy| !copy.is_there);
    if !gone.is_empty() {
        return Err(Refusal::conflict(format!(
            "the working copies of these Jobs are not where they were: {gone}. Put them back, or close the Jobs first"
        )));
    }
    let left = names(&|copy| !copy.comes_along);
    if !left.is_empty() {
        return Err(Refusal::conflict(format!(
            "these Jobs have unfinished work in working copies that do not belong to a repository in that folder: \
             {left}. Close them first"
        )));
    }
    Ok(())
}

/// Why nothing starts in a worksite whose folder is not there. Nobody can tell a folder that was moved from one on a
/// disk that is not connected.
pub fn no_folder(worksite: &WorksiteKey) -> String {
    format!(
        "The folder of this worksite, {}, is not there. If it is on a disk, connect the disk. If the repository was \
         moved or renamed, change the folder in the settings, under Worksites",
        printable_line(worksite.as_str())
    )
}

/// What an agent that is open reads when its worksite has another folder. `left` is the checkout of a foreman that
/// stays with another repository.
pub fn told_new_folder(old: &WorksiteKey, new: &WorksiteKey, left: Option<&str>) -> String {
    let (old, new) = (printable_line(old.as_str()), printable_line(new.as_str()));
    let yours = match left {
        None => "Your own checkout is where it was, if you have one.".to_owned(),
        Some(path) => format!(
            "Your checkout at {} is not of the repository there. It is left as it is: bring over what you still need \
             from it.",
            printable_line(path)
        ),
    };
    format!(
        "The person changed the folder of this worksite. It is {new} now, and was {old}: wherever you read the old \
         path, the new one is meant. {yours}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_new_folder_has_to_be() {
        let copy = |job, is_there, comes_along| OpenCopy {
            job,
            is_there,
            comes_along,
        };
        let along = copy("avocet", true, true);
        let left = copy("bittern", true, false);
        let gone = copy("curlew", false, false);
        // The jobs that a refusal names.
        for (open, named) in [
            (&[][..], None),
            (&[along], None),
            (&[along, left], Some("folder: bittern. Close")),
            (&[left, left], Some("folder: bittern, bittern. Close")),
            (&[along, gone], Some("were: curlew. Put")),
            (&[left, gone], Some("were: curlew. Put")),
        ] {
            let refused = check_new_folder(open).err().map(|it| it.message);
            assert_eq!(refused.is_some(), named.is_some(), "{open:?}");
            if let (Some(said), Some(named)) = (refused, named) {
                assert!(said.contains(named), "{said}");
            }
        }
    }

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
