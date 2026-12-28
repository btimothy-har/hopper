//! The summary of a channel for the person who comes back to it: where it stands now, in a paragraph or two. What a
//! foreman reads in place of older posts is another one, in [`crate::summaries`].

use crate::{Caller, Refusal};

/// A channel with fewer posts is read faster than a summary of it.
pub const STARTS_AT: usize = 15;
/// How long nobody has posted when one is written, in milliseconds.
pub const QUIET_MS: i64 = 3 * 60 * 1000;
/// How long a channel is left alone after a run that failed.
pub const REST_MS: i64 = 10 * 60 * 1000;
/// How often a run is asked for the same newest post before it is given up. The next post starts anew.
pub const MOST_TRIES: u32 = 2;
/// How long the posts are that a run reads, at most, in characters. What is older is not in the summary.
const MOST_READ: usize = 30_000;
/// What stands around a post, such as who wrote it and when.
const AROUND: usize = 200;

/// How many characters a summary has at most. All of it is to fit on a phone.
pub const MAX_TEXT: usize = 600;
pub const MAX_PARAGRAPHS: usize = 2;

/// Runs that failed for one state of a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failed {
    /// The channel's newest post at the time.
    pub newest: i64,
    pub tries: u32,
    pub last_at: i64,
}

impl Failed {
    /// One more run failed at `now`, when `newest` was the newest post.
    pub fn again(before: Option<Self>, newest: i64, now: i64) -> Self {
        let tries = before.filter(|failed| failed.newest == newest);
        Self {
            newest,
            tries: tries.map_or(0, |failed| failed.tries) + 1,
            last_at: now,
        }
    }
}

/// What decides when an open channel gets its next summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channel {
    /// How many posts it has in all.
    pub posts: usize,
    /// The newest one, and when it was written.
    pub newest: i64,
    pub newest_at: i64,
    /// The newest post that is in the last summary.
    pub through: Option<i64>,
    pub failed: Option<Failed>,
}

/// From when on a summary is due. `None` when nothing is until somebody posts.
pub fn due_from(channel: &Channel) -> Option<i64> {
    if channel.posts < STARTS_AT || channel.through >= Some(channel.newest) {
        return None;
    }
    let quiet = channel.newest_at + QUIET_MS;
    match channel.failed.filter(|f| f.newest == channel.newest) {
        Some(failed) if failed.tries >= MOST_TRIES => None,
        Some(failed) => Some(quiet.max(failed.last_at + REST_MS)),
        None => Some(quiet),
    }
}

/// How many of the newest posts a run reads. `posts` has the characters of each one in the channel, newest first.
pub fn to_read(posts: &[usize]) -> usize {
    let mut room = MOST_READ;
    let fits = posts.iter().take_while(|chars| {
        let left = room.checked_sub(*chars + AROUND);
        room = left.unwrap_or(0);
        left.is_some()
    });
    fits.count()
}

/// Nobody else reads it: a foreman has a summary of its own.
pub fn may_read(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Ok(()),
        _ => Err(Refusal::forbidden(
            "only the person reads the summary on top of a channel",
        )),
    }
}

/// Takes what a run wrote: paragraphs of plain prose, with an empty line between two. It is shown as it stands, so the
/// asterisks and backticks of Markdown are left out. The error says why it is no summary, and repeats nothing that was
/// written.
pub fn summary(raw: &str) -> Result<String, String> {
    if raw.lines().any(is_marked) {
        return Err("the summary has a list or a heading".to_owned());
    }
    let raw = raw.replace(['*', '`'], "");
    let mut paragraphs = vec![String::new()];
    for line in raw.lines() {
        let last = paragraphs.last_mut().expect("never empty");
        let mut words = line.split_whitespace().peekable();
        if words.peek().is_none() && !last.is_empty() {
            paragraphs.push(String::new());
            continue;
        }
        for word in words {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    paragraphs.retain(|paragraph| !paragraph.is_empty());
    let text = paragraphs.join("\n\n");
    let (count, chars) = (paragraphs.len(), text.chars().count());
    if count == 0 {
        Err("the summary is empty".to_owned())
    } else if count > MAX_PARAGRAPHS {
        Err(format!(
            "the summary has {count} paragraphs, and may have {MAX_PARAGRAPHS}"
        ))
    } else if chars > MAX_TEXT {
        Err(format!(
            "the summary has {chars} characters, and may have {MAX_TEXT}"
        ))
    } else {
        Ok(text)
    }
}

/// Whether a line is a point of a list or a heading. `#12` begins neither, and nor does `0.4.0`.
fn is_marked(line: &str) -> bool {
    let Some((first, _)) = line.trim_start().split_once(char::is_whitespace) else {
        return false;
    };
    let number = first.strip_suffix(['.', ')']);
    matches!(first, "-" | "*" | "+" | "•" | "–")
        || first.chars().all(|c| c == '#')
        || number.is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: i64 = 60_000;

    /// 15 posts, the newest one at the tenth minute, and no summary yet.
    const DUE: Channel = Channel {
        posts: 15,
        newest: 40,
        newest_at: 10 * MINUTE,
        through: None,
        failed: None,
    };

    #[test]
    fn a_summary_is_due_when_enough_posts_with_something_new_have_been_quiet_for_three_minutes() {
        let after = |through| Channel {
            through: Some(through),
            ..DUE
        };
        for (case, channel, from) in [
            ("a first one", DUE, Some(13 * MINUTE)),
            ("a short channel", Channel { posts: 14, ..DUE }, None),
            ("something new", after(39), Some(13 * MINUTE)),
            ("nothing new", after(40), None),
        ] {
            assert_eq!(due_from(&channel), from, "{case}");
        }
    }

    #[test]
    fn a_run_that_failed_is_asked_once_more_and_then_not_until_somebody_posts() {
        let once = Failed::again(None, 40, 13 * MINUTE);
        let twice = Failed::again(Some(once), 40, 23 * MINUTE);
        let anew = Failed::again(Some(twice), 41, 30 * MINUTE);
        let due = |newest, failed| {
            due_from(&Channel {
                newest,
                failed: Some(failed),
                ..DUE
            })
        };
        assert_eq!(due(40, once), Some(23 * MINUTE));
        assert_eq!(due(40, twice), None);
        assert_eq!(due(41, twice), Some(13 * MINUTE));
        assert_eq!(due(41, anew), Some(40 * MINUTE));
    }

    #[test]
    fn a_run_reads_the_newest_posts_that_fit() {
        for (case, posts, read) in [
            ("nothing", vec![], 0),
            ("all of a few", vec![800; 5], 5),
            (
                "30,000 characters with what is around them",
                vec![800; 31],
                30,
            ),
            // One behind it would fit, but then the run would not know that something is missing between.
            (
                "none behind one that does not",
                vec![8000, 8000, 8000, 8000, 1],
                3,
            ),
        ] {
            assert_eq!(to_read(&posts), read, "{case}");
        }
    }

    #[test]
    fn a_summary_is_one_or_two_paragraphs_of_plain_prose() {
        let longest = "é".repeat(MAX_TEXT);
        for (raw, taken) in [
            (" Tea is out. \n", "Tea is out."),
            (
                "Tea is out.\n \n\nWhich next?",
                "Tea is out.\n\nWhich next?",
            ),
            ("Tea\nis  out.", "Tea is out."),
            (
                "#12 is merged.\n\n0.4.0 is out.",
                "#12 is merged.\n\n0.4.0 is out.",
            ),
            (
                "**Tea** is *out*, see `tea_list.md`.",
                "Tea is out, see tea_list.md.",
            ),
            (&longest, &longest),
        ] {
            assert_eq!(summary(raw).as_deref(), Ok(taken));
        }
    }

    #[test]
    fn what_is_empty_or_too_long_or_has_a_form_of_its_own_is_no_summary() {
        let long = "é".repeat(MAX_TEXT + 1);
        for (raw, why) in [
            (" \n\n", "is empty"),
            ("** `` **", "is empty"),
            (long.as_str(), "601 characters"),
            ("One.\n\nTwo.\n\nThree.", "3 paragraphs"),
            ("Now:\n- tea", "a list or a heading"),
            ("Now:\n  * tea", "a list or a heading"),
            ("1. Tea is out.", "a list or a heading"),
            ("## Now\nTea is out.", "a list or a heading"),
        ] {
            let refused = summary(raw).expect_err(raw);
            assert!(refused.contains(why), "{refused}");
        }
    }
}
