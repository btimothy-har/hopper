//! What the time of a check went on, from the calls that its record has.
//!
//! An engine may run calls at the same time, so lengths are never simply added up. A call without an answer has no
//! length: an engine that is stopped may still write one down for the call that it cut off, and may leave out another.

use super::runs::minutes;
use crate::printable_line;
use std::cmp::Reverse;

/// How many rows of the longest calls there are at most.
const MOST: usize = 10;
/// How much of a command is shown.
const LONGEST_ABOUT: usize = 120;

/// How much of a call is shown in a sentence.
const LONGEST_NAMED: usize = 80;
/// How many calls stand beside a look.
const MOST_NAMED: usize = 3;
const MINUTE: i64 = 60_000;

/// One call of a tool, as the record has it. Times are milliseconds since the epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub tool: String,
    /// What tells it from others of its tool, such as the command. May be long.
    pub about: String,
    /// `about` is a command. Without that, only the tool says what kind of call it was.
    pub is_command: bool,
    pub ran: Ran,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ran {
    Took {
        from: i64,
        to: i64,
    },
    /// The record has no answer to it.
    Unanswered {
        from: Option<i64>,
    },
    /// It was answered, and the engine did not say when.
    NotKept,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Account {
    /// How many calls there were.
    pub calls: usize,
    /// Those that were answered, the longest time first.
    pub longest: Vec<Row>,
    /// The time of each tool, the longest first.
    pub tools: Vec<ToolTime>,
    /// Those that the record has no answer to, the earliest first.
    pub unanswered: Vec<Unanswered>,
    /// Some calls ran at the same time, so the times of single ones can add up to more than the check took.
    pub overlaps: bool,
}

/// Every answered call of one tool about the same thing, as it was written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Row {
    pub tool: String,
    /// As far as it is shown.
    pub about: String,
    pub is_command: bool,
    pub calls: usize,
    /// Time in which two of them ran counts once. None when the engine did not say when any of them ran.
    pub ms: Option<i64>,
    /// A call of another row ran in some of that time.
    pub beside_others: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ToolTime {
    pub tool: String,
    pub calls: usize,
    /// Time in which two of them ran counts once. None when the engine did not say when any of them ran.
    pub ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Unanswered {
    pub tool: String,
    pub about: String,
    pub is_command: bool,
    /// How long before the end of the check it began, if the engine said when.
    pub before_end_ms: Option<i64>,
}

type Span = (i64, i64);

/// Calls that belong together, and when they ran.
struct Group<'a> {
    tool: &'a str,
    about: &'a str,
    calls: usize,
    spans: Vec<Span>,
}

impl Group<'_> {
    fn time(&self) -> Option<i64> {
        (!self.spans.is_empty()).then(|| covered(&self.spans))
    }
}

/// The group of calls of `tool` about `about`, which is there afterwards.
fn group<'g, 'a>(
    groups: &'g mut Vec<Group<'a>>,
    tool: &'a str,
    about: &'a str,
) -> &'g mut Group<'a> {
    let same = |group: &Group<'_>| (group.tool, group.about) == (tool, about);
    let at = groups.iter().position(same).unwrap_or_else(|| {
        groups.push(Group {
            tool,
            about,
            calls: 0,
            spans: Vec::new(),
        });
        groups.len() - 1
    });
    &mut groups[at]
}

/// The part of a call that lies within a check that ended at `ended_at`. A check that is stopped ends at once, while its
/// checker may work on and write that down too.
fn within(call: &Call, ended_at: i64) -> Option<Call> {
    let ran = match call.ran {
        Ran::Took { from, .. } | Ran::Unanswered { from: Some(from) } if from > ended_at => {
            return None;
        }
        Ran::Took { from, to } => Ran::Took {
            from,
            to: to.min(ended_at),
        },
        ran => ran,
    };
    Some(Call {
        ran,
        ..call.clone()
    })
}

/// `ended_at` is when the check ended. What came after that is left out.
pub fn account(calls: &[Call], ended_at: i64) -> Account {
    let calls: Vec<Call> = calls
        .iter()
        .filter_map(|call| within(call, ended_at))
        .collect();
    let (mut rows, mut tools) = (Vec::new(), Vec::new());
    let mut unanswered = Vec::new();
    for call in &calls {
        let span = match call.ran {
            Ran::Took { from, to } => Some((from, to.max(from))),
            Ran::NotKept => None,
            Ran::Unanswered { from } => {
                unanswered.push(Unanswered {
                    tool: call.tool.clone(),
                    about: shortened(&call.about),
                    is_command: call.is_command,
                    before_end_ms: from.map(|from| ended_at - from),
                });
                continue;
            }
        };
        // The same as it was written, and not only as far as it is shown.
        for group in [
            group(&mut rows, &call.tool, &call.about),
            group(&mut tools, &call.tool, ""),
        ] {
            group.calls += 1;
            group.spans.extend(span);
        }
    }
    let same = |one: &Call, other: &Call| (&one.tool, &one.about) == (&other.tool, &other.about);
    let mut overlaps = false;
    // Calls that ran beside one of another row.
    let mut beside: Vec<&Call> = Vec::new();
    for (at, one) in calls.iter().enumerate() {
        for other in calls[at + 1..].iter().filter(|other| together(one, other)) {
            overlaps = true;
            if !same(one, other) {
                beside.extend([one, other]);
            }
        }
    }
    let mut longest: Vec<Row> = rows
        .iter()
        .map(|row| Row {
            tool: row.tool.to_owned(),
            about: shortened(row.about),
            is_command: calls.iter().any(|call| {
                call.is_command
                    && (call.tool.as_str(), call.about.as_str()) == (row.tool, row.about)
            }),
            calls: row.calls,
            ms: row.time(),
            beside_others: beside.iter().any(|call| {
                let answered = !matches!(call.ran, Ran::Unanswered { .. });
                answered && (call.tool.as_str(), call.about.as_str()) == (row.tool, row.about)
            }),
        })
        .collect();
    let mut tools: Vec<ToolTime> = tools
        .iter()
        .map(|group| ToolTime {
            tool: group.tool.to_owned(),
            calls: group.calls,
            ms: group.time(),
        })
        .collect();
    longest.sort_by_key(|row| Reverse(row.ms));
    tools.sort_by_key(|tool| Reverse(tool.ms));
    longest.truncate(MOST);
    Account {
        calls: calls.len(),
        longest,
        tools,
        unanswered,
        overlaps,
    }
}

impl Account {
    /// What a foreman reads after how long a check ran that gave no result, which was `ran`. Empty when nothing took a
    /// minute.
    pub(super) fn sentences(&self, ran: i64) -> String {
        let mut said = String::new();
        if let Some((row, ms)) = self.long(ran).next() {
            let beside = if row.beside_others {
                ", partly at the same time as other calls"
            } else {
                ""
            };
            said += &format!(
                "{} of those minutes went on `{}`{}{beside}. ",
                ms / MINUTE,
                named(&row.tool, &row.about, row.is_command),
                times(row.calls)
            );
        }
        // The one that began first.
        let began = |call: &Unanswered| Some((call.before_end_ms?.min(ran), named_open(call)));
        let open = self.unanswered.iter().filter_map(began);
        if let Some((before, call)) = open
            .filter(|(before, _)| *before >= MINUTE)
            .reduce(|first, next| if next.0 > first.0 { next } else { first })
        {
            said += &format!(
                "The record has no answer to `{call}`, which began {} before the end. ",
                minutes(before)
            );
        }
        said
    }

    /// The rows that took a minute or more of a check that ran for `ran`, and how much of it.
    fn long(&self, ran: i64) -> impl Iterator<Item = (&Row, i64)> {
        let rows = self.longest.iter();
        rows.filter_map(move |row| Some((row, row.ms?.min(ran))))
            .filter(|(_, ms)| *ms >= MINUTE)
    }

    /// The longest calls of a check that ran for `ran`, each in a few words, without those under a minute.
    pub fn longest_calls(&self, ran: i64) -> Vec<String> {
        let words = |(row, ms): (&Row, i64)| {
            let call = named(&row.tool, &row.about, row.is_command);
            format!("{}: {call}{}", minutes(ms), times(row.calls))
        };
        self.long(ran).take(MOST_NAMED).map(words).collect()
    }
}

fn times(calls: usize) -> String {
    match calls {
        1 => String::new(),
        n => format!(", run {n} times"),
    }
}

fn named_open(call: &Unanswered) -> String {
    named(&call.tool, &call.about, call.is_command)
}

/// A call as it stands between backticks in Hopper's own words. What an agent wrote cannot end them, so its own become
/// plain quotes.
fn named(tool: &str, about: &str, is_command: bool) -> String {
    let whole = if is_command {
        about.to_owned()
    } else {
        format!("{tool} {about}")
    };
    cut(
        &printable_line(whole.trim()).replace('`', "'"),
        LONGEST_NAMED,
    )
}

/// Whether two calls are known to have run at the same time. One without an answer ran at least when it began, and an
/// engine that begins several at once may write the same time for each.
fn together(one: &Call, other: &Call) -> bool {
    let known = |call: &Call| match call.ran {
        Ran::Took { from, to } => Some((from, to.max(from), to <= from)),
        Ran::Unanswered { from } => from.map(|from| (from, from, false)),
        Ran::NotKept => None,
    };
    let (Some((from, to, over)), Some((began, ended, done))) = (known(one), known(other)) else {
        return false;
    };
    // One that was over at once may have been followed by the other in the same millisecond.
    (from < ended && began < to) || (from == began && !over && !done)
}

/// How much time is in at least one of them.
fn covered<'a>(spans: impl IntoIterator<Item = &'a Span>) -> i64 {
    let mut spans: Vec<Span> = spans.into_iter().copied().collect();
    spans.sort_unstable();
    let mut sum = 0;
    let mut until = i64::MIN;
    for (from, to) in spans {
        let from = from.max(until);
        sum += (to - from).max(0);
        until = until.max(to);
    }
    sum
}

/// The first line that says anything, with a sign when that is not all.
fn shortened(about: &str) -> String {
    let about = about.trim();
    let line = about.lines().next().unwrap_or("").trim_end();
    let shown = cut(line, LONGEST_ABOUT);
    let sign = if shown == line && line.len() < about.len() {
        "…"
    } else {
        ""
    };
    printable_line(&shown) + sign
}

/// At most `most` characters of a line, with a sign when that is not all.
fn cut(line: &str, most: usize) -> String {
    match line.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(tool: &str, about: &str, ran: Ran) -> Call {
        Call {
            tool: tool.into(),
            about: about.into(),
            is_command: tool == "shell",
            ran,
        }
    }

    fn took(tool: &str, about: &str, from: i64, to: i64) -> Call {
        call(tool, about, Ran::Took { from, to })
    }

    fn rows(account: &Account) -> Vec<(&str, usize, i64)> {
        let rows = account.longest.iter();
        rows.map(|row| (row.about.as_str(), row.calls, row.ms.unwrap_or(-1)))
            .collect()
    }

    #[test]
    fn what_the_time_went_on_is_grouped_with_the_longest_first() {
        let calls = [
            took("read", "a.rs", 0, 5),
            took("shell", "cargo test", 5, 105),
            took("shell", "ls", 105, 106),
            took("shell", "cargo test", 200, 250),
        ];
        let account = account(&calls, 300);
        assert_eq!(account.calls, 4);
        assert_eq!(
            rows(&account),
            [("cargo test", 2, 150), ("a.rs", 1, 5), ("ls", 1, 1)]
        );
        let tools = account.tools.iter();
        let tools: Vec<_> = tools
            .map(|t| (t.tool.as_str(), t.calls, t.ms.unwrap_or(-1)))
            .collect();
        assert_eq!(tools, [("shell", 3, 151), ("read", 1, 5)]);
        assert!(!account.overlaps && account.unanswered.is_empty());
    }

    #[test]
    fn what_the_time_went_on_counts_time_once_when_calls_ran_together() {
        // One inside another, one that begins before the last ends, and one of another tool beside them.
        let calls = [
            took("shell", "test", 0, 100),
            took("shell", "test", 20, 30),
            took("shell", "lint", 90, 120),
            took("read", "a.rs", 95, 99),
        ];
        let account = account(&calls, 200);
        assert_eq!(
            rows(&account),
            [("test", 2, 100), ("lint", 1, 30), ("a.rs", 1, 4)]
        );
        assert_eq!(account.tools[0].ms, Some(120));
        let beside: Vec<_> = account.longest.iter().map(|r| r.beside_others).collect();
        assert_eq!(beside, [true, true, true]);
        assert!(account.overlaps);

        // The same command twice at once: nothing else ran beside it.
        let alone = super::account(&calls[..2], 200);
        assert!(alone.overlaps && !alone.longest[0].beside_others);
    }

    #[test]
    fn what_the_time_went_on_says_every_overlap_that_is_known() {
        let left = |from| Ran::Unanswered { from };
        let long = Ran::Took { from: 10, to: 100 };
        let cases = [
            (Ran::Took { from: 20, to: 80 }, true),
            // Several calls of one message have the same start.
            (Ran::Took { from: 10, to: 20 }, true),
            (left(Some(10)), true),
            (left(Some(99)), true),
            (Ran::Took { from: 50, to: 50 }, true),
            // One after the other, also within a millisecond.
            (Ran::Took { from: 100, to: 120 }, false),
            (Ran::Took { from: 10, to: 10 }, false),
            (left(Some(100)), false),
            // It may have ended before the other began.
            (left(Some(5)), false),
            (left(None), false),
            (Ran::NotKept, false),
        ];
        for (ran, overlaps) in cases {
            for (about, beside) in [("ls", overlaps), ("test", false)] {
                let mut calls = [call("shell", "test", long), call("shell", about, ran)];
                for _ in 0..2 {
                    let account = account(&calls, 200);
                    assert_eq!(account.overlaps, overlaps, "{about}: {ran:?}");
                    let found = account.longest[0].beside_others;
                    assert_eq!(found, beside, "{about}: {ran:?}");
                    calls.reverse();
                }
            }
        }
        let both = [Some(7), Some(7)].map(|from| call("shell", "ls", left(from)));
        assert!(account(&both, 200).overlaps);
        let apart = [Some(7), Some(8)].map(|from| call("shell", "ls", left(from)));
        assert!(!account(&apart, 200).overlaps);
    }

    #[test]
    fn what_the_time_went_on_takes_only_the_same_command_for_the_same() {
        let long = "x".repeat(LONGEST_ABOUT);
        let calls = [
            took("shell", &format!("{long} a"), 0, 10),
            took("shell", &format!("{long} b"), 10, 30),
            took("shell", "test\n--one", 30, 33),
            took("shell", "test\n--two", 40, 42),
            took("shell", "test", 50, 51),
        ];
        let account = account(&calls, 100);
        let cut = format!("{long}…");
        assert_eq!(
            rows(&account),
            [
                (cut.as_str(), 1, 20),
                (cut.as_str(), 1, 10),
                ("test…", 1, 3),
                ("test…", 1, 2),
                ("test", 1, 1),
            ]
        );
    }

    #[test]
    fn what_the_time_went_on_gives_no_length_to_a_call_without_an_answer() {
        let calls = [
            took("shell", "test", 0, 10),
            call("shell", "test", Ran::Unanswered { from: Some(40) }),
            call("shell", "lint", Ran::Unanswered { from: None }),
            call("shell", "test", Ran::NotKept),
            call("shell", "ls", Ran::NotKept),
        ];
        let account = account(&calls, 100);
        assert_eq!(account.calls, 5);
        // Nobody knows how long the second one took.
        assert_eq!(rows(&account), [("test", 2, 10), ("ls", 1, -1)]);
        assert_eq!(account.longest[1].ms, None);
        assert_eq!((account.tools[0].calls, account.tools[0].ms), (3, Some(10)));
        let left = account.unanswered.iter();
        let left: Vec<_> = left.map(|u| (u.about.as_str(), u.before_end_ms)).collect();
        assert_eq!(left, [("test", Some(60)), ("lint", None)]);
        assert!(!account.overlaps);
    }

    #[test]
    fn what_the_time_went_on_has_ten_rows_and_every_tool_and_open_call() {
        let long = "x".repeat(LONGEST_ABOUT + 1);
        let mut calls: Vec<_> = (0..30)
            .map(|n| took(&format!("tool {n}"), &format!("call {n}"), n, 2 * n))
            .collect();
        calls.extend((0..30).map(|n| {
            let ran = Ran::Unanswered { from: Some(n) };
            call("shell", &n.to_string(), ran)
        }));
        calls.push(took("shell", &format!("\n  {long}\nmore"), 0, 1000));
        // The clock went back.
        calls.push(took("shell", "back", 50, 40));
        let account = account(&calls, 1000);
        assert_eq!(account.calls, 62);
        assert_eq!(account.longest.len(), MOST);
        assert_eq!((account.tools.len(), account.unanswered.len()), (31, 30));
        let cut = format!("{}…", &long[1..]);
        assert_eq!(
            (&account.longest[0].about, account.longest[0].ms),
            (&cut, Some(1000))
        );
        assert_eq!(account.longest[1].about, "call 29");
    }

    const M: i64 = 60_000;

    #[test]
    fn a_sentence_says_what_the_time_went_on() {
        let suite = "cargo test --workspace";
        let mut calls = vec![
            took("shell", suite, 0, 20 * M),
            // Twice at once for five of these minutes.
            took("shell", suite, 15 * M, 26 * M),
            took("shell", suite, 30 * M, 30 * M + 1),
            took("shell", "make lint", 40 * M, 49 * M),
            took("read", "a.rs", 50 * M, 50 * M + 9),
            call(
                "shell",
                "cargo test -p b",
                Ran::Unanswered { from: Some(48 * M) },
            ),
            call(
                "shell",
                "ls",
                Ran::Unanswered {
                    from: Some(60 * M - 1),
                },
            ),
        ];
        let ran = 60 * M;
        // The call without an answer began while the lint ran, and not beside the suite.
        assert_eq!(
            account(&calls, ran).sentences(ran),
            "26 of those minutes went on `cargo test --workspace`, run 3 times. The record has no answer to \
             `cargo test -p b`, which began 12 minutes before the end. "
        );
        assert_eq!(
            account(&calls, ran).longest_calls(ran),
            [
                "26 minutes: cargo test --workspace, run 3 times",
                "9 minutes: make lint"
            ]
        );
        calls.push(took("read", "b.rs", 10 * M, 11 * M));
        let beside = "26 of those minutes went on `cargo test --workspace`, run 3 times, partly at the same time as \
                      other calls. ";
        assert!(account(&calls, ran).sentences(ran).starts_with(beside));

        // Never more than the check ran, whatever the engine's clock says.
        let all = [took("shell", "x", 0, 70 * M)];
        let said = "60 of those minutes went on `x`. ";
        assert_eq!(account(&all, ran).sentences(ran), said);
        // Nothing took a minute.
        let short = [
            took("shell", "x", 0, M - 1),
            call("shell", "y", Ran::Unanswered { from: Some(1) }),
        ];
        let short = account(&short, M);
        assert_eq!(
            (short.sentences(M), short.longest_calls(M).len()),
            (String::new(), 0)
        );
    }

    #[test]
    fn a_sentence_says_what_the_time_went_on_in_words_that_a_command_cannot_leave() {
        let ran = 60 * M;
        let long = "x".repeat(LONGEST_NAMED);
        let cases = [
            (
                "shell",
                "echo `date`\nrm it".to_owned(),
                "echo 'date'…".to_owned(),
            ),
            (
                "shell",
                "a\u{1b}[31m\tb".to_owned(),
                "a\u{fffd}[31m b".to_owned(),
            ),
            ("shell", long.clone(), long.clone()),
            ("shell", format!("{long}y"), format!("{long}…")),
            (
                "read",
                "src/`a`.rs".to_owned(),
                "read src/'a'.rs".to_owned(),
            ),
            ("wait", String::new(), "wait".to_owned()),
        ];
        for (tool, about, named) in cases {
            let one = [took(tool, &about, 0, 2 * M)];
            let said = account(&one, ran).sentences(ran);
            assert_eq!(said, format!("2 of those minutes went on `{named}`. "));
            let one = [call(tool, &about, Ran::Unanswered { from: Some(58 * M) })];
            let said = account(&one, ran).sentences(ran);
            let wanted = format!(
                "The record has no answer to `{named}`, which began 2 minutes before the end. "
            );
            assert_eq!(said, wanted);
        }
    }

    /// A check that is stopped ends at once, while its checker works on and writes that down too.
    #[test]
    fn what_the_time_went_on_ends_with_the_check() {
        let calls = [
            took("shell", "git diff", M, 2 * M),
            took("shell", "make lint", 3 * M, 15 * M),
            took("shell", "cargo test", 15 * M, 41 * M),
            call("shell", "ls", Ran::Unanswered { from: Some(4 * M) }),
            call("shell", "pwd", Ran::Unanswered { from: Some(50 * M) }),
        ];
        let ran = 5 * M;
        let account = account(&calls, ran);
        assert_eq!(account.calls, 3);
        assert_eq!(
            rows(&account),
            [("make lint", 1, 2 * M), ("git diff", 1, M)]
        );
        assert_eq!(
            (account.tools[0].calls, account.tools[0].ms),
            (2, Some(3 * M))
        );
        let left = account.unanswered.iter();
        let left: Vec<_> = left.map(|u| (u.about.as_str(), u.before_end_ms)).collect();
        assert_eq!(left, [("ls", Some(M))]);
        assert_eq!(
            account.longest_calls(ran),
            ["2 minutes: make lint", "1 minute: git diff"]
        );
    }
}
