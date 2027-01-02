//! Which change a walkthrough shows: the work of its maker, or commits that it names.

use super::draft::{MAX_URL, Words, address, line};
use crate::Refusal;

const MAX_NAME: usize = 200;
/// The shortest and the longest id that git knows a commit by.
const SHORTEST: usize = 4;
const FULL: [usize; 2] = [40, 64];

/// The id of a commit, short or long, as somebody wrote it. It can be nothing else, such as an option of git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitId(String);

impl CommitId {
    pub fn parse(raw: &str) -> Option<Self> {
        let id = raw.trim().to_ascii_lowercase();
        let fits = (SHORTEST..=FULL[1]).contains(&id.len());
        (fits && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(Self(id))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// `change` as an agent wrote it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct DraftChange {
    pub name: Option<Words>,
    pub link: Option<Words>,
    pub from: Option<Words>,
    pub to: Option<Words>,
}

/// A change that an agent names. Whether its commits are there, git knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedChange {
    pub name: String,
    /// Where it is to be seen, such as the address of its pull request.
    pub link: Option<String>,
    /// What it is compared with. Without it that is the commit before `to`.
    pub from: Option<CommitId>,
    pub to: CommitId,
}

/// What was compared, by the full ids of the commits.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)
)]
pub enum Compared {
    /// The work of its maker as its files were then, which may be in no commit.
    Work {
        /// The commit that the work began from.
        from: String,
    },
    Commits {
        /// What its maker calls it.
        name: String,
        /// Where it is to be seen, if anywhere.
        link: Option<String>,
        /// `None` when it begins with the first commit there is.
        from: Option<String>,
        /// The commit that it ends at, which all code is shown as of. The same as `from` when nothing changed.
        to: String,
    },
}

impl DraftChange {
    pub fn check(&self) -> Result<NamedChange, Refusal> {
        let name = name(self.name.as_ref())?;
        let id = |raw: &Words, which: &str| {
            CommitId::parse(&raw.joined("")).ok_or_else(|| {
                Refusal::invalid(format!(
                    "`{which}` in `change` has to be the id of a commit, {SHORTEST} or more of its digits and letters: \
                     look it up with `git rev-parse`"
                ))
            })
        };
        let to = self.to.as_ref().ok_or_else(|| {
            Refusal::invalid(
                "`change` needs `to`: the id of the commit where the change ends. For your work in progress leave \
                 `change` out",
            )
        })?;
        let link = |raw: &Words| {
            address(raw).ok_or_else(|| {
                Refusal::invalid(format!(
                    "`link` in `change` has to begin with http:// or https://, with at most {MAX_URL} characters. \
                     Leave it out when there is none"
                ))
            })
        };
        Ok(NamedChange {
            name,
            link: self.link.as_ref().map(link).transpose()?,
            from: self
                .from
                .as_ref()
                .map(|from| id(from, "from"))
                .transpose()?,
            to: id(to, "to")?,
        })
    }
}

fn name(raw: Option<&Words>) -> Result<String, Refusal> {
    let name = line(raw, MAX_NAME, "the `name` of `change`")?;
    if name.is_empty() {
        return Err(Refusal::invalid(
            "`change` needs a `name`: what the page calls it, such as \"Pull request 12\"",
        ));
    }
    Ok(name)
}

impl Compared {
    /// Whether it is what the rules make, for one that comes from elsewhere.
    pub fn is_sound(&self) -> bool {
        let is_full = |id: &String| {
            FULL.contains(&id.len()) && CommitId::parse(id).is_some_and(|read| read.0 == *id)
        };
        match self {
            Self::Work { from } => is_full(from),
            Self::Commits {
                name: called,
                link,
                from,
                to,
            } => {
                let again = name(Some(&Words::One(called.clone())));
                let is_address =
                    |link: &String| address(&Words::One(link.clone())).as_ref() == Some(link);
                link.as_ref().is_none_or(is_address)
                    && again.is_ok_and(|again| again == *called)
                    && from.as_ref().is_none_or(is_full)
                    && is_full(to)
            }
        }
    }
}
