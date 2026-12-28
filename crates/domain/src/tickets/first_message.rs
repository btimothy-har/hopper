//! What a job is told with a new ticket. Always in the same order, so that an operator finds its way in it, and
//! without a section that has nothing to say.

use super::TicketNumber;
use super::ticket::words;
use crate::conversations::MAX_POST;
use crate::{Caller, Refusal};

words!(
    /// Whether an operator files a blueprint before it changes any code. Whoever assigns the ticket chooses.
    BlueprintChoice {
        Needed = "needed",
        NotNeeded = "not_needed",
    }
);

/// How work gets to whoever merges it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandIn {
    PullRequest,
    /// The repository has no remote.
    Commit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FirstMessage<'a> {
    pub from: &'a Caller,
    pub number: TicketNumber,
    pub title: &'a str,
    pub repository: &'a str,
    /// Not known while the job's working copy is still being made.
    pub branch: Option<&'a str>,
    /// Where to start. May be empty.
    pub note: &'a str,
    /// The standing rules that were picked, word for word.
    pub rules: &'a [String],
    /// What holds for this job only.
    pub limits: &'a [String],
    pub blueprint: Option<BlueprintChoice>,
    pub hand_in: HandIn,
}

impl FirstMessage<'_> {
    pub fn text(&self) -> Result<String, Refusal> {
        let Self { number, title, .. } = self;
        let repository = self.repository;
        let branch = match self.branch {
            Some(branch) => format!("on branch {branch}"),
            None => "on the branch that is checked out there".to_owned(),
        };
        let mut said = format!(
            "Please take ticket {number}, \"{title}\". Read it with read_ticket and claim it before you start. You're \
             working in your own copy of {repository}, {branch}. Change files only there and in the temporary folder: \
             what is outside never reaches your branch or your pull request, and may be the person's own files."
        );
        let mut section = |heading: &str, words: &str| {
            if !words.is_empty() {
                said.push_str(&format!("\n\n## {heading}\n{words}"));
            }
        };
        section("Where to start", self.note);
        let rules: Vec<String> = (self.rules.iter().chain(self.limits))
            .map(|rule| format!("- {}", rule.replace('\n', "\n  ")))
            .collect();
        section("Rules for this Job", &rules.join("\n"));
        let blueprint = match self.blueprint {
            Some(BlueprintChoice::Needed) => {
                "File a blueprint before you change any code. Start its criteria from what the ticket says has to be \
                 shown to work."
            }
            Some(BlueprintChoice::NotNeeded) => "This is small enough to do without a blueprint.",
            None => "",
        };
        section("Blueprint", blueprint);
        let hand_in = match self.hand_in {
            HandIn::PullRequest => {
                "Read the pull-request and publishing skills, push your branch, open a pull request and finish the \
                 ticket with it."
            }
            HandIn::Commit => "Commit your work and finish the ticket with the commit.",
        };
        let then = match self.from {
            Caller::Human => {
                "Your Foreman will look at it and merge. If you need a decision, ask your Foreman in the ticket."
            }
            Caller::Foreman { .. } | Caller::Operator { .. } => {
                "I'll look at it and merge. If you need a decision, ask me in the ticket."
            }
        };
        section("When it's ready", &format!("{hand_in} {then}"));
        if said.chars().count() > MAX_POST {
            return Err(Refusal::invalid(format!(
                "the first message to the Job would have more than {MAX_POST} characters: pick fewer rules, or say less"
            )));
        }
        Ok(said)
    }
}

/// The limits for one job, trimmed and without blank ones.
pub fn limits(raw: &[String]) -> Vec<String> {
    let filled = raw.iter().map(|limit| limit.trim());
    let filled = filled.filter(|limit| !limit.is_empty());
    filled.map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, FloorId};

    #[test]
    fn a_job_is_told_everything_in_one_order() {
        let from = Caller::Foreman {
            agent: AgentId::mint(1),
            floor: FloorId::mint(1),
        };
        let (rules, limits) = (
            ["Tests first.\nAlways.".to_owned()],
            ["Leave the API alone.".to_owned()],
        );
        let full = FirstMessage {
            from: &from,
            number: TicketNumber(7),
            title: "Sort the list",
            repository: "shop",
            branch: Some("job/heron"),
            note: "Look at list.rs.",
            rules: &rules,
            limits: &limits,
            blueprint: Some(BlueprintChoice::Needed),
            hand_in: HandIn::PullRequest,
        };
        assert_eq!(
            full.text().expect("a message"),
            "Please take ticket #7, \"Sort the list\". Read it with read_ticket and claim it before you start. You're \
             working in your own copy of shop, on branch job/heron. Change files only there and in the temporary \
             folder: what is outside never reaches your branch or your pull request, and may be the person's own \
             files.\n\n\
             ## Where to start\nLook at list.rs.\n\n\
             ## Rules for this Job\n- Tests first.\n  Always.\n- Leave the API alone.\n\n\
             ## Blueprint\nFile a blueprint before you change any code. Start its criteria from what the ticket says \
             has to be shown to work.\n\n\
             ## When it's ready\nRead the pull-request and publishing skills, push your branch, open a pull request \
             and finish the ticket with it. I'll look at it and merge. If you need a decision, ask me in the ticket."
        );
    }

    #[test]
    fn a_section_with_nothing_in_it_is_left_out() {
        let bare = FirstMessage {
            from: &Caller::Human,
            number: TicketNumber(7),
            title: "Sort the list",
            repository: "shop",
            branch: None,
            note: "",
            rules: &[],
            limits: &[],
            blueprint: None,
            hand_in: HandIn::Commit,
        };
        assert_eq!(
            bare.text().expect("a message"),
            "Please take ticket #7, \"Sort the list\". Read it with read_ticket and claim it before you start. You're \
             working in your own copy of shop, on the branch that is checked out there. Change files only there and in \
             the temporary folder: what is outside never reaches your branch or your pull request, and may be the \
             person's own files.\n\n\
             ## When it's ready\nCommit your work and finish the ticket with the commit. Your Foreman will look at it \
             and merge. If you need a decision, ask your Foreman in the ticket."
        );
        let small = FirstMessage {
            blueprint: Some(BlueprintChoice::NotNeeded),
            ..bare
        };
        let small = small.text().expect("a message");
        assert!(
            small.contains("## Blueprint\nThis is small enough to do without a blueprint.\n\n")
        );
    }

    #[test]
    fn a_message_that_no_post_can_hold_is_refused() {
        let rules = vec!["x".repeat(1000); 8];
        let long = FirstMessage {
            from: &Caller::Human,
            number: TicketNumber(7),
            title: "Sort the list",
            repository: "shop",
            branch: None,
            note: "",
            rules: &rules,
            limits: &[],
            blueprint: None,
            hand_in: HandIn::Commit,
        };
        assert!(long.text().is_err());
        assert_eq!(limits(&["  one ".into(), " \n".into()]), ["one"]);
    }
}
