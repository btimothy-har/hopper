//! What agents do with texts in the outbox: file one or its next version, and read one. They read it as plain text.

use super::name;
use super::walkthroughs::{page, short};
use crate::answer::ApiError;
use crate::clock::day;
use crate::machine::{Machine, NoComparison};
use crate::now;
use crate::outbox::read_lines;
use crate::walkthroughs::{comments_on, read_beside};
use hopper_domain::attachments::size_words;
use hopper_domain::outbox::{
    Content, Draft, MAX_ALL, MAX_COMMAND, Remark, Stage, Standing, Told, Unsure, check,
};
use hopper_domain::walkthroughs::Side;
use hopper_domain::{Caller, Refusal, WorksiteKey, printable_line};
use hopper_engine::skills::OUTBOX_SCRIPTS;
use hopper_engine::tools::{FileOutboxText, Filing, ReadOutboxText};
use hopper_protocol::{OutboxDetail, TextVersion, read_outbox_draft};
use hopper_store::{BroughtText, NewText, NewVersion, Store};
use std::path::Path;

/// The most that is read of outbox.json. Its marks and what nobody knows take room beside what is kept.
const MAX_FILE: usize = 4 * MAX_ALL;
/// The most that is read of a script. In UTF-8 a character has up to four bytes.
const MAX_SCRIPT: usize = 4 * MAX_COMMAND;

/// What is in a text file of the agent's, or nothing when there is none.
fn words_in(path: &Path, name: &str, most: usize) -> Result<Option<String>, ApiError> {
    let too_large = |name: &str, size: u64| {
        let (size, most) = (size_words(size), size_words(most as u64));
        format!("{name} has {size}, and at most {most} are read: make it shorter")
    };
    let Some(raw) = read_beside(path, name, most, too_large)? else {
        return Ok(None);
    };
    String::from_utf8(raw).map(Some).map_err(|_| {
        let name = printable_line(name);
        ApiError::invalid(format!("{name} is not text in UTF-8: write it again"))
    })
}

/// The agent's own file, or else one of the outbox skill by its name.
fn script(folder: &Path, name: &str) -> Result<String, ApiError> {
    let own = words_in(&folder.join(name), "the `script`", MAX_SCRIPT)?;
    let ours = || {
        let found = OUTBOX_SCRIPTS.iter().find(|(one, _)| *one == name);
        found.map(|(_, script)| (*script).to_owned())
    };
    own.or_else(ours).ok_or_else(|| {
        ApiError::invalid(
            "there is no such `script`: give the name of one in the outbox skill or beside outbox.json, or the full \
             path of a file",
        )
    })
}

fn draft(folder: &Path) -> Result<Draft, ApiError> {
    if !folder.is_absolute() {
        return Err(ApiError::invalid(
            "give the full path of the folder, from the root",
        ));
    }
    let raw = words_in(&folder.join("outbox.json"), "outbox.json", MAX_FILE)?;
    let raw = raw.ok_or_else(|| {
        Refusal::invalid(
            "there is no outbox.json in that folder: write it first, or give the folder that it is in",
        )
    })?;
    let mut draft = read_outbox_draft(&raw)?;
    if let Some(name) = draft.script_name() {
        draft.add_script(&script(folder, &name)?);
    }
    Ok(draft)
}

pub(super) fn file(
    store: &Store,
    machine: &dyn Machine,
    caller: &Caller,
    worksite: &WorksiteKey,
    (wanted, key): (&FileOutboxText, &str),
) -> Result<String, ApiError> {
    let (Caller::Foreman { agent, .. } | Caller::Operator { agent, .. }) = caller else {
        return Err(Refusal::forbidden("only an agent files a text").into());
    };
    let draft = draft(&wanted.folder)?;
    let lines = draft.wanted()?;
    let found = if lines.is_empty() {
        Vec::new()
    } else {
        let read = machine
            .checkout(&store.agent(agent)?)
            .and_then(|folder| read_lines(&folder, &lines));
        read.map_err(|why| match why {
            NoComparison::Refused(refusal) => refusal.into(),
            NoComparison::Git(why) => {
                ApiError::invalid(format!("git did not give the lines of the remarks: {why}"))
            }
        })?
    };
    let content = &check(&draft, &found)?;
    let key = Some(key);
    let (filed, what) = match wanted.to {
        Filing::New(ticket) => {
            let new = NewText {
                ticket,
                content,
                key,
            };
            let filed = store.file_text(caller, &new, now())?;
            let what = filed.number.to_string();
            (filed, what)
        }
        Filing::Next(one) => {
            let new = NewVersion {
                on: one.version,
                content,
                key,
            };
            let filed = store.file_next_version(caller, worksite, one.number, &new, now())?;
            let what = format!("version {} of {}", one.version + 1, one.number);
            (filed, what)
        }
    };
    let mut said = format!(
        "Filed as {what}. It waits for the person, and you hear in ticket {} what came of it. Name {} where you tell of \
         the work.",
        filed.ticket.number, filed.number
    );
    if !content.remarks.is_empty() {
        said.push_str(
            "\n\nIts remarks are at these lines. If one is wrong, file the next version.",
        );
        for (n, one) in (1..).zip(&content.remarks) {
            said.push_str(&format!("\n{n}. {}", at_lines(one)));
        }
    }
    Ok(said)
}

/// Where a remark is, and the code there.
fn at_lines(remark: &Remark) -> String {
    let (first, last) = (remark.first, remark.last);
    let lines = match first == last {
        true => format!("line {first}"),
        false => format!("lines {first}-{last}"),
    };
    let side = match remark.side {
        Side::Now => "",
        Side::Before => " before the change",
    };
    let code = remark.code.iter().map(|line| format!("\n   {line}"));
    format!(
        "{}, {lines}{side}, at {}:{}",
        remark.path,
        short(&remark.commit),
        code.collect::<String>()
    )
}

pub(super) fn read(
    store: &Store,
    caller: &Caller,
    worksite: &WorksiteKey,
    wanted: ReadOutboxText,
) -> Result<String, ApiError> {
    let whole = store.outbox_text(caller, worksite, wanted.number, now())?;
    let newest = whole.text.standing.version;
    let version = wanted.version.unwrap_or(newest);
    let version = whole.versions.iter().find(|one| one.number == version);
    let version = version
        .ok_or_else(|| Refusal::not_found(format!("it has {newest} versions, counted from 1")))?;
    page(&shown(&whole, version), wanted.page.unwrap_or(1))
}

/// All that there is of one version, and how the text stands.
fn shown(whole: &OutboxDetail, version: &TextVersion) -> String {
    let (about, content) = (&whole.text, &version.content);
    let mut said = format!(
        "{} \"{}\", for {}\nFor ticket {} \"{}\", filed by {} on {}.\n{}\n\nVersion {} of {}, by {}.",
        about.number,
        content.title,
        content.to,
        about.ticket.number,
        about.ticket.title,
        name(&about.author),
        day(about.at),
        stands(&about.standing),
        version.number,
        about.standing.version,
        name(&version.author),
    );
    let mut part = |title: &str, words: &str| {
        if !words.trim().is_empty() {
            said.push_str(&format!("\n\n## {title}\n{}", words.trim_end()));
        }
    };
    part("Context", &content.context);
    part("Text", &content.text);
    part("Remarks", &remarks(content));
    part("Evidence", content.evidence.as_deref().unwrap_or_default());
    part("What sends it", &content.command);
    if !content.last_line {
        said.push_str("\n\nIt is sent without a last line that says who has seen it.");
    }
    if !whole.comments.is_empty() {
        said.push_str("\n\n## Comments of the person");
        for one in &whole.comments {
            let text = one.text.replace('\n', "\n   ");
            said.push_str(&format!("\n{}. {}: {text}", one.number, one.label));
        }
    }
    said
}

fn remarks(content: &Content) -> String {
    let one = |(n, one): (usize, &Remark)| {
        let mut said = format!("{n}. {}", at_lines(one));
        if let Some(other) = &one.answers {
            let text = other.text.replace('\n', "\n   ");
            said.push_str(&format!("\n   {} wrote ({}): {text}", other.who, other.id));
        }
        let text = one.text.replace('\n', "\n   ");
        said.push_str(&format!("\n   The remark: {text}"));
        said
    };
    let all = (1..).zip(&content.remarks).map(one);
    all.collect::<Vec<_>>().join("\n")
}

/// How a text stands, for an agent that may have to do something about it.
fn stands(standing: &Standing) -> String {
    let printed = |said: &str| match said {
        "" => " Its command printed nothing.".to_owned(),
        said => format!(" Its command printed:\n{said}"),
    };
    match &standing.stage {
        Stage::Waiting => "It waits for the person.".to_owned(),
        Stage::Returned { .. } => {
            "The person sent it back with comments. The next version is the answer.".to_owned()
        }
        Stage::Approved { .. } => "The person approved it, and it is about to be sent.".to_owned(),
        Stage::Sending { .. } => "It is being sent.".to_owned(),
        Stage::Sent { told, .. } => match told {
            Told::Command { said } => format!("It was sent.{}", printed(said)),
            Told::Person => "It was sent, as the person says.".to_owned(),
        },
        Stage::NotSent { told, .. } => match told {
            Told::Command { said } => format!(
                "Its command failed, which is no proof that nothing was sent. File the next version if the command was \
                 wrong, or leave it to the person.{}",
                printed(said)
            ),
            Told::Person => {
                "It was not sent, as the person says. They can still have it sent.".to_owned()
            }
        },
        Stage::Unknown { because, said, .. } => {
            let why = match because {
                Unsure::NoAnswer => "its command got no answer",
                Unsure::TookTooLong => "its command took too long and was ended",
                Unsure::CutOff => "its command was cut off",
                Unsure::Moved => "the worksite was moved while it was being sent",
            };
            format!(
                "Nobody knows whether it was sent: {why}. The person looks there first.{}",
                printed(said)
            )
        }
        Stage::Refused { why, .. } if why.is_empty() => "The person said no to it.".to_owned(),
        Stage::Refused { why, .. } => format!("The person said no to it: {why}"),
        Stage::TakenBack { .. } => "It was taken back.".to_owned(),
    }
}

/// What an agent is told of the comments that a post brought, or nothing. The post itself only says their numbers.
pub(super) fn told(brought: Option<&BroughtText>) -> String {
    let Some(brought) = brought else {
        return String::new();
    };
    let comments = brought.comments.iter();
    let comments = comments.map(|one| (one.number, one.label.as_str(), one.text.as_str()));
    comments_on(&brought.text, &brought.title, comments)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_of_the_skill_goes_by_its_name_and_one_of_the_agents_comes_first() {
        let folder = std::env::temp_dir().join(format!("script-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let (name, ours) = OUTBOX_SCRIPTS[1];
        let found = script(&folder, name).expect("ours");
        std::fs::write(folder.join(name), "cat\n").expect("write");
        let own = script(&folder, name).expect("its own");
        let missing = script(&folder, "other.sh").is_err();
        std::fs::remove_dir_all(&folder).expect("remove");
        assert_eq!(
            (found.as_str(), own.as_str(), missing),
            (ours, "cat\n", true)
        );
    }
}
