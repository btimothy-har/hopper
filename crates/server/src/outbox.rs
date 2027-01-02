//! The outbox: reads the lines of code under the remarks of a text from the commits that they name. `sending` sends what
//! the person approved.

pub(crate) mod sending;

pub(crate) mod routes;

use crate::machine::{NoComparison, named_in};
use hopper_domain::Refusal;
use hopper_domain::outbox::{Found, Missing, Wanted, lines_of};
use hopper_domain::walkthroughs::Compared;
use std::collections::BTreeSet;
use std::path::Path;

/// What is there for each remark, in their order, as [`hopper_domain::outbox::check`] takes it. `folder` is any checkout
/// of the repository: its files are not looked at. The remarks of one change need one reading.
///
/// A commit that cannot be compared refuses the whole text. Lines that are not there are `check`'s to refuse.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the filing of a text is to call it")
)]
pub(crate) fn read_lines(
    folder: &Path,
    wanted: &[Wanted],
) -> Result<Vec<Result<Found, Missing>>, NoComparison> {
    let mut found: Vec<Option<Result<Found, Missing>>> = vec![None; wanted.len()];
    for (at, one) in wanted.iter().enumerate() {
        if found[at].is_some() {
            continue;
        }
        let change = &one.change;
        let is_same =
            |other: &Wanted| (&other.change.from, &other.change.to) == (&change.from, &change.to);
        let paths: BTreeSet<String> = wanted
            .iter()
            .filter(|other| is_same(other))
            .map(|other| other.path.clone())
            .collect();
        let read = named_in(folder, change, &paths).map_err(|no| match no {
            NoComparison::Refused(refusal) => {
                let message = format!("remark {}: {}", at + 1, refusal.message);
                NoComparison::Refused(Refusal { message, ..refusal })
            }
            git => git,
        })?;
        let Some(Compared::Commits { to, .. }) = read.shows else {
            return Err(NoComparison::Git("git did not say what it compared".into()));
        };
        for (other, slot) in wanted.iter().zip(&mut found) {
            if is_same(other) {
                *slot = Some(lines_of(&read.files, other).map(|code| Found {
                    commit: to.clone(),
                    code,
                }));
            }
        }
    }
    Ok(found.into_iter().flatten().collect())
}

#[cfg(test)]
#[path = "outbox_tests.rs"]
mod tests;
