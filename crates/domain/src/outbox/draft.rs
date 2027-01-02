//! A text as an agent wrote it, and the tidy form that is made of it. What can be understood is taken. What cannot is
//! refused, in words that say where it is and what to do.

use super::going_out::without_last_line;
use super::{
    Answered, Content, MAX_ALL, MAX_CODE, MAX_COMMAND, MAX_CONTEXT, MAX_EVIDENCE, MAX_REMARK,
    MAX_REMARKS, MAX_TEXT, Remark, shortened,
};
use crate::attachments::size_words;
use crate::text::{at_most, filled};
use crate::walkthroughs::{DraftChange, NamedChange, Side, Words, file_name, line, numbers};
use crate::{Refusal, walkthroughs::CommitId};
use std::collections::BTreeSet;

const MAX_LINE: usize = 200;
/// The most of a line of code that is kept, in characters with its sign.
const MAX_CODE_LINE: usize = 500;

/// What nobody knows is passed over.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct Draft {
    pub title: Option<Words>,
    pub to: Option<Words>,
    pub context: Option<Words>,
    pub text: Option<Words>,
    /// Whose lines the remarks are at, where a remark names no change of its own.
    pub change: Option<DraftChange>,
    pub remarks: Option<Vec<DraftRemark>>,
    pub evidence: Option<Words>,
    pub command: Option<Words>,
    /// The file whose content goes after `command`. See [`Draft::add_script`].
    pub script: Option<Words>,
    /// `false` where the rules of a repository want no last line.
    pub last_line: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct DraftRemark {
    #[cfg_attr(feature = "serde", serde(alias = "file"))]
    pub path: Option<Words>,
    pub side: Option<Words>,
    /// Such as `12` or `12-14`.
    #[cfg_attr(feature = "serde", serde(alias = "line"))]
    pub lines: Option<Words>,
    pub change: Option<DraftChange>,
    pub text: Option<Words>,
    pub answers: Option<DraftAnswered>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize), serde(default))]
pub struct DraftAnswered {
    pub id: Option<Words>,
    pub who: Option<Words>,
    pub text: Option<Words>,
}

/// The lines that a remark is at, for whoever reads them from git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub change: NamedChange,
    pub path: String,
    pub side: Side,
    pub first: u32,
    pub last: u32,
}

/// What was read for a remark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The full id of the commit that the change ends at.
    pub commit: String,
    /// Each line with its sign in front, as in a diff.
    pub code: Vec<String>,
}

/// Why there is nothing for a remark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Missing {
    /// The change has no such file.
    File,
    /// The diff of the change does not have these lines on that side. `there` are those that it has of the file on that
    /// side, each run by its first and last number.
    Line { there: Vec<(u32, u32)> },
    /// The file is too large or no text, so nobody looked.
    Unread,
}

/// Every end of a line as `\n`, so that none is left that could be read as another one later.
fn plain_lines(raw: &str) -> String {
    raw.replace("\r\n", "\n").replace('\r', "\n")
}

fn joined(raw: Option<&Words>) -> String {
    let text = raw.map(|raw| raw.joined("\n\n")).unwrap_or_default();
    plain_lines(&text)
}

/// Words that will be read by others, without a last line of their own where Hopper adds one.
fn to_be_sent(raw: &str, has_last_line: bool) -> String {
    let text = plain_lines(raw);
    if has_last_line {
        without_last_line(&text).to_owned()
    } else {
        text
    }
}

fn side(raw: Option<&Words>, at: &str) -> Result<Side, Refusal> {
    let word = raw.map(|raw| raw.joined("")).unwrap_or_default();
    match word.trim().to_lowercase().as_str() {
        "" | "now" | "new" | "after" | "right" | "+" => Ok(Side::Now),
        "before" | "old" | "left" | "-" => Ok(Side::Before),
        _ => Err(Refusal::invalid(format!(
            "{at}: its `side` is `now` for a line as the file is after the change, or `before` for a removed one"
        ))),
    }
}

impl Draft {
    /// The file that it names as its `script`, for whoever reads files.
    pub fn script_name(&self) -> Option<String> {
        let name = self.script.as_ref()?.joined("");
        Some(name.trim().to_owned()).filter(|name| !name.is_empty())
    }

    /// Puts what the script says after the command, so that what runs is what the person sees.
    pub fn add_script(&mut self, content: &str) {
        let first = self.command.take().map(|raw| raw.joined("\n"));
        let parts = first.into_iter().chain([content.to_owned()]);
        self.command = Some(Words::One(parts.collect::<Vec<_>>().join("\n")));
    }

    /// The lines of each remark, in their order.
    pub fn wanted(&self) -> Result<Vec<Wanted>, Refusal> {
        let remarks = self.remarks.as_deref().unwrap_or_default();
        if remarks.len() > MAX_REMARKS {
            return Err(Refusal::invalid(format!(
                "a text has at most {MAX_REMARKS} remarks: keep those that matter most"
            )));
        }
        let wanted = |(n, raw): (u32, &DraftRemark)| {
            let at = format!("remark {n}");
            let path = raw.path.as_ref().and_then(|raw| file_name(&raw.joined("")));
            let path = path.ok_or_else(|| {
                Refusal::invalid(format!(
                    "{at} needs a `path`: that of its file, from the top of the repository"
                ))
            })?;
            let lines = raw.lines.as_ref().and_then(|raw| numbers(&raw.joined("-")));
            let fits =
                |(first, last): &(u32, u32)| *first > 0 && last >= first && last - first < MAX_CODE;
            let (first, last) = lines.filter(fits).ok_or_else(|| {
                Refusal::invalid(format!(
                    "{at} needs `lines`: the one to {MAX_CODE} lines that it is about, such as \"12\" or \"12-14\""
                ))
            })?;
            let change = raw.change.as_ref().or(self.change.as_ref());
            let change = change.filter(|one| one.to.is_some()).ok_or_else(|| {
                Refusal::invalid(format!(
                    "{at} needs a `change`, its own or that of the text, with the id of a commit in `to`: Hopper reads \
                     the lines from there"
                ))
            })?;
            let change = change
                .check()
                .map_err(|refusal| Refusal::invalid(format!("{at}: {}", refusal.message)))?;
            Ok(Wanted {
                change,
                path,
                side: side(raw.side.as_ref(), &at)?,
                first,
                last,
            })
        };
        (1..).zip(remarks).map(wanted).collect()
    }
}

/// Characters that a person does not see, or that show the others in another order.
fn is_hidden(c: char) -> bool {
    match c {
        '\n' | '\t' => false,
        '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' => true,
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}' => true,
        c => c.is_control(),
    }
}

/// What the person sees of a command has to be what runs.
fn command(raw: Option<&Words>) -> Result<String, Refusal> {
    let raw = raw.map(|raw| raw.joined("\n")).unwrap_or_default();
    let command = filled(&plain_lines(&raw), MAX_COMMAND, || {
        format!(
            "a text needs a `command` of 1 to {MAX_COMMAND} characters that sends it: it gets the text on its standard \
             input"
        )
    })?;
    if command.chars().any(is_hidden) {
        return Err(Refusal::invalid(
            "the `command` has a character that nobody can see, or that turns the others around: write it without",
        ));
    }
    Ok(command)
}

fn answered(raw: &DraftAnswered, at: &str) -> Result<Answered, Refusal> {
    let short = |raw: Option<&Words>, field: &str, what: &str| {
        let words = line(raw, MAX_LINE, &format!("{at}: `{field}` in `answers`"))?;
        if words.is_empty() {
            return Err(Refusal::invalid(format!(
                "{at}: `answers` needs `{field}`: {what}"
            )));
        }
        Ok(words)
    };
    Ok(Answered {
        id: short(
            raw.id.as_ref(),
            "id",
            "what the command finds that comment by",
        )?,
        who: short(raw.who.as_ref(), "who", "who wrote that comment")?,
        text: filled(&joined(raw.text.as_ref()), MAX_REMARK, || {
            format!(
                "{at}: `answers` needs `text`: what they wrote, in 1 to {MAX_REMARK} characters"
            )
        })?,
    })
}

/// Whether these can be the lines of a remark.
fn is_code(code: &[String], wanted: &Wanted) -> bool {
    let signs: &[char] = match wanted.side {
        Side::Now => &['+', ' '],
        Side::Before => &['-'],
    };
    u32::try_from(code.len()) == Ok(wanted.last - wanted.first + 1)
        && code.iter().all(|line| line.starts_with(signs))
}

/// The most runs of lines that a refusal names.
const NAMED_RUNS: usize = 12;

/// Which lines of a file a remark could be at, in words.
fn lines_there(there: &[(u32, u32)]) -> String {
    let mut runs: Vec<String> = there
        .iter()
        .take(NAMED_RUNS)
        .map(|(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}-{last}")
            }
        })
        .collect();
    if runs.is_empty() {
        return "On that side it has no line of that file".into();
    }
    if there.len() > NAMED_RUNS {
        runs.push("more further down".into());
    }
    format!("On that side it has of that file: {}", runs.join(", "))
}

fn nothing_read(missing: &Missing, at: &str) -> Refusal {
    Refusal::invalid(match missing {
        Missing::File => format!(
            "{at}: its `change` has no file with that `path`: write the path from the top of the repository, as the \
             file is called at the end of the change"
        ),
        Missing::Line { there } => format!(
            "{at}: its `lines` are not in the diff of its `change` on that `side`, and a remark can only be at lines \
             that are. {}. `now` counts the file after the change, and `before` has removed lines only. Where the \
             change has several commits, name in `from` what it is compared with",
            lines_there(there)
        ),
        Missing::Unread => format!(
            "{at}: its lines cannot be shown, since the file is too large or no text: say it in the `text` instead"
        ),
    })
}

fn remark(
    raw: &DraftRemark,
    wanted: Wanted,
    found: &Result<Found, Missing>,
    has_last_line: bool,
    at: &str,
) -> Result<Remark, Refusal> {
    let found = found
        .as_ref()
        .map_err(|missing| nothing_read(missing, at))?;
    if !is_code(&found.code, &wanted) {
        return Err(nothing_read(&Missing::Line { there: Vec::new() }, at));
    }
    let text = to_be_sent(&joined(raw.text.as_ref()), has_last_line);
    Ok(Remark {
        commit: found.commit.clone(),
        code: found
            .code
            .iter()
            .map(|line| shortened(line, MAX_CODE_LINE))
            .collect(),
        text: filled(&text, MAX_REMARK, || {
            format!(
                "{at} needs a `text` of 1 to {MAX_REMARK} characters: what it says at these lines"
            )
        })?,
        answers: raw
            .answers
            .as_ref()
            .map(|raw| answered(raw, at))
            .transpose()?,
        path: wanted.path,
        side: wanted.side,
        first: wanted.first,
        last: wanted.last,
    })
}

impl Content {
    /// What is kept of it, in bytes.
    fn size(&self) -> usize {
        let remark = |one: &Remark| {
            let code = one.code.iter().map(String::len).sum::<usize>();
            let answers = one.answers.as_ref();
            let answers = answers.map_or(0, |one| one.id.len() + one.who.len() + one.text.len());
            one.path.len() + one.commit.len() + code + one.text.len() + answers
        };
        [
            &self.title,
            &self.to,
            &self.context,
            &self.text,
            &self.command,
        ]
        .map(String::len)
        .iter()
        .sum::<usize>()
            + self.evidence.as_ref().map_or(0, String::len)
            + self.remarks.iter().map(remark).sum::<usize>()
    }

    /// Ends the making of a version, by an agent or by the person.
    fn fitting(self) -> Result<Self, Refusal> {
        if self.text.is_empty() && self.remarks.is_empty() {
            return Err(Refusal::invalid(
                "there is nothing to send: it needs a `text`, or `remarks` at lines of code",
            ));
        }
        let size = self.size();
        if size > MAX_ALL {
            return Err(Refusal::invalid(format!(
                "the text has {} with its context and its remarks. At most {} are kept: make it shorter",
                size_words(size as u64),
                size_words(MAX_ALL as u64)
            )));
        }
        Ok(self)
    }
}

/// The commits of the remarks that answer nobody, each once. What answers somebody stands where they wrote.
pub(super) fn remarks_at(remarks: &[Remark]) -> impl Iterator<Item = &str> {
    let own = remarks.iter().filter(|one| one.answers.is_none());
    let commits: BTreeSet<&str> = own.map(|one| one.commit.as_str()).collect();
    commits.into_iter()
}

/// Makes the tidy form of a text, or says what has to be put right. `found` has what was read for each of
/// [`Draft::wanted`], in the same order.
pub fn check(draft: &Draft, found: &[Result<Found, Missing>]) -> Result<Content, Refusal> {
    let needed = |raw: Option<&Words>, field: &str, what: &str| {
        let words = line(raw, MAX_LINE, &format!("the `{field}` of a text"))?;
        if words.is_empty() {
            return Err(Refusal::invalid(format!("a text needs `{field}`: {what}")));
        }
        Ok(words)
    };
    let title = needed(
        draft.title.as_ref(),
        "title",
        "one line that says what it is, such as \"Review of pull request 63\"",
    )?;
    let to = needed(
        draft.to.as_ref(),
        "to",
        "the person whom it is for, or else the place, such as \"GitHub, issue 57\"",
    )?;
    let context = filled(&joined(draft.context.as_ref()), MAX_CONTEXT, || {
        format!(
            "a text needs a `context` of 1 to {MAX_CONTEXT} characters: first a sentence on what the text is for, and \
             then what the person has to know to judge it"
        )
    })?;
    let last_line = draft.last_line.unwrap_or(true);
    let text = to_be_sent(&joined(draft.text.as_ref()), last_line);
    let text = at_most(&text, MAX_TEXT, || {
        format!("the `text` has at most {MAX_TEXT} characters: make it shorter")
    })?;
    let evidence = at_most(&joined(draft.evidence.as_ref()), MAX_EVIDENCE, || {
        format!(
            "the `evidence` has at most {MAX_EVIDENCE} characters: a few lines with links are enough"
        )
    })?;
    let drafts = draft.remarks.as_deref().unwrap_or_default();
    let mut remarks = Vec::new();
    for (at, (raw, wanted)) in drafts.iter().zip(draft.wanted()?).enumerate() {
        let found = found.get(at).unwrap_or(&Err(Missing::Unread));
        remarks.push(remark(
            raw,
            wanted,
            found,
            last_line,
            &format!("remark {}", at + 1),
        )?);
    }
    if remarks_at(&remarks).count() > 1 {
        return Err(Refusal::invalid(
            "the `remarks` that answer nobody are at more than one commit: they go out together, so give them the same \
             `change`, or file a text for each",
        ));
    }
    Content {
        title,
        to,
        context,
        text,
        remarks,
        evidence: Some(evidence).filter(|words| !words.is_empty()),
        command: command(draft.command.as_ref())?,
        last_line,
    }
    .fitting()
}

/// Whether the rules would make the same of it again, for one that is about to be kept or comes from elsewhere.
pub fn is_sound(content: &Content) -> bool {
    let words = |text: &str| Some(Words::One(text.to_owned()));
    let remark = |one: &Remark| DraftRemark {
        path: words(&one.path),
        side: words(one.side.as_str()),
        lines: words(&format!("{}-{}", one.first, one.last)),
        change: Some(DraftChange {
            to: words(&one.commit),
            ..DraftChange::default()
        }),
        text: words(&one.text),
        answers: one.answers.as_ref().map(|one| DraftAnswered {
            id: words(&one.id),
            who: words(&one.who),
            text: words(&one.text),
        }),
    };
    let draft = Draft {
        title: words(&content.title),
        to: words(&content.to),
        context: words(&content.context),
        text: words(&content.text),
        change: None,
        remarks: Some(content.remarks.iter().map(remark).collect()),
        evidence: content.evidence.as_deref().and_then(words),
        command: words(&content.command),
        script: None,
        last_line: Some(content.last_line),
    };
    let found = |one: &Remark| {
        Ok(Found {
            commit: one.commit.clone(),
            code: one.code.clone(),
        })
    };
    let found: Vec<_> = content.remarks.iter().map(found).collect();
    content
        .remarks
        .iter()
        .all(|one| CommitId::is_full(&one.commit))
        && check(&draft, &found).is_ok_and(|again| again == *content)
}

/// The version that the person makes of one: their words for the text, and for the remarks that they name by number, from
/// 1. A remark without words is left out. `None` when nothing is different.
pub fn edited(
    content: &Content,
    text: &str,
    remarks: &[(u32, String)],
) -> Result<Option<Content>, Refusal> {
    let mut next = content.clone();
    next.text = at_most(&to_be_sent(text, content.last_line), MAX_TEXT, || {
        format!("a text has at most {MAX_TEXT} characters: make it shorter")
    })?;
    for (number, words) in remarks {
        let at = usize::try_from(*number)
            .ok()
            .and_then(|at| at.checked_sub(1));
        let one = at.and_then(|at| next.remarks.get_mut(at)).ok_or_else(|| {
            Refusal::invalid("there is no such remark in this version: read it again")
        })?;
        one.text = at_most(&to_be_sent(words, content.last_line), MAX_REMARK, || {
            format!("a remark has at most {MAX_REMARK} characters: make it shorter")
        })?;
    }
    next.remarks.retain(|one| !one.text.is_empty());
    if next.text.is_empty() && next.remarks.is_empty() {
        return Err(Refusal::invalid(
            "nothing would be left to send: say no to the text instead",
        ));
    }
    let next = next.fitting()?;
    Ok((next != *content).then_some(next))
}
