//! Which change a walkthrough shows: the work of its maker, or commits that it names.

use super::draft::{MAX_URL, Words, address, line};
use crate::Refusal;

const MAX_NAME: usize = 200;
const MAX_PULLS: usize = 20;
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
    pub pulls: Option<Words>,
    pub from: Option<Words>,
    pub to: Option<Words>,
}

/// A change that an agent names. Whether its commits are there, git knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedChange {
    pub name: String,
    /// The addresses of its pull requests.
    pub pulls: Vec<String>,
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
        /// The addresses of its pull requests, as far as its maker gave them.
        #[cfg_attr(feature = "serde", serde(default))]
        pulls: Vec<String>,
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
        Ok(NamedChange {
            name,
            pulls: pulls(self.pulls.as_ref())?,
            from: self
                .from
                .as_ref()
                .map(|from| id(from, "from"))
                .transpose()?,
            to: id(to, "to")?,
        })
    }
}

/// The addresses, each once.
fn pulls(raw: Option<&Words>) -> Result<Vec<String>, Refusal> {
    let all = match raw {
        None => &[],
        Some(Words::Many(all)) => &all[..],
        // One may come without a list around it.
        Some(one) => std::slice::from_ref(one),
    };
    if all.len() > MAX_PULLS {
        return Err(Refusal::invalid(format!(
            "`pulls` in `change` has at most {MAX_PULLS} addresses: show fewer pull requests in one walkthrough"
        )));
    }
    let mut found = Vec::new();
    for one in all {
        let one = address(one).ok_or_else(|| {
            Refusal::invalid(format!(
                "`pulls` in `change` is a list of whole addresses that begin with http:// or https://, with at most \
                 {MAX_URL} characters each. Leave it out when there are none"
            ))
        })?;
        if !found.contains(&one) {
            found.push(one);
        }
    }
    Ok(found)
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
                pulls: addresses,
                from,
                to,
            } => {
                let again = name(Some(&Words::One(called.clone())));
                let all = addresses.iter().cloned().map(Words::One).collect();
                pulls(Some(&Words::Many(all))).is_ok_and(|again| again == *addresses)
                    && again.is_ok_and(|again| again == *called)
                    && from.as_ref().is_none_or(is_full)
                    && is_full(to)
            }
        }
    }
}
