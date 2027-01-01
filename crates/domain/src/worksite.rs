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

/// What a folder is to a worksite whose folder is to be changed to it, as far as git can say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kin {
    /// The same repository, moved or not.
    Same,
    /// Another one with the same history. The working copies are not its own.
    Clone,
    /// Another repository.
    Stranger,
    /// Nothing is there to compare it with.
    Unknown,
}

/// An open job, and whether its working copy is where it was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenCopy<'a> {
    pub job: &'a str,
    pub is_there: bool,
}

/// Whether a worksite may go to another folder. `is_sure` is the person's word that it is the right one, which counts
/// only where nobody else can know.
pub fn check_new_folder(kin: Kin, open: &[OpenCopy<'_>], is_sure: bool) -> Result<(), Refusal> {
    check_work_comes_along(kin, open)?;
    if kin == Kin::Unknown && !is_sure {
        return Err(Refusal::conflict(
            "Hopper cannot tell whether this is the same repository: look at the folder again, and say that you are \
             sure",
        ));
    }
    Ok(())
}

/// The same without the question whether the person is sure, for when they are still to be asked.
pub fn check_work_comes_along(kin: Kin, open: &[OpenCopy<'_>]) -> Result<(), Refusal> {
    let names = |which: &dyn Fn(&OpenCopy<'_>) -> bool| {
        let named = open.iter().filter(|copy| which(copy)).map(|copy| copy.job);
        named.collect::<Vec<_>>().join(", ")
    };
    match kin {
        Kin::Stranger => Err(Refusal::conflict(
            "that is another repository: it has no commit in common with the one of this worksite. Add it as a \
             worksite of its own",
        )),
        Kin::Clone | Kin::Unknown if !open.is_empty() => Err(Refusal::conflict(format!(
            "that folder does not know the working copies of the open Jobs: {}. Choose the repository that they were \
             made from, or close them first",
            names(&|_| true)
        ))),
        Kin::Same if open.iter().any(|copy| !copy.is_there) => Err(Refusal::conflict(format!(
            "the working copies of these Jobs are not where they were: {}. Put them back, or close the Jobs first",
            names(&|copy| !copy.is_there)
        ))),
        Kin::Same | Kin::Clone | Kin::Unknown => Ok(()),
    }
}

/// Why nothing starts in a worksite whose folder is not there. Nobody can tell a folder that was moved from one on a disk
/// that is not connected.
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
            "This is another clone, so you have a new checkout in it. Your old one stays at {}: bring over what you \
             still need from it.",
            printable_line(path)
        ),
    };
    format!(
        "The person changed the folder of this worksite. It is {new} now, and was {old}: wherever you read the old path, \
         the new one is meant. {yours}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_new_folder_has_to_be() {
        use Kin::{Clone, Same, Stranger, Unknown};
        let there = OpenCopy {
            job: "avocet",
            is_there: true,
        };
        let gone = OpenCopy {
            job: "bittern",
            is_there: false,
        };
        // Whether it is taken, without the person's word and with it.
        for (kin, open, expected) in [
            (Same, &[][..], [true, true]),
            (Same, &[there], [true, true]),
            (Same, &[there, gone], [false, false]),
            (Clone, &[], [true, true]),
            (Clone, &[there], [false, false]),
            (Stranger, &[], [false, false]),
            (Unknown, &[], [false, true]),
            (Unknown, &[there], [false, false]),
        ] {
            let found = [false, true].map(|sure| check_new_folder(kin, open, sure).is_ok());
            assert_eq!(found, expected, "{kin:?} {open:?}");
        }
        let said = |kin| {
            let refused = check_new_folder(kin, &[there, gone], true);
            refused.expect_err("refused").message
        };
        assert!(said(Clone).contains("avocet, bittern"), "{}", said(Clone));
        assert!(said(Same).contains("were: bittern"), "{}", said(Same));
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
