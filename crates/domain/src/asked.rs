//! What somebody asked to be done with an agent, and what that leaves open to others until it is done.
//!
//! Stop, Restart and Close first end the agent's program with all that it started, which takes seconds. So a server can
//! die in between, and somebody can come with something else.

use crate::Refusal;
use crate::tickets::words;

words!(
    Wish {
        Stop = "stop",
        Restart = "restart",
        Close = "close",
    }
);

impl Wish {
    /// As the person reads it on the button.
    pub fn name(self) -> &'static str {
        match self {
            Self::Stop => "Stop",
            Self::Restart => "Restart",
            Self::Close => "Close",
        }
    }

    /// For whoever asked for it and for the agent's page, when a try did not succeed.
    pub fn unfinished(self, why: &str) -> String {
        let wish = self.name();
        format!("Its {wish} is not finished, and Hopper tries again every few seconds: {why}")
    }

    /// The refusal of whatever comes while Hopper's own try to finish this one is under way.
    pub fn trying_again(self) -> String {
        let wish = self.name();
        format!(
            "Its {wish} is not finished, and Hopper is trying it again just now, so nothing was changed. Wait, or end \
             the program that survives: Hopper then finishes the {wish} by itself"
        )
    }
}

/// How far something that was asked for has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnderWay {
    pub wish: Wish,
    /// Nothing of the agent runs any more.
    pub has_ended: bool,
}

/// What can come while something is under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door {
    /// Of the person, or a Foreman that closes a job.
    Ask(Wish),
    /// A Foreman starts an operator again whose program ended.
    Reopen,
    /// A post that would start a turn.
    Post,
    /// A new job under a Foreman. It cannot be closed while it has one.
    OpenJob,
}

/// Whether something may come in while something else is under way. What is asked for takes the place of what was asked
/// before. Only a Close goes on once nothing runs any more: the agent's folder may be gone.
pub fn check_door(under_way: Option<UnderWay>, door: Door) -> Result<(), Refusal> {
    let Some(UnderWay { wish, has_ended }) = under_way else {
        return Ok(());
    };
    let why = match (door, wish) {
        (Door::Ask(Wish::Stop | Wish::Restart), Wish::Close) if has_ended => {
            "that agent is being closed, and its folder may be gone already, so this comes too late. Open a new one \
             once it is closed"
        }
        (Door::Ask(_), _) => return Ok(()),
        (Door::Reopen, Wish::Stop) => {
            "the person is stopping that Operator, and Hopper still ends what it had started. Leave it stopped: only \
             they start it again"
        }
        (Door::Reopen, Wish::Restart) => {
            "that Operator is being restarted already: Hopper still ends what it had started, and then it goes on by \
             itself. Write to it in its ticket, and it reads that then"
        }
        (Door::Reopen, Wish::Close) => {
            "that Job is being closed: open a new one for what is left to do"
        }
        (Door::OpenJob, Wish::Close) => {
            "the Foreman of this worksite is being closed: start a new one once it is closed, and open the Job then"
        }
        (Door::OpenJob, _) => return Ok(()),
        (Door::Post, _) => "that agent is being stopped, restarted or closed: the post waits",
    };
    Err(Refusal::conflict(why))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Wish::{Close, Restart, Stop};

    const DOORS: [Door; 6] = [
        Door::Ask(Stop),
        Door::Ask(Restart),
        Door::Ask(Close),
        Door::Reopen,
        Door::Post,
        Door::OpenJob,
    ];

    fn open(under_way: Option<UnderWay>) -> [bool; 6] {
        DOORS.map(|door| check_door(under_way, door).is_ok())
    }

    #[test]
    fn what_may_come_while_something_is_under_way() {
        assert_eq!(open(None), [true; 6]);
        for (wish, has_ended, expected) in [
            // Asked for: stop, restart, close. Then a Foreman's reopen_job, a post, and a new job.
            (Stop, false, [true, true, true, false, false, true]),
            (Restart, false, [true, true, true, false, false, true]),
            (Restart, true, [true, true, true, false, false, true]),
            (Close, false, [true, true, true, false, false, false]),
            (Close, true, [false, false, true, false, false, false]),
        ] {
            let found = open(Some(UnderWay { wish, has_ended }));
            assert_eq!(found, expected, "{wish:?}, ended: {has_ended}");
        }
    }

    #[test]
    fn a_foreman_reads_what_is_under_way() {
        let has_ended = false;
        let said = |wish| {
            let refused = check_door(Some(UnderWay { wish, has_ended }), Door::Reopen);
            refused.expect_err("refused").message
        };
        assert!(said(Stop).contains("only they start it again"));
        assert!(said(Restart).contains("goes on by itself"));
        assert!(said(Close).contains("being closed"));
    }
}
