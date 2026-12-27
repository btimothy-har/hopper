//! The summary of a channel for the person who comes back to it: what it is about, what waits on them, what happened
//! and what holds. What a foreman reads in place of older posts is another one, in [`crate::summaries`].

use crate::text::breaks_a_line;
use crate::{Caller, Refusal};

/// A channel with fewer posts is read faster than a summary of it.
pub const STARTS_AT: usize = 15;
/// How long nobody has posted when one is written, in milliseconds.
pub const QUIET_MS: i64 = 3 * 60 * 1000;
/// How long a channel is left alone after a run that failed.
pub const REST_MS: i64 = 10 * 60 * 1000;
/// How often a run is asked for the same newest post before it is given up. The next post starts anew.
pub const MOST_TRIES: u32 = 2;
/// How long the posts are that one run reads, at most, in characters. A channel with a long past takes several.
const MOST_AT_ONCE: usize = 60_000;
/// What stands around a post, such as who wrote it and when.
const AROUND: usize = 200;

/// How many characters a line has at most.
pub const MAX_LINE: usize = 120;
pub const MAX_RECAP: usize = 6;
pub const MAX_DECIDED: usize = 12;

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

/// How many posts one run reads. `posts` has the characters of each one that is in no summary yet, oldest first.
pub fn to_read(posts: &[usize]) -> usize {
    let mut room = MOST_AT_ONCE;
    let fits = posts.iter().take_while(|chars| {
        let left = room.checked_sub(*chars + AROUND);
        room = left.unwrap_or(0);
        left.is_some()
    });
    fits.count().max(1).min(posts.len())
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

/// One line of a summary.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Point {
    pub text: String,
    /// The one post that it rests on. In `waiting` that is the post that asked.
    pub post: i64,
}

/// What a summary says.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Parts {
    /// One sentence on what the channel is about now.
    pub context: String,
    /// What waits on the person, oldest first. It has no limit, since a cut would hide something that waits.
    pub waiting: Vec<Point>,
    /// What happened in the newest stretch, oldest first.
    pub recap: Vec<Point>,
    /// What was decided and still holds, newest first.
    pub decided: Vec<Point>,
}

/// Takes what a run wrote, and puts each part in its order. `is_in_it` says whether a post is one that the summary can
/// rest on. One fault throws all of it away: without the point that has it, something that waits could go unseen.
/// The error says why, and repeats nothing that was written.
pub fn checked(parts: Parts, is_in_it: impl Fn(i64) -> bool) -> Result<Parts, String> {
    let Parts {
        context,
        mut waiting,
        mut recap,
        mut decided,
    } = parts;
    let context = line("context", &context)?;
    for (part, points, most) in [
        ("waiting", &mut waiting, usize::MAX),
        ("recap", &mut recap, MAX_RECAP),
        ("decided", &mut decided, MAX_DECIDED),
    ] {
        if points.len() > most {
            let count = points.len();
            return Err(format!(
                "\"{part}\" has {count} points, and may have {most}"
            ));
        }
        for point in points.iter_mut() {
            point.text = line(part, &point.text)?;
            if !is_in_it(point.post) {
                let post = point.post;
                return Err(format!(
                    "\"{part}\" names post {post}, which it cannot rest on"
                ));
            }
        }
        points.sort_by_key(|point| point.post);
    }
    decided.reverse();
    Ok(Parts {
        context,
        waiting,
        recap,
        decided,
    })
}

fn line(part: &str, raw: &str) -> Result<String, String> {
    let text = raw.trim();
    let chars = text.chars().count();
    if chars == 0 {
        Err(format!("\"{part}\" has an empty line"))
    } else if chars > MAX_LINE {
        Err(format!(
            "\"{part}\" has a line of {chars} characters, and one may have {MAX_LINE}"
        ))
    } else if text.chars().any(breaks_a_line) {
        Err(format!("\"{part}\" has a line that is broken"))
    } else {
        Ok(text.to_owned())
    }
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
    fn one_run_reads_the_oldest_posts_that_fit() {
        for (case, posts, read) in [
            ("nothing", vec![], 0),
            ("all of a few", vec![800; 5], 5),
            (
                "60,000 characters with what is around them",
                vec![800; 61],
                60,
            ),
            ("one that is longer than that", vec![70_000, 10], 1),
        ] {
            assert_eq!(to_read(&posts), read, "{case}");
        }
    }

    fn points(posts: &[i64]) -> Vec<Point> {
        let point = |post: &i64| Point {
            text: format!("about {post}"),
            post: *post,
        };
        posts.iter().map(point).collect()
    }

    /// The channel has the posts 1 to 20.
    fn check(parts: Parts) -> Result<Parts, String> {
        checked(parts, |post| (1..=20).contains(&post))
    }

    fn good() -> Parts {
        Parts {
            context: "Tea.".into(),
            waiting: points(&[1]),
            recap: points(&[1]),
            decided: points(&[1]),
        }
    }

    #[test]
    fn what_waits_and_what_happened_stand_oldest_first_and_what_holds_newest_first() {
        let taken = check(Parts {
            context: " Tea. ".into(),
            waiting: points(&[7, 3]),
            recap: points(&[12, 9, 20]),
            decided: points(&[5, 18, 6]),
        });
        let sorted = Parts {
            context: "Tea.".into(),
            waiting: points(&[3, 7]),
            recap: points(&[9, 12, 20]),
            decided: points(&[18, 6, 5]),
        };
        assert_eq!(taken, Ok(sorted));
    }

    #[test]
    fn a_summary_at_every_limit_is_taken_and_so_is_one_with_no_points() {
        let longest = Parts {
            context: "é".repeat(120),
            waiting: vec![
                Point {
                    text: "é".repeat(120),
                    post: 20
                };
                40
            ],
            recap: points(&[1, 2, 3, 4, 5, 6]),
            decided: points(&[12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1]),
        };
        let bare = Parts {
            waiting: vec![],
            recap: vec![],
            decided: vec![],
            ..good()
        };
        for parts in [longest, bare] {
            assert_eq!(check(parts.clone()), Ok(parts));
        }
    }

    #[test]
    fn one_fault_throws_a_whole_summary_away() {
        let says = |text: &str| {
            let text = text.to_owned();
            vec![Point { text, post: 1 }]
        };
        let long = "é".repeat(121);
        type Spoil<'a> = Box<dyn Fn(&mut Parts) + 'a>;
        let cases: Vec<(&str, Spoil<'_>)> = vec![
            (
                "\"context\" has an empty",
                Box::new(|p| p.context = " ".into()),
            ),
            (
                "\"context\" has a line of 121",
                Box::new(|p| p.context = long.clone()),
            ),
            (
                "\"context\" has a line that is broken",
                Box::new(|p| p.context = "a\nb".into()),
            ),
            (
                "\"waiting\" has an empty",
                Box::new(|p| p.waiting = says("")),
            ),
            (
                "\"waiting\" has a line of 121",
                Box::new(|p| p.waiting = says(&long)),
            ),
            (
                "\"recap\" has a line that is broken",
                Box::new(|p| p.recap = says("a\u{2028}b")),
            ),
            ("\"recap\" has 7", Box::new(|p| p.recap = points(&[1; 7]))),
            (
                "\"decided\" has 13",
                Box::new(|p| p.decided = points(&[1; 13])),
            ),
            (
                "\"waiting\" names post 21",
                Box::new(|p| p.waiting = points(&[1, 21])),
            ),
            (
                "\"recap\" names post 0",
                Box::new(|p| p.recap = points(&[0])),
            ),
            (
                "\"decided\" names post 21",
                Box::new(|p| p.decided = points(&[21])),
            ),
        ];
        for (why, spoil) in cases {
            let mut parts = good();
            spoil(&mut parts);
            let refused = check(parts).expect_err(why);
            assert!(refused.starts_with(why), "{refused}");
        }
    }
}
