//! Routines: what the person wants a foreman to look at on certain days at a certain time, without being asked again.
//!
//! What a clock on the wall shows somewhere is not known here. The caller passes in how far a zone is ahead of UTC at
//! a given time, and everything else about days and times is a rule of this module.

use crate::text::{filled, one_line};
use crate::tickets::words;
use crate::{Caller, Refusal};
use std::fmt;

pub const MAX_NAME: usize = 60;
pub const MAX_WORDS: usize = 4000;

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

words!(Weekday {
    Monday = "monday",
    Tuesday = "tuesday",
    Wednesday = "wednesday",
    Thursday = "thursday",
    Friday = "friday",
    Saturday = "saturday",
    Sunday = "sunday",
});

/// The days of the week on which a routine is due, and at least one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "Vec<Weekday>", into = "Vec<Weekday>")
)]
pub struct Days(u8);

impl Days {
    /// As a number with a bit for each day, Monday being the lowest.
    pub fn bits(self) -> u8 {
        self.0
    }

    pub fn from_bits(bits: u8) -> Option<Self> {
        (1..1 << Weekday::ALL.len())
            .contains(&bits)
            .then_some(Self(bits))
    }

    fn has(self, day: Weekday) -> bool {
        self.0 & (1 << day as u8) != 0
    }
}

impl TryFrom<Vec<Weekday>> for Days {
    type Error = Refusal;

    fn try_from(days: Vec<Weekday>) -> Result<Self, Refusal> {
        let bits = days.iter().fold(0, |bits, day| bits | 1 << *day as u8);
        Self::from_bits(bits)
            .ok_or_else(|| Refusal::invalid("a routine needs at least one day of the week"))
    }
}

impl From<Days> for Vec<Weekday> {
    fn from(days: Days) -> Self {
        let all = Weekday::ALL.iter().copied();
        all.filter(|day| days.has(*day)).collect()
    }
}

/// A time of day as a clock on the wall shows it, such as `08:00`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String", into = "String")
)]
pub struct TimeOfDay(u16);

impl TimeOfDay {
    /// The minutes since midnight.
    pub fn minutes(self) -> u16 {
        self.0
    }

    pub fn from_minutes(minutes: u16) -> Option<Self> {
        (i64::from(minutes) * MINUTE < DAY).then_some(Self(minutes))
    }

    pub fn parse(raw: &str) -> Result<Self, Refusal> {
        let number = |raw: &str, below: u16| {
            let is_plain = matches!(raw.len(), 1 | 2) && raw.bytes().all(|b| b.is_ascii_digit());
            let number = raw.parse::<u16>().ok().filter(|_| is_plain)?;
            (number < below).then_some(number)
        };
        raw.split_once(':')
            .filter(|(_, minutes)| minutes.len() == 2)
            .and_then(|(hours, minutes)| Some(number(hours, 24)? * 60 + number(minutes, 60)?))
            .map(Self)
            .ok_or_else(|| Refusal::invalid("a time of day is written as 08:00 or 17:30"))
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = Refusal;

    fn try_from(raw: String) -> Result<Self, Refusal> {
        Self::parse(&raw)
    }
}

impl From<TimeOfDay> for String {
    fn from(time: TimeOfDay) -> Self {
        time.to_string()
    }
}

/// What is known of the world's time zones. They change by law and not by rule, so the machine's side knows them.
pub trait Zones {
    /// The name of the zone that this machine is in, when it says so.
    fn own(&self) -> Option<String>;
    /// The name of a zone as it is usually written, such as `Europe/Berlin`.
    fn find(&self, name: &str) -> Option<String>;
    /// How far the clocks of a zone are ahead of UTC at a time, in milliseconds.
    fn offset(&self, name: &str, at: i64) -> Option<i64>;
}

/// The zone that a routine keeps: the one that was named, or else this machine's.
pub fn zone(named: Option<&str>, zones: &dyn Zones) -> Result<String, Refusal> {
    match named {
        Some(name) => zones.find(name.trim()).ok_or_else(|| {
            Refusal::invalid("there is no such time zone: name one such as Europe/Berlin")
        }),
        None => zones.own().ok_or_else(|| {
            Refusal::invalid(
                "this machine does not say which time zone it is in: name one such as Europe/Berlin",
            )
        }),
    }
}

/// The first time after `after` at which a routine is due. `offset` says how far its zone is ahead of UTC at a time.
///
/// A time that the clocks leave out that day is due as much later as they are moved, and one that they show twice is due
/// the first time. So each day has it once.
pub fn next_due(days: Days, time: TimeOfDay, after: i64, offset: impl Fn(i64) -> i64) -> i64 {
    let mut day = (after + offset(after)).div_euclid(DAY);
    loop {
        let at = instant(day * DAY + i64::from(time.0) * MINUTE, &offset);
        if days.has(weekday(day)) && at > after {
            return at;
        }
        day += 1;
    }
}

/// When the clocks of a zone show `shown`, which is a date and time written as if it were UTC.
fn instant(shown: i64, offset: impl Fn(i64) -> i64) -> i64 {
    // No zone is a day away from UTC, so these lie on both sides of a change that is near.
    let [before, after] = [shown - DAY, shown + DAY].map(&offset);
    let fits = |ahead: &i64| offset(shown - ahead) == *ahead;
    let ahead = [before, after].into_iter().find(fits);
    shown - ahead.unwrap_or(before)
}

/// The weekday of a day, counted from the first of 1970, a Thursday.
fn weekday(day: i64) -> Weekday {
    let index = usize::try_from((day + 3).rem_euclid(7)).expect("less than seven");
    Weekday::ALL[index]
}

/// The weekday and the time that the clocks of a zone show.
pub fn shown(at: i64, offset: i64) -> (Weekday, TimeOfDay) {
    let local = at + offset;
    let minutes = local.rem_euclid(DAY) / MINUTE;
    let time = TimeOfDay(u16::try_from(minutes).expect("a day has 1440 minutes"));
    (weekday(local.div_euclid(DAY)), time)
}

/// How the foreman of a worksite is when a routine is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForemanIs {
    /// There is none: the person closed the last one, or never started one.
    Absent,
    /// The person stopped it.
    Stopped,
    /// Its program does not run, and nobody wanted that.
    Ended,
    /// It is in a turn, starts, waits at a dialog, or cannot be seen.
    Busy,
    /// Its turn is over.
    Free,
}

/// What to do with a routine that is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueNow {
    HandOver,
    /// Start the foreman first.
    StartAndHandOver,
    /// Look again later. It stays due, and is handed over once however long that takes.
    Wait,
    /// Let this time go. The next one counts.
    Pass,
}

/// The person decides whether a foreman runs, so what they stopped or closed is not started for a routine. An archived
/// channel takes no posts, so its routines rest.
pub fn due_now(is_archived: bool, foreman: ForemanIs) -> DueNow {
    if is_archived {
        return DueNow::Pass;
    }
    match foreman {
        ForemanIs::Absent | ForemanIs::Stopped => DueNow::Pass,
        ForemanIs::Ended => DueNow::StartAndHandOver,
        ForemanIs::Busy => DueNow::Wait,
        ForemanIs::Free => DueNow::HandOver,
    }
}

pub fn name(raw: &str) -> Result<String, Refusal> {
    one_line(raw, MAX_NAME, || {
        format!("a routine's name is one line of 1 to {MAX_NAME} characters")
    })
}

/// What the foreman is to do, in the person's words.
pub fn words(raw: &str) -> Result<String, Refusal> {
    filled(raw, MAX_WORDS, || {
        format!("a routine needs words of 1 to {MAX_WORDS} characters: what to look at")
    })
}

/// A foreman sets one up on the person's word, which its tools say. An operator has its ticket.
pub fn may_change(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human | Caller::Foreman { .. } => Ok(()),
        Caller::Operator { .. } => Err(Refusal::forbidden(
            "routines are the Foreman's: write in your ticket what should be looked at",
        )),
    }
}

/// What a foreman is told when a routine is due.
pub fn told(name: &str, words: &str, channel: &str) -> String {
    format!(
        "A routine that the person set up is due: {name}. What they want done, in their words:\n\n{words}\n\nDo it now. \
         If there is something that they should know, post it in #{channel}. If there is not, post nothing: they do not \
         want to hear that all is well."
    )
}

#[cfg(test)]
#[path = "routines_tests.rs"]
mod tests;
