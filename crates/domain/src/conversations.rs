//! Conversations: where people and agents talk. Every worksite has channels, and every ticket has a conversation of its
//! own.

use crate::{AgentId, Caller, Refusal, WorksiteKey, text as length};

pub const MAX_POST: usize = 8000;
pub const MAX_CHANNEL_NAME: usize = 40;
pub const MAX_CHANNEL_DESCRIPTION: usize = 200;
pub const MAX_KEY: usize = 64;
/// How many posts one read answers with, unless it asks for fewer or more.
pub const DEFAULT_PAGE: usize = 50;
pub const MAX_PAGE: usize = 200;
/// The channel every worksite has from the start. It cannot be archived.
pub const GENERAL: &str = "general";

/// What a conversation is about, with the facts that decide who takes part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic<'a> {
    Channel,
    Ticket,
    /// The person and one agent, and nobody else.
    Direct(&'a AgentId),
}

/// The words of a post. It may have none when a file comes with it.
pub fn post(raw: &str, has_files: bool) -> Result<String, Refusal> {
    if has_files {
        return length::at_most(raw, MAX_POST, || {
            format!("a post has a text of at most {MAX_POST} characters")
        });
    }
    length::filled(raw, MAX_POST, || {
        format!("a post needs a text of 1 to {MAX_POST} characters")
    })
}

/// A channel's name: letters and digits, words joined by single hyphens, lower-cased. A leading `#` is dropped.
pub fn channel_name(raw: &str) -> Result<String, Refusal> {
    let name = raw.trim();
    let name = name.strip_prefix('#').unwrap_or(name);
    let is_word = |word: &str| !word.is_empty() && word.bytes().all(|b| b.is_ascii_alphanumeric());
    if name.len() > MAX_CHANNEL_NAME || !name.split('-').all(is_word) {
        return Err(Refusal::invalid(format!(
            "a channel name is 1 to {MAX_CHANNEL_NAME} characters: letters and digits, words joined by single hyphens"
        )));
    }
    Ok(name.to_ascii_lowercase())
}

/// What belongs in a channel: one line of plain text, or nothing.
pub fn channel_description(raw: &str) -> Result<String, Refusal> {
    let refusal = || {
        format!(
            "a channel's description is one line of at most {MAX_CHANNEL_DESCRIPTION} characters"
        )
    };
    let text = length::at_most(raw, MAX_CHANNEL_DESCRIPTION, refusal)?;
    if text.chars().any(length::breaks_a_line) {
        return Err(Refusal::invalid(refusal()));
    }
    Ok(text)
}

/// The key a client gives a write so that sending it twice writes it once.
pub fn key(raw: &str) -> Result<String, Refusal> {
    let is_key = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
    if raw.is_empty() || raw.len() > MAX_KEY || !raw.bytes().all(is_key) {
        return Err(Refusal::invalid(format!(
            "a key is 1 to {MAX_KEY} letters, digits, hyphens or underscores"
        )));
    }
    Ok(raw.to_owned())
}

/// Channels are for the person and the foremen. An operator talks in its worksite's tickets, and every agent in its own
/// direct line.
pub fn may_take_part(
    caller: &Caller,
    worksite: &WorksiteKey,
    topic: Topic<'_>,
) -> Result<(), Refusal> {
    if let Topic::Direct(agent) = topic {
        return match caller {
            Caller::Human => Ok(()),
            Caller::Foreman { agent: own, .. } | Caller::Operator { agent: own, .. }
                if own == agent =>
            {
                Ok(())
            }
            _ => Err(Refusal::forbidden(
                "that is the person's direct line to another agent",
            )),
        };
    }
    if !caller.may_act_in(worksite) {
        return Err(Refusal::forbidden(
            "that conversation belongs to another worksite",
        ));
    }
    if topic == Topic::Channel && !caller.runs_the_board() {
        return Err(Refusal::forbidden(
            "an Operator talks in tickets, not in channels",
        ));
    }
    Ok(())
}

/// Which channels a worksite has is the person's to say.
pub fn may_change_channels(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Ok(()),
        _ => Err(Refusal::forbidden(
            "only the person opens, edits and archives channels: post in one that is there",
        )),
    }
}

/// Read marks are the person's. Agents have receipts instead.
pub fn may_mark_read(caller: &Caller) -> Result<(), Refusal> {
    match caller {
        Caller::Human => Ok(()),
        _ => Err(Refusal::forbidden("only the person marks posts as read")),
    }
}

pub fn check_takes_posts(archived: bool) -> Result<(), Refusal> {
    if archived {
        return Err(Refusal::conflict(
            "that channel is archived and takes no more posts: use another one",
        ));
    }
    Ok(())
}

pub fn check_may_archive(name: &str) -> Result<(), Refusal> {
    if name == GENERAL {
        return Err(Refusal::conflict(format!(
            "every worksite keeps its #{GENERAL} channel"
        )));
    }
    Ok(())
}

/// Agents fall back on `general` by its name, so it keeps that. `from` and `to` are channel names.
pub fn check_may_rename(from: &str, to: &str) -> Result<(), Refusal> {
    if from == GENERAL && to != GENERAL {
        return Err(Refusal::conflict(format!(
            "#{GENERAL} keeps its name: change its description, or open another channel"
        )));
    }
    Ok(())
}

pub fn page(limit: Option<usize>) -> Result<usize, Refusal> {
    match limit.unwrap_or(DEFAULT_PAGE) {
        limit @ 1..=MAX_PAGE => Ok(limit),
        _ => Err(Refusal::invalid(format!("a limit is 1 to {MAX_PAGE}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentId, FloorId, JobId};

    #[test]
    fn channel_names_are_plain_words() {
        assert_eq!(channel_name(" #Release-Notes "), Ok("release-notes".into()));
        let long = "a".repeat(41);
        for bad in ["", "#", "a b", "-a", "a--b", "é", "##a", &long] {
            assert!(channel_name(bad).is_err(), "name={bad:?}");
        }
    }

    #[test]
    fn an_archived_channel_takes_no_post_and_names_no_way_back() {
        assert!(check_takes_posts(false).is_ok());
        let refused = check_takes_posts(true).expect_err("archived");
        assert_eq!(
            refused.message,
            "that channel is archived and takes no more posts: use another one"
        );
    }

    #[test]
    fn an_operator_talks_only_in_its_own_worksites_tickets() {
        let worksite = WorksiteKey::parse("/work/repo").expect("worksite");
        let other = WorksiteKey::parse("/work/other").expect("worksite");
        let (agent, floor) = (AgentId::mint(1), FloorId::mint(1));
        let operator = Caller::Operator {
            agent: agent.clone(),
            job: JobId::mint(1),
            floor: floor.clone(),
            worksite: worksite.clone(),
        };
        assert!(may_take_part(&operator, &worksite, Topic::Ticket).is_ok());
        assert!(may_take_part(&operator, &worksite, Topic::Channel).is_err());
        assert!(may_take_part(&operator, &other, Topic::Ticket).is_err());
        assert!(may_take_part(&operator, &worksite, Topic::Direct(&agent)).is_ok());
        let stranger = AgentId::mint(2);
        assert!(may_take_part(&operator, &worksite, Topic::Direct(&stranger)).is_err());
        assert!(may_take_part(&Caller::Human, &worksite, Topic::Direct(&stranger)).is_ok());
        let foreman = Caller::Foreman { agent, floor };
        assert!(may_take_part(&foreman, &worksite, Topic::Direct(&stranger)).is_err());
        for caller in [Caller::Human, foreman] {
            assert!(may_take_part(&caller, &other, Topic::Channel).is_ok());
        }
        assert!(may_mark_read(&Caller::Human).is_ok() && may_mark_read(&operator).is_err());
    }

    #[test]
    fn keys_posts_and_pages_are_bounded() {
        assert!(key("a-B_9").is_ok());
        assert!(key("").is_err() && key("a b").is_err() && key(&"a".repeat(65)).is_err());
        assert_eq!(post(" hi\nthere ", false), Ok("hi\nthere".into()));
        assert!(post(" ", false).is_err() && post(&"a".repeat(8001), false).is_err());
        assert_eq!(post(" ", true), Ok(String::new()));
        assert!(post(&"a".repeat(8001), true).is_err());
        assert_eq!(page(None), Ok(50));
        assert!(page(Some(0)).is_err() && page(Some(201)).is_err());
    }

    #[test]
    fn a_description_is_one_short_line_or_nothing() {
        assert_eq!(
            channel_description("  What ships, and when "),
            Ok("What ships, and when".into())
        );
        assert_eq!(channel_description("  "), Ok(String::new()));
        let most = "é".repeat(200);
        assert_eq!(channel_description(&most), Ok(most.clone()));
        for bad in [
            format!("{most}é"),
            "a\nb".into(),
            "a\u{2028}b".into(),
            "a\tb".into(),
        ] {
            assert!(channel_description(&bad).is_err(), "description={bad:?}");
        }
    }

    #[test]
    fn general_stays() {
        assert!(check_may_rename("general", "general").is_ok());
        assert!(check_may_rename("general", "talk").is_err());
        assert!(check_may_rename("talk", "chat").is_ok());
        assert!(check_may_archive("general").is_err());
        assert!(check_may_archive("release").is_ok());
        assert!(check_takes_posts(false).is_ok() && check_takes_posts(true).is_err());
    }
}
