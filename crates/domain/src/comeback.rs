//! Whether and when a Foreman is started again whose program ended although nobody asked for that (decision 141).

/// How the program of an agent ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramEnd {
    /// With this exit code. What starts an engine passes on a signal as one too, such as 143.
    Exited(i32),
    Killed,
    /// Its terminal is gone, and nobody saw how.
    Lost,
    /// It did not get as far as running.
    NotStarted,
}

impl ProgramEnd {
    /// Whether somebody quit it at its terminal. An engine can end with 130 when Ctrl-C is pressed once more while it
    /// leaves, and nothing but an interrupt gives that.
    pub fn is_quit(self) -> bool {
        matches!(self, Self::Exited(0 | 130))
    }

    /// The word that the store keeps.
    pub fn word(self) -> String {
        match self {
            Self::Exited(code) => code.to_string(),
            Self::Killed => "killed".to_owned(),
            Self::Lost => "lost".to_owned(),
            Self::NotStarted => "not started".to_owned(),
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "killed" => Some(Self::Killed),
            "lost" => Some(Self::Lost),
            "not started" => Some(Self::NotStarted),
            code => code.parse().ok().map(Self::Exited),
        }
    }
}

/// How often a Foreman was started again since it last stayed up, and what of that is still open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Comeback {
    pub tries: u32,
    /// Its program ended, and no session of it has called since.
    pub is_away: bool,
    /// When the next try is due. Nothing while one is under way or it runs.
    pub due_at: Option<i64>,
}

const SECOND: i64 = 1000;
const MINUTE: i64 = 60 * SECOND;

/// The pauses before the first try, the second and so on. The last one is for all that follow.
const PAUSES: [i64; 6] = [0, 5 * SECOND, 15 * SECOND, MINUTE, 2 * MINUTE, 5 * MINUTE];

/// Who ran for this long stayed up, so the pauses begin anew. Longer than the longest pause.
const STAYED_UP: i64 = 10 * MINUTE;

/// What becomes of a Foreman whose program ended now. `ran_for` is how long it had run, and `before` how it stood until
/// then. `None` when it stays down: somebody quit it, or its first start failed, which whoever asked for it can see.
pub fn after(
    ending: ProgramEnd,
    ran_for: Option<i64>,
    before: Option<Comeback>,
    now: i64,
) -> Option<Comeback> {
    let before = before.unwrap_or_default();
    if ending.is_quit() || (ending == ProgramEnd::NotStarted && !before.is_away) {
        return None;
    }
    let stayed_up = ran_for.is_some_and(|time| time >= STAYED_UP);
    let tries = if stayed_up { 0 } else { before.tries };
    let at = usize::try_from(tries).unwrap_or(usize::MAX);
    let pause = PAUSES[at.min(PAUSES.len() - 1)];
    Some(Comeback {
        tries,
        is_away: true,
        due_at: Some(now + pause),
    })
}

/// What a Foreman is told once it is back. `ago` is how long before that its program ended.
pub fn told(ending: ProgramEnd, ago: i64) -> String {
    let how = match ending {
        ProgramEnd::Exited(code) => {
            format!("Your program ended {} with exit code {code}", since(ago))
        }
        ProgramEnd::Killed => format!("Your program was killed {}", since(ago)),
        ProgramEnd::Lost | ProgramEnd::NotStarted => {
            format!("Your terminal was lost {}", since(ago))
        }
    };
    format!(
        "{how}. Neither the person nor Hopper did that, and Hopper started you again. A turn that was under way was \
         cut off, so check what it had done before you go on. Your Operators may have ended too: look with list_jobs, \
         and start each one that ended and has work left with reopen_job. Leave those that the person stopped."
    )
}

fn since(ago: i64) -> String {
    let (n, unit) = match ago.max(0) {
        ago if ago < MINUTE => (ago / SECOND, "second"),
        ago if ago < 60 * MINUTE => (ago / MINUTE, "minute"),
        ago => (ago / (60 * MINUTE), "hour"),
    };
    let s = if n == 1 { "" } else { "s" };
    format!("{n} {unit}{s} ago")
}

/// What a person reads of a Foreman while such a start is under way.
pub fn starting_line(tries: u32) -> String {
    format!("Its program ended, and Hopper starts it again. This is try {tries}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nobody_asked_for_is_undone_and_what_somebody_did_is_not() {
        let first =
            |ending| after(ending, Some(5), None, 100).map(|next| (next.tries, next.due_at));
        for ending in [
            ProgramEnd::Exited(1),
            ProgramEnd::Exited(129),
            ProgramEnd::Exited(143),
            ProgramEnd::Exited(137),
            ProgramEnd::Killed,
            ProgramEnd::Lost,
        ] {
            assert_eq!(first(ending), Some((0, Some(100))), "{ending:?}");
        }
        for quit in [0, 130] {
            assert_eq!(first(ProgramEnd::Exited(quit)), None, "{quit}");
        }
        assert_eq!(first(ProgramEnd::NotStarted), None);
    }

    #[test]
    fn a_start_that_fails_is_tried_again_only_for_one_that_had_run() {
        let before = |is_away| Comeback {
            tries: 2,
            is_away,
            due_at: None,
        };
        let next = |is_away| after(ProgramEnd::NotStarted, None, Some(before(is_away)), 100);
        assert_eq!(
            next(true).and_then(|next| next.due_at),
            Some(100 + 15 * SECOND)
        );
        assert_eq!(next(false), None);
    }

    /// Ends after `ran_for` each time, and answers with the pauses.
    fn pauses(ran_for: i64, times: usize) -> Vec<i64> {
        let mut stands = None;
        let all = (0..times).map(|_| {
            let mut next =
                after(ProgramEnd::Killed, Some(ran_for), stands, 0).expect("never gives up");
            let pause = next.due_at.take().expect("a time");
            next.tries += 1;
            stands = Some(next);
            pause / SECOND
        });
        all.collect()
    }

    #[test]
    fn the_pauses_grow_to_five_minutes_without_an_end_and_begin_anew() {
        let soon = pauses(STAYED_UP - 1, 1000);
        assert_eq!(soon[..7], [0, 5, 15, 60, 120, 300, 300]);
        assert!(soon.is_sorted() && soon[999] == 300);
        assert_eq!(pauses(STAYED_UP, 3), [0, 0, 0]);
    }

    #[test]
    fn it_is_told_when_and_how() {
        for ending in [
            ProgramEnd::Exited(143),
            ProgramEnd::Killed,
            ProgramEnd::Lost,
            ProgramEnd::NotStarted,
        ] {
            assert_eq!(ProgramEnd::parse(&ending.word()), Some(ending));
        }
        for (ago, expected) in [
            (-5, "0 seconds ago"),
            (1999, "1 second ago"),
            (110 * MINUTE, "1 hour ago"),
            (2 * MINUTE, "2 minutes ago"),
        ] {
            assert_eq!(since(ago), expected);
        }
        let said = told(ProgramEnd::Exited(143), 2000);
        assert!(said.starts_with("Your program ended 2 seconds ago with exit code 143. Neither"));
        assert!(said.contains("list_jobs") && said.contains("reopen_job"));
        assert!(told(ProgramEnd::Killed, 0).starts_with("Your program was killed 0 seconds ago"));
        assert!(told(ProgramEnd::Lost, 0).starts_with("Your terminal was lost"));
    }
}
