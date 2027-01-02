//! What may happen to a text. The person decides, the agent that filed it writes it anew, and Hopper sends it.

use super::OutboxNumber;
use super::seen::without_unseen;
use crate::text::at_most;
use crate::tickets::words;
use crate::{AgentId, Caller, Refusal, WorksiteKey, hiding};

/// How long an approved text can still be stopped, in milliseconds.
pub const STOP_FOR: i64 = 5000;
/// How long after that a sending may still start. The machine may have slept, and a yes is not meant for hours later.
pub const LATE: i64 = 60_000;
/// How a command ends that does not know itself whether it sent the text, such as one that got no answer. It is the
/// `EX_TEMPFAIL` of `sysexits.h`, and no shell ends with it by itself.
pub const NOT_KNOWN: i32 = 75;
const MAX_WHY: usize = 2000;
/// The most that is kept of what a command printed. Its end says what went wrong.
const MAX_SAID: usize = 4000;

/// How a text stands. Nothing but [`decide`] makes a new one from it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Standing {
    /// The number of the newest version, from 1. Only that one is ever sent.
    pub version: u32,
    /// How often it was approved. It numbers the sendings, so that what comes late never meets the wrong one.
    pub approvals: u32,
    pub stage: Stage,
}

/// Every `at` is when it came to that.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "state", rename_all = "snake_case")
)]
pub enum Stage {
    /// For the person.
    Waiting,
    /// The agent has the person's comments.
    Returned {
        at: i64,
    },
    /// It is sent once [`STOP_FOR`] is over.
    Approved {
        at: i64,
    },
    /// The command has started, or is about to.
    Sending {
        at: i64,
    },
    Sent {
        at: i64,
        told: Told,
    },
    /// Its command failed, which is no proof that nothing was sent, or the person says that it was not.
    NotSent {
        at: i64,
        told: Told,
    },
    /// Nobody knows whether it was sent.
    Unknown {
        at: i64,
        because: Unsure,
        /// What the command had printed until then.
        said: String,
    },
    /// The person said no.
    Refused {
        at: i64,
        /// May be empty.
        why: String,
    },
    TakenBack {
        at: i64,
    },
}

/// Who says whether it was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(tag = "by", rename_all = "snake_case")
)]
pub enum Told {
    /// The command, by how it ended and with what it printed.
    Command { said: String },
    /// The person, who looked there.
    Person,
}

words!(
    /// Why nobody knows whether a text was sent.
    Unsure {
        /// The command said so, by ending with [`NOT_KNOWN`].
        NoAnswer = "no_answer",
        /// The command took too long and was ended.
        TookTooLong = "took_too_long",
        /// Something ended the command, or Hopper stopped while it ran.
        CutOff = "cut_off",
        /// The worksite was moved here while the command ran on the other machine.
        Moved = "moved",
    }
);

/// What came of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It ended by itself. 0 says that it has sent the text, [`NOT_KNOWN`] that it cannot say, and anything else that
    /// it failed.
    Ended {
        code: i32,
        said: String,
    },
    /// It never ran.
    NotStarted {
        why: String,
    },
    Lost {
        because: Unsure,
        said: String,
    },
}

/// Whoever asks for something, as far as it matters here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Person,
    /// The agent that filed the text, or the foreman of its worksite.
    Maker,
    /// Hopper, which runs the command.
    Hopper,
}

/// What somebody asks to do. It names the act, and what they saw where a late one could do harm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Has it sent, for the first time or again.
    Approve {
        /// The version that was on the screen.
        version: u32,
        /// How many approvals there were then.
        approvals: u32,
    },
    /// Takes an approval back before the command starts.
    Stop,
    /// Sends the comments that wait to the agent.
    SendBack,
    /// Says no for good. Comments that wait go along.
    Refuse {
        why: String,
    },
    /// Says whether a text was sent of which nobody knew.
    Settle {
        approvals: u32,
        was_sent: bool,
    },
    /// Files the next version, which the person or the agent made from `on`.
    Change {
        on: u32,
    },
    TakeBack,
    /// Starts the command of this approval. It runs only when the text is [`Stage::Sending`] afterwards, and that is kept.
    Start {
        approval: u32,
    },
    End {
        approval: u32,
        outcome: Outcome,
    },
    /// Nothing goes on with it any more: Hopper starts anew, or the worksite was moved here.
    Interrupt {
        because: Unsure,
    },
}

impl Action {
    fn is_for(&self, by: By) -> bool {
        match self {
            Self::Approve { .. }
            | Self::Stop
            | Self::SendBack
            | Self::Refuse { .. }
            | Self::Settle { .. } => by == By::Person,
            Self::Change { .. } => matches!(by, By::Person | By::Maker),
            Self::TakeBack => by == By::Maker,
            Self::Start { .. } | Self::End { .. } | Self::Interrupt { .. } => by == By::Hopper,
        }
    }
}

/// Who a caller is to a text that `author` filed in a worksite. `own` is the one that an agent works in.
pub fn by(
    caller: &Caller,
    own: Option<&WorksiteKey>,
    (worksite, author): (&WorksiteKey, &AgentId),
) -> Result<By, Refusal> {
    match caller {
        Caller::Human => Ok(By::Person),
        _ if own != Some(worksite) => Err(Refusal::forbidden(
            "that text is in another worksite, whose own agents change it: say in its ticket what should change",
        )),
        Caller::Foreman { .. } => Ok(By::Maker),
        Caller::Operator { agent, .. } if agent == author => Ok(By::Maker),
        Caller::Operator { .. } => Err(Refusal::forbidden(
            "another agent filed that text: say in the ticket what should change",
        )),
    }
}

impl Stage {
    /// Whether the person can comment on it, and it can change. Nothing is on its way, and it is not over.
    pub fn is_open(&self) -> bool {
        matches!(
            self,
            Self::Waiting | Self::Returned { .. } | Self::NotSent { .. }
        )
    }

    /// Whether nothing can happen to it any more.
    pub fn is_over(&self) -> bool {
        matches!(
            self,
            Self::Sent { .. } | Self::Refused { .. } | Self::TakenBack { .. }
        )
    }

    /// Whether it waits for the person, to read it or to say how it goes on.
    pub fn needs_person(&self) -> bool {
        matches!(
            self,
            Self::Waiting | Self::NotSent { .. } | Self::Unknown { .. }
        )
    }

    /// What the post says that tells of it in the ticket, or nothing where nobody has to hear. What the command printed
    /// stays with the text.
    pub fn told(&self, text: OutboxNumber) -> Option<String> {
        Some(match self {
            Self::Waiting
            | Self::Returned { .. }
            | Self::Approved { .. }
            | Self::Sending { .. }
            | Self::TakenBack { .. } => return None,
            Self::Sent { .. } => format!("{text} was sent."),
            Self::NotSent {
                told: Told::Command { .. },
                ..
            } => format!(
                "The command of {text} failed, which is no proof that nothing was sent. Do not send it in another way: \
                 file its next version if the command was wrong, or leave it to the person. What it printed is with the \
                 text."
            ),
            Self::NotSent {
                told: Told::Person, ..
            } => format!(
                "{text} was not sent. Do not send it in another way: the person can still have it sent."
            ),
            Self::Unknown { .. } => format!(
                "Nobody knows whether {text} was sent. Do not send it in another way: the person looks there first."
            ),
            Self::Refused { why, .. } if why.is_empty() => format!("{text} is not to be sent."),
            Self::Refused { why, .. } => format!("{text} is not to be sent: {why}"),
        })
    }

    /// For whoever wants to comment on it or change it, in words for them.
    pub fn check_open(&self, by: By) -> Result<(), Refusal> {
        let is_person = by == By::Person;
        let why = match self {
            Self::Waiting | Self::Returned { .. } | Self::NotSent { .. } => return Ok(()),
            Self::Approved { .. } if is_person => {
                "you approved that text and it is about to be sent: stop it first"
            }
            Self::Approved { .. } => {
                "the person approved that text and it is about to be sent: only they can stop it"
            }
            Self::Sending { .. } => {
                "that text is being sent: wait until it is known what came of it"
            }
            Self::Sent { .. } if is_person => {
                "that text was sent and stays as it is: say in its ticket what should follow"
            }
            Self::Sent { .. } => "that text was sent and stays as it is: file another one",
            Self::Unknown { .. } if is_person => {
                "nobody knows whether that text was sent: look there first, and say whether it was"
            }
            Self::Unknown { .. } => {
                "nobody knows whether that text was sent: the person has to look there first, and say whether it was"
            }
            Self::Refused { .. } if is_person => {
                "you said no to that text: say in its ticket if you want another one"
            }
            Self::Refused { .. } => {
                "the person said no to that text: ask them in the ticket before you file another one"
            }
            Self::TakenBack { .. } if is_person => {
                "the agent took that text back: say in its ticket if you want another one"
            }
            Self::TakenBack { .. } => "that text was taken back: file another one",
        };
        Err(Refusal::conflict(why))
    }
}

/// What the post says that tells an agent what the Foreman did with its text, or nothing where it did nothing to it.
pub fn told_maker(text: OutboxNumber, now: &Standing) -> Option<String> {
    match now.stage {
        Stage::Waiting => Some(format!(
            "Version {} of {text} is from the Foreman. Read it before you file another one.",
            now.version
        )),
        Stage::TakenBack { .. } => Some(format!("{text} was taken back by the Foreman.")),
        _ => None,
    }
}

impl Standing {
    /// That of a text that was just filed.
    pub fn first() -> Self {
        Self {
            version: 1,
            approvals: 0,
            stage: Stage::Waiting,
        }
    }

    /// Whether [`decide`] can have made it, for one that comes from elsewhere.
    pub fn is_sound(&self) -> bool {
        let said_fits =
            |said: &str| said.chars().count() <= MAX_SAID && without_unseen(said) == said;
        let (at, was_approved, fits) = match &self.stage {
            Stage::Waiting => (0, false, true),
            Stage::Returned { at } | Stage::TakenBack { at } => (*at, false, true),
            Stage::Refused { at, why } => (*at, false, why.chars().count() <= MAX_WHY),
            Stage::Approved { at } | Stage::Sending { at } => (*at, true, true),
            Stage::Sent { at, told } | Stage::NotSent { at, told } => {
                let fits = match told {
                    Told::Command { said } => said_fits(said),
                    Told::Person => true,
                };
                (*at, true, fits)
            }
            Stage::Unknown { at, said, .. } => (*at, true, said_fits(said)),
        };
        self.version > 0 && at >= 0 && fits && (self.approvals > 0 || !was_approved)
    }
}

/// Without the sequences that colour a terminal. One that stands right before a key would keep it from being known.
fn without_colours(raw: &str) -> String {
    let (mut said, mut signs) = (String::new(), raw.chars().peekable());
    while let Some(sign) = signs.next() {
        if sign != '\u{1b}' {
            said.push(sign);
        } else if signs.next_if_eq(&'[').is_some() {
            // Its end is the first letter, or a sign such as `~`.
            while signs.next_if(|c| matches!(c, ' '..='?')).is_some() {}
            signs.next_if(|c| matches!(c, '@'..='~'));
        }
    }
    said
}

/// What a command printed, as it is kept: its end, without keys and without what nobody can see. That goes first, as it
/// would keep a key from being known.
fn said(raw: &str) -> String {
    let mut plain = without_colours(raw);
    // Some of these would become the end of a line, and part a key in two.
    plain.retain(|c| !c.is_control() || matches!(c, '\n' | '\t'));
    let plain = without_unseen(&plain);
    let text = hiding::hide(plain.trim(), &[]);
    let over = text.chars().count().saturating_sub(MAX_SAID);
    // The cut may part an unseen character from the one that it belongs to.
    without_unseen(&text.chars().skip(over).collect::<String>())
}

fn seen_before(approvals: u32, now: u32) -> Result<(), Refusal> {
    if approvals != now {
        return Err(Refusal::conflict(
            "that text was approved since you looked: look at it again, and then decide",
        ));
    }
    Ok(())
}

fn is_newest(version: u32, newest: u32) -> Result<(), Refusal> {
    if version != newest {
        return Err(Refusal::conflict(format!(
            "version {newest} is the newest now: read that one first"
        )));
    }
    Ok(())
}

/// Decides what an action makes of a text. `unsent` is how many of the person's comments wait, and `now` is in
/// milliseconds.
pub fn decide(
    text: &Standing,
    unsent: usize,
    by: By,
    action: Action,
    now: i64,
) -> Result<Standing, Refusal> {
    if !action.is_for(by) {
        return Err(Refusal::forbidden(match by {
            By::Maker => {
                "only the person decides about a text: you can file its next version or take it back"
            }
            By::Person => "only the agent takes a text back: to have it not sent, say no to it",
            By::Hopper => "Hopper decides nothing about a text",
        }));
    }
    let to = |stage| Standing {
        stage,
        ..text.clone()
    };
    let stage = &text.stage;
    Ok(match action {
        Action::Approve { version, approvals } => {
            if !matches!(stage, Stage::Unknown { .. }) {
                stage.check_open(by)?;
            }
            is_newest(version, text.version)?;
            seen_before(approvals, text.approvals)?;
            if unsent > 0 {
                return Err(Refusal::conflict(
                    "you have comments on that text that were not sent: send it back with them, or remove them first",
                ));
            }
            Standing {
                approvals: text.approvals + 1,
                ..to(Stage::Approved { at: now })
            }
        }
        Action::Stop => match stage {
            Stage::Approved { .. } => to(Stage::Waiting),
            Stage::Sending { .. } | Stage::Sent { .. } | Stage::Unknown { .. } => {
                return Err(Refusal::conflict(
                    "it is too late to stop that text: look at what came of it",
                ));
            }
            _ => {
                return Err(Refusal::conflict(
                    "that text is not about to be sent: there is nothing to stop",
                ));
            }
        },
        Action::SendBack => {
            stage.check_open(by)?;
            if unsent == 0 {
                return Err(Refusal::conflict(
                    "there is no comment to send back: write one first, so that the agent knows what to change",
                ));
            }
            to(Stage::Returned { at: now })
        }
        Action::Refuse { why } => {
            stage.check_open(by)?;
            let why = at_most(&why, MAX_WHY, || {
                format!("why you say no has at most {MAX_WHY} characters")
            })?;
            to(Stage::Refused { at: now, why })
        }
        Action::Settle {
            approvals,
            was_sent,
        } => {
            if !matches!(stage, Stage::Unknown { .. }) {
                return Err(Refusal::conflict(
                    "nobody has to say whether that text was sent: look at how it stands now",
                ));
            }
            seen_before(approvals, text.approvals)?;
            let (at, told) = (now, Told::Person);
            to(if was_sent {
                Stage::Sent { at, told }
            } else {
                Stage::NotSent { at, told }
            })
        }
        Action::Change { on } => {
            stage.check_open(by)?;
            is_newest(on, text.version)?;
            Standing {
                version: text.version + 1,
                ..to(Stage::Waiting)
            }
        }
        Action::TakeBack => {
            stage.check_open(by)?;
            to(Stage::TakenBack { at: now })
        }
        Action::Start { approval } => {
            let waited = match stage {
                Stage::Approved { at } if approval == text.approvals => now - at,
                _ => {
                    return Err(Refusal::conflict(
                        "that approval was stopped or used already: start nothing",
                    ));
                }
            };
            // A clock that was put back says nothing of how long it was.
            if (0..STOP_FOR).contains(&waited) {
                return Err(Refusal::conflict(
                    "that text can still be stopped: start it later",
                ));
            }
            to(if (STOP_FOR..=STOP_FOR + LATE).contains(&waited) {
                Stage::Sending { at: now }
            } else {
                Stage::Waiting
            })
        }
        Action::End { approval, outcome } => {
            if !matches!(stage, Stage::Sending { .. }) || approval != text.approvals {
                return Err(Refusal::conflict(
                    "that sending is over already: leave it as it stands",
                ));
            }
            let (at, command) = (now, |raw: &str| Told::Command { said: said(raw) });
            to(match outcome {
                Outcome::Ended { code: 0, said } => Stage::Sent {
                    at,
                    told: command(&said),
                },
                Outcome::Ended {
                    code: NOT_KNOWN,
                    said: raw,
                } => Stage::Unknown {
                    at,
                    because: Unsure::NoAnswer,
                    said: said(&raw),
                },
                Outcome::Ended { said, .. } | Outcome::NotStarted { why: said } => Stage::NotSent {
                    at,
                    told: command(&said),
                },
                Outcome::Lost { because, said: raw } => Stage::Unknown {
                    at,
                    because,
                    said: said(&raw),
                },
            })
        }
        Action::Interrupt { because } => match stage {
            // Nothing had started.
            Stage::Approved { .. } => to(Stage::Waiting),
            Stage::Sending { .. } => to(Stage::Unknown {
                at: now,
                because,
                said: String::new(),
            }),
            _ => text.clone(),
        },
    })
}
