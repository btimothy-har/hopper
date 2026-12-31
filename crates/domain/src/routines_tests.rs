use super::*;
use Weekday::*;

const HOUR: i64 = 60 * MINUTE;

/// Monday, 4 January 2027, 00:00 UTC.
const MONDAY: i64 = 1_799_020_800_000;
/// Sunday, 28 March 2027, 01:00 UTC. In Berlin the clocks go from 02:00 to 03:00.
const FORWARD: i64 = 1_806_195_600_000;
/// Sunday, 31 October 2027, 01:00 UTC. There they go from 03:00 back to 02:00.
const BACK: i64 = 1_824_944_400_000;

fn berlin(at: i64) -> i64 {
    if (FORWARD..BACK).contains(&at) {
        2 * HOUR
    } else {
        HOUR
    }
}

fn days(days: &[Weekday]) -> Days {
    Days::try_from(days.to_vec()).expect("days")
}

fn time(raw: &str) -> TimeOfDay {
    TimeOfDay::parse(raw).expect(raw)
}

/// Every time at which it is due from `from` to `to`.
fn all(on: &[Weekday], at: &str, from: i64, to: i64) -> Vec<i64> {
    let next = |after: &i64| Some(next_due(days(on), time(at), *after, berlin));
    let due = std::iter::successors(next(&from), next);
    due.take_while(|at| *at <= to).collect()
}

#[test]
fn a_routine_is_due_on_its_days_at_its_time() {
    let eight = MONDAY + 7 * HOUR;
    let week = all(
        &[Monday, Wednesday, Sunday],
        "08:00",
        MONDAY,
        MONDAY + 7 * DAY,
    );
    assert_eq!(week, [eight, eight + 2 * DAY, eight + 6 * DAY]);
    assert_eq!(
        all(Weekday::ALL, "08:00", MONDAY, MONDAY + 7 * DAY).len(),
        7
    );
    // The same moment does not count twice, and one before it does.
    let next = |after| next_due(days(&[Monday]), time("08:00"), after, berlin);
    assert_eq!(next(eight - 1), eight);
    assert_eq!(next(eight), eight + 7 * DAY);
}

#[test]
fn the_day_is_the_one_of_the_zone_and_not_of_utc() {
    // Half past midnight on Monday in Berlin is still Sunday in UTC.
    let due = next_due(days(&[Monday]), time("00:30"), MONDAY - DAY, berlin);
    assert_eq!(due, MONDAY - 30 * MINUTE);
    // And eight in the evening on Sunday in Honolulu is Monday there.
    let honolulu = |_| -10 * HOUR;
    let due = next_due(days(&[Sunday]), time("20:00"), MONDAY - DAY, honolulu);
    assert_eq!(due, MONDAY + 6 * HOUR);
}

#[test]
fn a_time_keeps_its_place_on_the_clock_when_the_clocks_change() {
    for change in [FORWARD, BACK] {
        let around = all(Weekday::ALL, "08:00", change - 2 * DAY, change + 2 * DAY);
        assert_eq!(around.len(), 4);
        for at in around {
            assert_eq!(shown(at, berlin(at)).1, time("08:00"));
        }
    }
}

#[test]
fn a_time_that_the_clocks_leave_out_is_due_once_and_later() {
    let around = all(
        Weekday::ALL,
        "02:30",
        FORWARD - 26 * HOUR,
        FORWARD + 26 * HOUR,
    );
    let clocks: Vec<String> = around
        .iter()
        .map(|at| shown(*at, berlin(*at)).1.to_string())
        .collect();
    assert_eq!(clocks, ["02:30", "03:30", "02:30"]);
}

#[test]
fn a_time_that_the_clocks_show_twice_is_due_the_first_time_only() {
    let around = all(Weekday::ALL, "02:30", BACK - 26 * HOUR, BACK + 26 * HOUR);
    assert_eq!(around.len(), 3);
    assert_eq!(around[1], BACK - 30 * MINUTE);
}

#[test]
fn after_missed_times_the_next_one_lies_ahead() {
    for missed in [1, 40] {
        let now = MONDAY + missed * DAY + 9 * HOUR;
        let next = next_due(days(Weekday::ALL), time("08:00"), now, berlin);
        assert_eq!(next, MONDAY + (missed + 1) * DAY + 7 * HOUR);
    }
}

#[test]
fn what_is_done_with_a_due_routine_depends_on_the_foreman_and_the_channel() {
    for (foreman, expected) in [
        (ForemanIs::Absent, DueNow::Pass),
        (ForemanIs::Stopped, DueNow::Pass),
        (ForemanIs::Ended, DueNow::StartAndHandOver),
        (ForemanIs::Busy, DueNow::Wait),
        (ForemanIs::Free, DueNow::HandOver),
    ] {
        assert_eq!(due_now(false, foreman), expected, "{foreman:?}");
        assert_eq!(due_now(true, foreman), DueNow::Pass, "{foreman:?}");
    }
}

#[test]
fn days_and_times_are_read_back_as_they_were_written() {
    assert_eq!(Vec::from(days(&[Sunday, Monday, Sunday])), [Monday, Sunday]);
    assert!(Days::try_from(vec![]).is_err());
    assert_eq!(Days::from_bits(0), None);
    assert_eq!(Days::from_bits(128), None);
    assert_eq!(Days::from_bits(127), Some(days(Weekday::ALL)));
    for (raw, minutes) in [("08:00", 480), ("8:05", 485), ("00:00", 0), ("23:59", 1439)] {
        assert_eq!(time(raw).minutes(), minutes);
        assert_eq!(TimeOfDay::from_minutes(minutes), Some(time(raw)));
    }
    assert_eq!(TimeOfDay::from_minutes(1440), None);
    for raw in [
        "", "8", "24:00", "08:60", "08:0", "+8:00", "008:00", "08:00:00", "8am",
    ] {
        assert!(TimeOfDay::parse(raw).is_err(), "{raw:?}");
    }
}

#[test]
fn a_foreman_is_told_whose_words_they_are_and_where_to_post() {
    let told = told("morning look", "Look at the board.", "mornings");
    for part in [
        "A routine that the person set up is due: morning look.",
        "\n\nLook at the board.\n\n",
        "If there is something that they should know, post it in #mornings.",
        "If there is not, post nothing",
    ] {
        assert!(told.contains(part), "{told}");
    }
}
