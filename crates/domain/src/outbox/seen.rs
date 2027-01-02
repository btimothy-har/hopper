//! What the person can see of a text. They approve the words on their screen, so no others may go out.
//!
//! The rule says what may stand there, since a list of what may not would always miss some: a character that shows
//! something, a space, or an unseen one that changes how its neighbours look.

use crate::Refusal;
use crate::text::breaks_a_line;

/// What the characters are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum For {
    /// Words that somebody reads.
    Reading,
    /// What a shell runs. There a blank is a plain space, a tab or the end of a line, as any other looks like one and is
    /// none to a shell, and nothing changes the order in which the characters are shown.
    Running,
}

const NON_JOINER: char = '\u{200c}';
const JOINER: char = '\u{200d}';
const BLACK_FLAG: char = '\u{1f3f4}';
/// What makes a key of the digit before it.
const KEY: char = '\u{20e3}';
/// England, Scotland and Wales: a black flag, with unseen letters that say whose it is. Any others show the black flag
/// alone.
const FLAGS: [&str; 3] = [
    "\u{1f3f4}\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
    "\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
    "\u{1f3f4}\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
];

/// Emoji, and the signs that a selector turns into one. What later versions of Unicode add to them is in here already.
fn is_emoji(c: char) -> bool {
    matches!(c,
        '©' | '®' | '‼' | '⁉' | '™' | 'ℹ' | 'Ⓜ' | '〰' | '〽' | '㊗' | '㊙'
        | '\u{2190}'..='\u{21ff}' | '\u{2300}'..='\u{23ff}' | '\u{25a0}'..='\u{27bf}'
        | '\u{2900}'..='\u{297f}' | '\u{2b00}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}')
}

/// Letters, marks and signs by their kind in Unicode, which nevertheless have no shape.
fn has_no_shape(c: char) -> bool {
    matches!(c,
        '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
        | '\u{2800}' | '\u{2d7f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{ffa0}' | '\u{16fe4}'
        | '\u{1bc9d}' | '\u{1d159}' | '\u{e0000}'..='\u{e0fff}')
}

/// Signs around a number or a word, which Unicode counts among its unseen controls although they are drawn.
fn is_drawn_around(c: char) -> bool {
    matches!(
        c,
        '\u{600}'
            ..='\u{605}'
                | '\u{6dd}'
                | '\u{70f}'
                | '\u{890}'
                | '\u{891}'
                | '\u{8e2}'
                | '\u{110bd}'
                | '\u{110cd}'
    )
}

/// Whether a character shows something by itself. Which ones Unicode gives a shape, the standard library knows: it
/// escapes all others. Behind another character it does not escape a mark that belongs on top of that one.
fn shows(c: char) -> bool {
    let is_printed = || {
        let behind: String = ['a', c].iter().collect();
        behind.escape_debug().eq(behind.chars())
    };
    c.is_ascii_graphic()
        || is_emoji(c)
        || is_drawn_around(c)
        || !c.is_ascii() && !c.is_whitespace() && !has_no_shape(c) && is_printed()
}

fn is_blank(c: char, used: For) -> bool {
    match used {
        For::Reading => c == '\t' || c.is_whitespace() && !breaks_a_line(c),
        For::Running => matches!(c, ' ' | '\t'),
    }
}

/// Of a script whose letters take another shape by what is beside them: Arabic and its kin, and those of India and
/// around it.
fn is_joining(c: char) -> bool {
    let is_there = matches!(c,
        '\u{600}'..='\u{109f}' | '\u{1780}'..='\u{18af}' | '\u{1900}'..='\u{1cff}'
        | '\u{a800}'..='\u{a8ff}' | '\u{a980}'..='\u{aaff}' | '\u{abc0}'..='\u{abff}'
        | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}' | '\u{10a00}'..='\u{11fff}'
        | '\u{1e900}'..='\u{1e95f}');
    is_there && shows(c)
}

/// A letter of a script that is written from right to left.
fn is_to_left(c: char) -> bool {
    let is_there = matches!(c,
        '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}'
        | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}');
    is_there && c.is_alphabetic()
}

/// Whether the unseen character at a place changes how its neighbours look. Of two in a row the second never does, apart
/// from the joiner of an emoji that has its colour.
fn does_something(line: &[char], at: usize, used: For, is_to_left: bool) -> bool {
    let before = |by: usize| at.checked_sub(by).map(|at| line[at]);
    let after = line.get(at + 1).copied();
    let is_first = before(1).is_none_or(|c| shows(c) || is_blank(c, used));
    let of_an_emoji = |by| before(by).is_some_and(is_emoji);
    match line[at] {
        JOINER | NON_JOINER if is_first && before(1).into_iter().chain(after).any(is_joining) => {
            true
        }
        JOINER => {
            let has_colour = matches!(before(1), Some('\u{fe0e}' | '\u{fe0f}'));
            of_an_emoji(if has_colour { 2 } else { 1 }) && after.is_some_and(is_emoji)
        }
        '\u{fe0e}' | '\u{fe0f}' => {
            let is_key = matches!(before(1), Some('0'..='9' | '#' | '*')) && after == Some(KEY);
            of_an_emoji(1) || is_key
        }
        '\u{61c}' | '\u{200e}' | '\u{200f}' => used == For::Reading && is_first && is_to_left,
        _ => false,
    }
}

/// For each character of one line whether the person can see it, or what it does.
fn seen(line: &[char], used: For) -> Vec<bool> {
    let is_to_left = line.iter().copied().any(is_to_left);
    let mut seen = Vec::with_capacity(line.len());
    while let Some(&c) = line.get(seen.len()) {
        let at = seen.len();
        let is_here = |flag: &&str| flag.chars().eq(line[at..].iter().copied().take(7));
        if c == BLACK_FLAG && FLAGS.iter().any(is_here) {
            seen.extend([true; 7]);
        } else {
            let is_plain = shows(c) || is_blank(c, used);
            seen.push(is_plain || does_something(line, at, used, is_to_left));
        }
    }
    seen
}

/// Refuses the first character that the person could not see, and says where it is. `what` is the field.
pub(super) fn check_seen(text: &str, used: For, what: &str) -> Result<(), Refusal> {
    for (number, line) in (1..).zip(text.split('\n')) {
        let line: Vec<char> = line.chars().collect();
        if let Some(at) = seen(&line, used).iter().position(|is_seen| !is_seen) {
            return Err(Refusal::invalid(format!(
                "{what} has U+{:04X} at line {number}, character {}, which nobody can see, or tell from a plain space: \
                 leave it out, or write a plain space",
                u32::from(line[at]),
                at + 1
            )));
        }
    }
    Ok(())
}

/// The same with something else, or nothing, in place of each character that the person could not see.
fn with_instead(text: &str, instead: Option<char>) -> String {
    let lines = text.split('\n').map(|line| {
        let line: Vec<char> = line.chars().collect();
        let all = seen(&line, For::Reading).into_iter().zip(&line);
        all.filter_map(|(is_seen, c)| if is_seen { Some(*c) } else { instead })
            .collect::<String>()
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// What the person meant to paste: they never saw what is left out. The ends of lines of other programs become plain.
pub(super) fn without_unseen(text: &str) -> String {
    let ends = ['\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}'];
    with_instead(&text.replace(ends, "\n"), None)
}

/// For what somebody else wrote and nobody here can put right: it says that there is something.
pub(super) fn with_unseen_shown(line: &str) -> String {
    with_instead(line, Some('\u{fffd}'))
}
