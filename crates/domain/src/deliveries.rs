//! Which agents a post is handed to, and when the end of a turn answers it. A post that is for an agent waits until the
//! agent's own side says it was taken. Nothing else proves that it landed.

use crate::fleet::Trouble;
use crate::tickets::{TicketNumber, UpdateKind};
use crate::{Actor, AgentId};

/// An entry in a conversation, with the facts that decide who hears of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Said<'a> {
    pub author: &'a Actor,
    pub origin: Origin,
    /// What it did to its ticket, if anything.
    pub change: Option<UpdateKind>,
    /// The foreman of the worksite, when it is an entry in a ticket or a channel.
    pub over: Option<&'a AgentId>,
    pub in_channel: bool,
    /// Who held the ticket before this entry, when an agent did, or who finished it.
    pub holder: Option<&'a AgentId>,
    /// Whose direct line it is, or whose job the ticket is being assigned to.
    pub addressed: Option<&'a AgentId>,
    pub mentioned: &'a [AgentId],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Somebody chose to say it.
    Written,
    /// Hopper tells an agent something that it waits for.
    Told(News),
}

/// What an update to a foreman is about, from what was recorded and never from what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum News {
    /// The person wrote it. It comes before everything else.
    Person,
    /// The agent's own program ended, and Hopper started it again.
    Comeback,
    Ticket(UpdateKind),
    /// A blueprint is held.
    Blueprint,
    /// An operator does not go on.
    Job(Trouble),
    /// The agent's own checkout is behind, or may be.
    Folder,
    /// Something that a foreman heard of before still waits for it.
    Reminder,
    /// What the person wants looked at at this time.
    Routine,
    Message,
}

impl News {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Comeback => "comeback",
            Self::Ticket(change) => change.as_str(),
            Self::Blueprint => "blueprint",
            Self::Job(trouble) => trouble.as_str(),
            Self::Folder => "folder",
            Self::Reminder => "reminder",
            Self::Routine => "routine",
            Self::Message => "message",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "person" => Some(Self::Person),
            "comeback" => Some(Self::Comeback),
            "blueprint" => Some(Self::Blueprint),
            "folder" => Some(Self::Folder),
            "reminder" => Some(Self::Reminder),
            "routine" => Some(Self::Routine),
            "message" => Some(Self::Message),
            other => UpdateKind::parse(other)
                .map(Self::Ticket)
                .or_else(|| Trouble::parse(other).map(Self::Job)),
        }
    }
}

/// How a post reaches an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// It is handed to the agent as it is, also in the middle of a turn.
    Whole,
    /// The agent is told how many of these wait, and reads them when that suits it.
    Counted(News),
}

/// The agents an entry is for, each once.
///
/// A foreman hears of everything in the tickets of its worksite, and of what the person writes in its channels. What
/// Hopper itself records wakes nobody else, unless it was written to tell them, and nobody hears of what they wrote
/// themselves.
pub fn recipients(said: Said<'_>) -> Vec<AgentId> {
    let records = *said.author == Actor::Program && !matches!(said.origin, Origin::Told(_));
    let mut found: Vec<AgentId> = Vec::new();
    let mut add = |agent: &AgentId| {
        let is_author = matches!(said.author, Actor::Agent(author) if author == agent);
        if !is_author && !found.contains(agent) {
            found.push(agent.clone());
        }
    };
    if !records {
        let all = said.addressed.into_iter().chain(said.holder);
        all.chain(said.mentioned).for_each(&mut add);
    }
    let hears = !said.in_channel || *said.author == Actor::Human;
    said.over.filter(|_| hears).into_iter().for_each(add);
    found
}

/// How an entry reaches one of its recipients. The person is talking to a foreman, and agents that post would each cut
/// in. So it hears only what the person says to it at once, and a channel is for what can wait. An operator has one
/// piece of work, and a post is about that.
pub fn way(said: Said<'_>, to: &AgentId, is_foreman: bool) -> Way {
    let mut named = said.addressed.into_iter().chain(said.mentioned);
    let to_it = named.any(|agent| agent == to);
    let by_person = *said.author == Actor::Human;
    if !is_foreman || (by_person && to_it && !said.in_channel) {
        return Way::Whole;
    }
    Way::Counted(match (said.change, said.origin) {
        (Some(change), _) => News::Ticket(change),
        (None, Origin::Told(news)) => news,
        (None, Origin::Written) if by_person => News::Person,
        (None, Origin::Written) => News::Message,
    })
}

/// How long a foreman is left alone after it was told how many updates wait.
pub const COUNT_EVERY_MS: i64 = 10_000;

/// How many updates an agent reads at a time.
pub const READ_AT_ONCE: usize = 5;

/// The last time that a session was told how many updates wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    pub at: i64,
    /// The newest update it counted.
    pub through: i64,
    pub landed: Landed,
}

/// Where that line is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landed {
    /// It entered a turn.
    Taken,
    /// The session has it, and waits for a turn that it can join.
    Held,
    /// Nobody has it: the answer that carried it was lost.
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountDue {
    Now,
    /// The last line again, under its own mark.
    Again,
    /// Look again at this time.
    At(i64),
    /// Not before something new comes.
    No,
}

/// Whether to tell a session how many updates wait. `newest` is the newest one that was not read. Each line needs
/// something new: an agent that leaves its updates for later has heard of them.
pub fn count_due(newest: Option<i64>, last: Option<Counted>, now: i64) -> CountDue {
    let (Some(newest), Some(last)) = (newest, last) else {
        return if newest.is_some() {
            CountDue::Now
        } else {
            CountDue::No
        };
    };
    match last.landed {
        Landed::Lost => CountDue::Again,
        Landed::Held => CountDue::At(now + COUNT_EVERY_MS),
        Landed::Taken if newest <= last.through => CountDue::No,
        Landed::Taken if now - last.at >= COUNT_EVERY_MS => CountDue::Now,
        Landed::Taken => CountDue::At(last.at + COUNT_EVERY_MS),
    }
}

/// How many updates wait, by what they are about: "2 from the person, 6 updates: 2 tickets filed, 1 finished, 3 new
/// messages".
pub fn count_line(waiting: &[News]) -> String {
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let mut kinds = waiting.to_vec();
    kinds.sort_unstable();
    let mut ticket_named = false;
    let parts: Vec<String> = kinds
        .chunk_by(|a, b| a == b)
        .map(|same| {
            let n = same.len();
            match same[0] {
                News::Person => format!("{n} from the person"),
                News::Comeback => "your program ended and was started again".to_owned(),
                News::Ticket(change) => {
                    let noun = match std::mem::replace(&mut ticket_named, true) {
                        false => format!(" ticket{}", s(n)),
                        true => String::new(),
                    };
                    format!("{n}{noun} {}", done_to_it(change))
                }
                News::Blueprint => format!("{n} blueprint{} held", s(n)),
                News::Job(trouble) => match (trouble, n) {
                    // The job itself is still open.
                    (Trouble::Ended, _) => format!("{n} Operator{} ended", s(n)),
                    (Trouble::Stopped, _) => {
                        format!("{n} Operator{} stopped by the person", s(n))
                    }
                    (Trouble::Failed, _) => format!("{n} Job{} failed", s(n)),
                    (Trouble::Waits, 1) => "1 Job waits at a dialog".to_owned(),
                    (Trouble::Waits, _) => format!("{n} Jobs wait at a dialog"),
                    (Trouble::Idle, _) => format!("{n} Job{} idle with work", s(n)),
                },
                News::Folder => "your folder is behind".to_owned(),
                News::Reminder => format!("{n} reminder{} of what waits for you", s(n)),
                News::Routine => format!("{n} routine{} due", s(n)),
                News::Message => format!("{n} new message{}", s(n)),
            }
        })
        .collect();
    // The person's posts are no updates, and stand first by their order.
    let theirs = kinds.iter().filter(|kind| **kind == News::Person).count();
    let (first, updates) = parts.split_at(usize::from(theirs > 0));
    let n = kinds.len() - theirs;
    let updates = (n > 0).then(|| format!("{n} update{}: {}", s(n), updates.join(", ")));
    let said = first.iter().cloned().chain(updates);
    said.collect::<Vec<_>>().join(", ")
}

/// Said with the number of updates that wait.
pub fn read_later(waiting: &[News]) -> &'static str {
    if waiting.iter().all(|news| *news == News::Person) {
        "Read what the person wrote with read_posts."
    } else {
        "Finish with the person first, news can wait. Then read them with read_posts."
    }
}

fn done_to_it(change: UpdateKind) -> &'static str {
    match change {
        UpdateKind::Filed => "filed",
        UpdateKind::Promote => "put into the queue",
        UpdateKind::Rerank => "moved in the queue",
        UpdateKind::Claim => "claimed",
        UpdateKind::Takeover => "claimed from the holder",
        UpdateKind::Block => "blocked",
        UpdateKind::Done => "finished",
        UpdateKind::Release => "released",
        UpdateKind::ReleaseSessionEnd => "released by a Job's end",
        UpdateKind::Return => "returned to the queue",
        UpdateKind::Close => "closed",
    }
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Finished,
    /// Somebody stopped it.
    Stopped,
    Failed,
}

/// How often an agent is told of its silence towards other operators in one ticket, until the person or a foreman writes
/// there again. Each answer can bring the next silence, so without an end two operators could go on for ever.
pub const SILENCES_AMONG_OPERATORS: u32 = 3;

/// The comments that came with the posts that an agent left without a word. Each kind is answered in its own way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LeftComments {
    pub on_walkthrough: bool,
    pub on_text: bool,
}

/// What an agent is told that was written to in a ticket and finished its turn without a word there. Nobody reads what it
/// said in its own chat, and it may think that somebody does.
pub fn left_unanswered(ticket: TicketNumber, brought: LeftComments) -> String {
    let at_comments = "answer each comment with comment_on_walkthrough";
    let with_version = "file the text's next version with file_outbox_text";
    let how = match (brought.on_walkthrough, brought.on_text) {
        (false, false) => "answer there with post".to_owned(),
        (true, false) => at_comments.to_owned(),
        (false, true) => with_version.to_owned(),
        (true, true) => format!("{at_comments} and {with_version}"),
    };
    format!(
        "You ended your turn without a word in ticket {ticket}, where you were written to. If you were asked something, \
         {how}, also when you said it here. If not, do nothing."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said<'a>(author: &'a Actor, mentioned: &'a [AgentId]) -> Said<'a> {
        Said {
            author,
            origin: Origin::Written,
            change: None,
            over: None,
            in_channel: false,
            holder: None,
            addressed: None,
            mentioned,
        }
    }

    #[test]
    fn a_post_is_for_the_holder_and_whoever_is_named() {
        let [one, two, three] = [1, 2, 3].map(AgentId::mint);
        let mentioned = [two.clone(), one.clone(), two.clone()];
        let post = Said {
            holder: Some(&one),
            addressed: Some(&three),
            ..said(&Actor::Human, &mentioned)
        };
        assert_eq!(recipients(post), [three, one, two]);
        assert!(recipients(said(&Actor::Human, &[])).is_empty());
    }

    #[test]
    fn nobody_hears_their_own_words() {
        let [one, two] = [1, 2].map(AgentId::mint);
        let author = Actor::Agent(one.clone());
        let mentioned = [one.clone(), two.clone()];
        let post = Said {
            holder: Some(&one),
            addressed: Some(&one),
            ..said(&author, &mentioned)
        };
        assert_eq!(recipients(post), [two]);
    }

    #[test]
    fn records_wake_nobody() {
        let two = AgentId::mint(2);
        let recorded = Said {
            holder: Some(&two),
            ..said(&Actor::Program, &[])
        };
        assert!(recipients(recorded).is_empty());
    }

    #[test]
    fn a_foreman_hears_of_every_entry_in_its_tickets_but_its_own() {
        let [boss, operator] = [1, 2].map(AgentId::mint);
        let own = Actor::Agent(boss.clone());
        let theirs = Actor::Agent(operator.clone());
        for (author, origin, hears) in [
            (&Actor::Human, Origin::Written, true),
            (&Actor::Program, Origin::Written, true),
            (&theirs, Origin::Written, true),
            (&own, Origin::Written, false),
        ] {
            let entry = Said {
                origin,
                over: Some(&boss),
                ..said(author, &[])
            };
            assert_eq!(recipients(entry).contains(&boss), hears, "{entry:?}");
        }
    }

    #[test]
    fn a_foreman_hears_of_what_the_person_writes_in_a_channel() {
        let [boss, other] = [1, 2].map(AgentId::mint);
        let theirs = Actor::Agent(other);
        for (author, hears) in [(&Actor::Human, true), (&theirs, false)] {
            let entry = Said {
                over: Some(&boss),
                in_channel: true,
                ..said(author, &[])
            };
            assert_eq!(recipients(entry).contains(&boss), hears, "{entry:?}");
        }
    }

    #[test]
    fn only_what_the_person_says_to_a_foreman_reaches_it_whole() {
        let [boss, operator] = [1, 2].map(AgentId::mint);
        let theirs = Actor::Agent(operator.clone());
        let names_it = [boss.clone()];
        let to_boss = |said| way(said, &boss, true);
        let message = Way::Counted(News::Message);
        assert_eq!(to_boss(said(&Actor::Human, &names_it)), Way::Whole);
        assert_eq!(to_boss(said(&theirs, &names_it)), message);
        let from_person = Way::Counted(News::Person);
        assert_eq!(to_boss(said(&Actor::Human, &[])), from_person);
        // Nothing said in a channel cuts into its turn.
        let in_channel = Said {
            in_channel: true,
            ..said(&Actor::Human, &names_it)
        };
        assert_eq!(to_boss(in_channel), from_person);
        let filed = Said {
            change: Some(UpdateKind::Filed),
            ..said(&Actor::Human, &[])
        };
        let news = News::Ticket(UpdateKind::Filed);
        assert_eq!(to_boss(filed), Way::Counted(news));
        let entry = Said {
            origin: Origin::Told(News::Blueprint),
            ..said(&theirs, &names_it)
        };
        assert_eq!(to_boss(entry), Way::Counted(News::Blueprint));
        assert_eq!(way(entry, &operator, false), Way::Whole);
    }

    #[test]
    fn a_count_comes_at_most_once_in_its_window_and_only_for_something_new() {
        let last = |landed| {
            Some(Counted {
                at: 100,
                through: 7,
                landed,
            })
        };
        let end = 100 + COUNT_EVERY_MS;
        let taken = last(Landed::Taken);
        assert_eq!(count_due(None, None, 0), CountDue::No);
        assert_eq!(count_due(Some(1), None, 0), CountDue::Now);
        assert_eq!(count_due(Some(8), taken, 101), CountDue::At(end));
        assert_eq!(count_due(Some(8), taken, end), CountDue::Now);
        assert_eq!(count_due(Some(7), taken, end), CountDue::No);
        assert_eq!(count_due(None, taken, end), CountDue::No);
        assert_eq!(count_due(Some(8), last(Landed::Lost), 101), CountDue::Again);
        let held = count_due(Some(8), last(Landed::Held), end);
        assert_eq!(held, CountDue::At(end + COUNT_EVERY_MS));
        assert_eq!(count_due(None, last(Landed::Lost), end), CountDue::No);
    }

    #[test]
    fn a_count_says_what_waits_by_type() {
        use News::{Blueprint, Folder, Job, Message, Person, Reminder, Routine, Ticket};
        let changes = UpdateKind::ALL.iter().map(|change| Ticket(*change));
        for news in changes
            .chain(Trouble::ALL.map(Job))
            .chain([Person, Blueprint, Folder, Reminder, Routine, Message])
        {
            assert_eq!(News::parse(news.as_str()), Some(news));
        }
        let (filed, done) = (Ticket(UpdateKind::Filed), Ticket(UpdateKind::Done));
        assert_eq!(
            count_line(&[Message, filed, Message, done, filed, Message]),
            "6 updates: 2 tickets filed, 1 finished, 3 new messages"
        );
        assert_eq!(count_line(&[done]), "1 update: 1 ticket finished");
        assert_eq!(count_line(&[Person]), "1 from the person");
        assert_eq!(count_line(&[Folder]), "1 update: your folder is behind");
        assert_eq!(
            count_line(&[Reminder]),
            "1 update: 1 reminder of what waits for you"
        );
        assert_eq!(count_line(&[Routine]), "1 update: 1 routine due");
        assert_eq!(
            count_line(&[done, Person, Message, Person]),
            "2 from the person, 2 updates: 1 ticket finished, 1 new message"
        );
        assert_eq!(
            count_line(&[Message, Blueprint]),
            "2 updates: 1 blueprint held, 1 new message"
        );
        let [ended, stopped, _, waits, idle] = Trouble::ALL.map(Job);
        assert_eq!(
            count_line(&[idle, waits, ended, stopped, ended, waits]),
            "6 updates: 2 Operators ended, 1 Operator stopped by the person, 2 Jobs wait at a dialog, 1 Job idle \
             with work"
        );
    }

    #[test]
    fn silence_in_a_ticket_is_told_with_its_number() {
        let told = left_unanswered(TicketNumber(7), LeftComments::default());
        assert_eq!(
            told,
            "You ended your turn without a word in ticket #7, where you were written to. If you were asked something, \
             answer there with post, also when you said it here. If not, do nothing."
        );
        let at_comments = "answer each comment with comment_on_walkthrough";
        let with_version = "file the text's next version with file_outbox_text";
        for (on_walkthrough, on_text, how) in [
            (true, false, at_comments.to_owned()),
            (false, true, with_version.to_owned()),
            (true, true, format!("{at_comments} and {with_version}")),
        ] {
            let brought = LeftComments {
                on_walkthrough,
                on_text,
            };
            let told = left_unanswered(TicketNumber(7), brought);
            let wanted = format!("asked something, {how}, also");
            assert!(told.contains(&wanted), "{told}");
        }
    }

    #[test]
    fn only_news_can_wait_until_the_person_is_done() {
        use News::{Message, Person};
        assert_eq!(
            read_later(&[Person, Person]),
            "Read what the person wrote with read_posts."
        );
        for waiting in [&[Person, Message][..], &[Message]] {
            assert_eq!(
                read_later(waiting),
                "Finish with the person first, news can wait. Then read them with read_posts."
            );
        }
    }
}
