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
    /// What a shell runs. There a blank is a plain space, a tab or the end of a line, as any other looks like one and
    /// is none to a shell. Nothing changes the order in which the characters are shown.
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

/// The first and the last of each run of emoji.
const EMOJI: [u32; 282] = [
    0xa9, 0xa9, 0xae, 0xae, 0x203c, 0x203c, 0x2049, 0x2049, 0x2122, 0x2122, 0x2139, 0x2139, 0x2194,
    0x2199, 0x21a9, 0x21aa, 0x231a, 0x231b, 0x2328, 0x2328, 0x23cf, 0x23cf, 0x23e9, 0x23f3, 0x23f8,
    0x23fa, 0x24c2, 0x24c2, 0x25aa, 0x25ab, 0x25b6, 0x25b6, 0x25c0, 0x25c0, 0x25fb, 0x25fe, 0x2600,
    0x2604, 0x260e, 0x260e, 0x2611, 0x2611, 0x2614, 0x2615, 0x2618, 0x2618, 0x261d, 0x261d, 0x2620,
    0x2620, 0x2622, 0x2623, 0x2626, 0x2626, 0x262a, 0x262a, 0x262e, 0x262f, 0x2638, 0x263a, 0x2640,
    0x2640, 0x2642, 0x2642, 0x2648, 0x2653, 0x265f, 0x2660, 0x2663, 0x2663, 0x2665, 0x2666, 0x2668,
    0x2668, 0x267b, 0x267b, 0x267e, 0x267f, 0x2692, 0x2697, 0x2699, 0x2699, 0x269b, 0x269c, 0x26a0,
    0x26a1, 0x26a7, 0x26a7, 0x26aa, 0x26ab, 0x26b0, 0x26b1, 0x26bd, 0x26be, 0x26c4, 0x26c5, 0x26c8,
    0x26c8, 0x26ce, 0x26cf, 0x26d1, 0x26d1, 0x26d3, 0x26d4, 0x26e9, 0x26ea, 0x26f0, 0x26f5, 0x26f7,
    0x26fa, 0x26fd, 0x26fd, 0x2702, 0x2702, 0x2705, 0x2705, 0x2708, 0x270d, 0x270f, 0x270f, 0x2712,
    0x2712, 0x2714, 0x2714, 0x2716, 0x2716, 0x271d, 0x271d, 0x2721, 0x2721, 0x2728, 0x2728, 0x2733,
    0x2734, 0x2744, 0x2744, 0x2747, 0x2747, 0x274c, 0x274c, 0x274e, 0x274e, 0x2753, 0x2755, 0x2757,
    0x2757, 0x2763, 0x2764, 0x2795, 0x2797, 0x27a1, 0x27a1, 0x27b0, 0x27b0, 0x27bf, 0x27bf, 0x2934,
    0x2935, 0x2b05, 0x2b07, 0x2b1b, 0x2b1c, 0x2b50, 0x2b50, 0x2b55, 0x2b55, 0x3030, 0x3030, 0x303d,
    0x303d, 0x3297, 0x3297, 0x3299, 0x3299, 0x1f004, 0x1f004, 0x1f0cf, 0x1f0cf, 0x1f170, 0x1f171,
    0x1f17e, 0x1f17f, 0x1f18e, 0x1f18e, 0x1f191, 0x1f19a, 0x1f1e6, 0x1f1ff, 0x1f201, 0x1f202,
    0x1f21a, 0x1f21a, 0x1f22f, 0x1f22f, 0x1f232, 0x1f23a, 0x1f250, 0x1f251, 0x1f300, 0x1f321,
    0x1f324, 0x1f393, 0x1f396, 0x1f397, 0x1f399, 0x1f39b, 0x1f39e, 0x1f3f0, 0x1f3f3, 0x1f3f5,
    0x1f3f7, 0x1f4fd, 0x1f4ff, 0x1f53d, 0x1f549, 0x1f54e, 0x1f550, 0x1f567, 0x1f56f, 0x1f570,
    0x1f573, 0x1f57a, 0x1f587, 0x1f587, 0x1f58a, 0x1f58d, 0x1f590, 0x1f590, 0x1f595, 0x1f596,
    0x1f5a4, 0x1f5a5, 0x1f5a8, 0x1f5a8, 0x1f5b1, 0x1f5b2, 0x1f5bc, 0x1f5bc, 0x1f5c2, 0x1f5c4,
    0x1f5d1, 0x1f5d3, 0x1f5dc, 0x1f5de, 0x1f5e1, 0x1f5e1, 0x1f5e3, 0x1f5e3, 0x1f5e8, 0x1f5e8,
    0x1f5ef, 0x1f5ef, 0x1f5f3, 0x1f5f3, 0x1f5fa, 0x1f64f, 0x1f680, 0x1f6c5, 0x1f6cb, 0x1f6d2,
    0x1f6d5, 0x1f6df, 0x1f6e0, 0x1f6e5, 0x1f6e9, 0x1f6e9, 0x1f6eb, 0x1f6ec, 0x1f6f0, 0x1f6f0,
    0x1f6f3, 0x1f6ff, 0x1f7e0, 0x1f7ff, 0x1f90c, 0x1f93a, 0x1f93c, 0x1f945, 0x1f947, 0x1f9ff,
    0x1fa70, 0x1faff,
];
/// The first and the last of each block of letters that join.
const JOINING: [u32; 66] = [
    0x600, 0x77f, 0x7c0, 0x7ff, 0x840, 0xdff, 0x1000, 0x109f, 0x1780, 0x18af, 0x1a20, 0x1aaf,
    0x1b00, 0x1bff, 0xa800, 0xa82f, 0xa840, 0xa877, 0xa880, 0xa8ff, 0xa980, 0xa9ff, 0xaa60, 0xaa7f,
    0xaae0, 0xaaff, 0xabc0, 0xabff, 0x10a00, 0x10a5f, 0x10ac0, 0x10aff, 0x10b80, 0x10baf, 0x10d00,
    0x10d3f, 0x10f30, 0x10fdf, 0x11000, 0x110cf, 0x11100, 0x1114f, 0x11180, 0x111df, 0x11200,
    0x1124f, 0x11300, 0x114df, 0x11580, 0x1165f, 0x11680, 0x116cf, 0x11800, 0x1184f, 0x11900,
    0x1195f, 0x119a0, 0x11aaf, 0x11c00, 0x11c6f, 0x11d00, 0x11daf, 0x11f00, 0x11f5f, 0x1e900,
    0x1e95f,
];

fn is_in(c: char, runs: &[u32]) -> bool {
    let (runs, _) = runs.as_chunks();
    runs.iter()
        .any(|[first, last]| (*first..=*last).contains(&u32::from(c)))
}

/// What Unicode calls `Emoji`, apart from the digits, `#` and `*`. The places that it keeps for later emoji are in here
/// too, since the person may see one that is newer than this program.
fn is_emoji(c: char) -> bool {
    is_in(c, &EMOJI)
}

/// Letters, marks and signs by their kind in Unicode, which nevertheless have no shape.
fn has_no_shape(c: char) -> bool {
    matches!(c,
        '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
        | '\u{2800}' | '\u{2d7f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{ffa0}' | '\u{fffc}' | '\u{16fe4}'
        | '\u{13440}'..='\u{13442}' | '\u{1bc9d}' | '\u{1d159}' | '\u{1da7f}' | '\u{1da80}' | '\u{e0000}'..='\u{e0fff}')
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
        || !c.is_ascii() && !c.is_whitespace() && !has_no_shape(c) && is_printed()
        || is_drawn_around(c)
        || is_emoji(c)
}

fn is_blank(c: char, used: For) -> bool {
    match used {
        For::Reading => c == '\t' || c.is_whitespace() && !breaks_a_line(c),
        For::Running => matches!(c, ' ' | '\t'),
    }
}

/// A letter, or a mark on one, of a script whose letters take another shape by what is beside them: those that
/// Unicode gives a `Joining_Type`, such as Arabic, and those with a virama, as in India.
fn is_joining(c: char) -> bool {
    // Escaped when it stands alone, as it belongs on top of another one.
    let is_mark = || shows(c) && !is_drawn_around(c) && !c.escape_debug().eq([c]);
    is_in(c, &JOINING) && !has_no_shape(c) && (c.is_alphabetic() || is_mark())
}

/// A letter of a script that is written from right to left.
fn is_to_left(c: char) -> bool {
    let is_there = matches!(c,
        '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}'
        | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}');
    is_there && c.is_alphabetic()
}

/// Whether the unseen character at a place changes how its neighbours look. Of two in a row the second never does,
/// apart from the joiner of an emoji that has its colour.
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
