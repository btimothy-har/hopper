//! What the person can see of a text. They approve the words on their screen, so no others may go out.
//!
//! Everything may stand there but what shows nothing, and that may too where it changes how its neighbours look. Unicode
//! itself names what shows nothing, so that no list here has to follow its new letters and emoji.

use crate::Refusal;
use crate::text::breaks_a_line;

/// What the characters are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum For {
    /// Words that somebody reads.
    Reading,
    /// What a shell runs. There a blank is a plain space, a tab or the end of a line, as any other looks like one and
    /// is none to a shell. And nothing unseen is taken, whatever it does: a path with a joiner at its end looks like the
    /// plain one and names another.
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

/// What a screen shows nothing of: what Unicode calls `Default_Ignorable_Code_Point`, which has the places that are kept
/// for later ones, controls, and a few signs that are drawn empty or only arrange others.
fn is_unseen(c: char) -> bool {
    let is_ignorable = matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}'
        | '\u{fff0}'..='\u{fff8}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0000}'..='\u{e0fff}');
    let is_empty = matches!(c,
        '\u{2800}' | '\u{2d7f}' | '\u{fff9}'..='\u{fffc}' | '\u{13430}'..='\u{13442}' | '\u{16fe4}'
        | '\u{1bc9d}' | '\u{1d159}' | '\u{1da7f}' | '\u{1da80}');
    is_ignorable || is_empty || breaks_a_line(c)
}

/// Whether a character shows something, if only the box of one that a font does not have.
fn shows(c: char) -> bool {
    !is_unseen(c) && !c.is_whitespace()
}

fn is_blank(c: char, used: For) -> bool {
    match used {
        For::Reading => c == '\t' || c.is_whitespace() && !breaks_a_line(c),
        For::Running => matches!(c, ' ' | '\t'),
    }
}

/// A letter of a script that is written from right to left.
fn is_to_left(c: char) -> bool {
    let is_there = matches!(c,
        '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}'
        | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}');
    is_there && c.is_alphabetic()
}

/// Whether the unseen character at a place may change how its neighbours look. Of two in a row the second is none, apart
/// from the joiner behind a selector.
fn does_something(line: &[char], at: usize, is_to_left: bool) -> bool {
    let before = |by: usize| at.checked_sub(by).map(|at| line[at]);
    let after = line.get(at + 1).copied();
    let is_first = before(1).is_none_or(|c| !is_unseen(c));
    // Latin letters without a mark never join, and have no colour.
    let may_change = |c: Option<char>| c.is_some_and(|c| !c.is_ascii() && shows(c));
    match line[at] {
        JOINER if matches!(before(1), Some('\u{fe0e}' | '\u{fe0f}')) => may_change(before(2)),
        JOINER | NON_JOINER => is_first && (may_change(before(1)) || may_change(after)),
        '\u{fe0e}' | '\u{fe0f}' => {
            let is_key = matches!(before(1), Some('0'..='9' | '#' | '*')) && after == Some(KEY);
            may_change(before(1)) || is_key
        }
        // Marks of direction, and the isolates that keep a part in its own.
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2066}'..='\u{2069}' => is_first && is_to_left,
        _ => false,
    }
}

/// For each character of one line whether the person can see it, or what it does.
fn seen(line: &[char], used: For) -> Vec<bool> {
    let is_plain = |c: char| shows(c) || is_blank(c, used);
    if used == For::Running {
        return line.iter().copied().map(is_plain).collect();
    }
    let is_to_left = line.iter().copied().any(is_to_left);
    let mut seen = Vec::with_capacity(line.len());
    while let Some(&c) = line.get(seen.len()) {
        let at = seen.len();
        let is_here = |flag: &&str| flag.chars().eq(line[at..].iter().copied().take(7));
        if c == BLACK_FLAG && FLAGS.iter().any(is_here) {
            seen.extend([true; 7]);
        } else {
            seen.push(is_plain(c) || does_something(line, at, is_to_left));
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
