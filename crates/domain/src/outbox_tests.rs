use super::*;
use crate::walkthroughs::{DraftChange, Words};
use crate::{AgentId, FloorId, JobId, RefusalKind, WorksiteKey};

fn words(text: &str) -> Option<Words> {
    Some(Words::One(text.into()))
}

fn commit(digit: &str) -> String {
    digit.repeat(40)
}

fn change(to: &str) -> Option<DraftChange> {
    Some(DraftChange {
        to: words(to),
        ..DraftChange::default()
    })
}

fn plain() -> Draft {
    Draft {
        title: words("Reply to Mika"),
        to: words("GitHub, issue 57"),
        context: words("This says no for this year. It was decided in #12."),
        text: words("Hello Mika,\n\nWe will not ship to the islands this year."),
        command: words("gh issue comment 57 --repo a/b --body-file -"),
        ..Draft::default()
    }
}

/// One remark of its own, and one that answers somebody at another commit.
fn with_remarks() -> (Draft, Vec<Result<Found, Missing>>) {
    let draft = Draft {
        change: change("aaaa"),
        remarks: Some(vec![
            DraftRemark {
                path: words("src/stock.ts"),
                lines: words("14-15"),
                text: words("This breaks for a tea that was never there."),
                ..DraftRemark::default()
            },
            DraftRemark {
                path: words("./src/merge.ts"),
                side: words("Before"),
                lines: Some(Words::Number(22)),
                change: change("bbbb"),
                text: words("Done."),
                answers: Some(DraftAnswered {
                    id: words("T_1"),
                    who: words("Nora Lind"),
                    text: words("Is this needed?"),
                }),
            },
        ]),
        ..plain()
    };
    let found = |digit: &str, code: &[&str]| {
        Ok(Found {
            commit: commit(digit),
            code: code.iter().map(|line| (*line).to_owned()).collect(),
        })
    };
    let found = vec![found("a", &["+  a", "   b"]), found("b", &["-old"])];
    (draft, found)
}

fn content() -> Content {
    let (draft, found) = with_remarks();
    check(&draft, &found).expect("is taken")
}

fn refused<T: std::fmt::Debug>(result: Result<T, Refusal>) -> String {
    result.expect_err("is refused").message
}

#[test]
fn what_an_agent_wrote_loosely_gets_one_tidy_form() {
    let (mut draft, found) = with_remarks();
    draft.title = words("  Review of\npull request 63 ");
    draft.text = words("Thank you.\r\n\r\n[posted by an AI agent, without human review]\n");
    draft.evidence = words(" ");
    let made = check(&draft, &found).expect("is taken");
    assert_eq!(made.title, "Review of pull request 63");
    assert_eq!(made.text, "Thank you.");
    assert_eq!(made.evidence, None);
    assert!(made.last_line);
    let [first, second] = &made.remarks[..] else {
        panic!("two remarks")
    };
    assert_eq!((first.side, first.first, first.last), (Side::Now, 14, 15));
    assert_eq!((&first.commit, &first.code[0][..]), (&commit("a"), "+  a"));
    assert_eq!(second.path, "src/merge.ts");
    assert_eq!(
        (second.side, second.first, second.last),
        (Side::Before, 22, 22)
    );
    assert_eq!(second.commit, commit("b"));
    assert_eq!(second.answers.as_ref().expect("answers").id, "T_1");
}

#[test]
fn a_remark_without_a_change_of_its_own_is_at_that_of_the_text() {
    let (draft, _) = with_remarks();
    let wanted = draft.wanted().expect("is clear");
    let ends: Vec<_> = wanted.iter().map(|one| one.change.to.as_str()).collect();
    assert_eq!(ends, ["aaaa", "bbbb"]);
}

/// What is kept is held against the rules again before it is kept, and when a worksite moves.
#[test]
fn whatever_is_taken_is_taken_again_as_it_is() {
    let odd = [
        " a ",
        "a  b",
        "\ta\n\nb ",
        "a\u{1}b",
        "\u{85}a\u{2028}b",
        "\u{202e}a",
        "\u{a0}a",
        "./ a",
        "a\r\nb",
        "a\r",
        "a\r\r\nb",
        "a\r\r\r\nb",
        "1",
        "a\n[posted by an AI agent, x]",
        "a\n[posted by an AI agent, x]\n[posted by an AI agent, y]",
    ];
    let mut taken = 0;
    for one in odd {
        for (last_line, has_path) in [(None, false), (Some(false), false), (None, true)] {
            let (mut draft, mut found) = with_remarks();
            draft.title = words(one);
            draft.to = words(one);
            draft.context = words(one);
            draft.text = words(one);
            draft.evidence = words(one);
            draft.last_line = last_line;
            let remark = &mut draft.remarks.as_mut().expect("remarks")[1];
            if has_path {
                remark.path = words(one);
            }
            remark.text = words(one);
            remark.answers = Some(DraftAnswered {
                id: words(one),
                who: words(one),
                text: words(one),
            });
            found[1] = Ok(Found {
                commit: commit("b"),
                code: vec![format!("-{}{one}", "é".repeat(600))],
            });
            if let Ok(made) = check(&draft, &found) {
                taken += 1;
                assert!(is_sound(&made), "{one:?}: {made:?}");
            }
        }
    }
    assert!(taken > odd.len(), "only {taken} were taken");
    let broken = |change: fn(&mut Content)| {
        let mut made = content();
        change(&mut made);
        is_sound(&made)
    };
    assert!(broken(|_| {}));
    assert!(!broken(|one| one.title = String::new()));
    assert!(!broken(|one| one.remarks[0].commit = "aaaa".into()));
    assert!(!broken(|one| one.remarks[0].last = 20));
    assert!(!broken(|one| one.remarks[0].code[0] = "-gone".into()));
}

#[test]
fn what_is_refused_says_where_it_is_and_what_to_do() {
    type Change = fn(&mut Draft);
    fn second(draft: &mut Draft) -> &mut DraftRemark {
        &mut draft.remarks.as_mut().expect("remarks")[1]
    }
    let cases: &[(Change, &str)] = &[
        (|d| d.title = None, "a text needs `title`"),
        (|d| d.to = words(" "), "a text needs `to`"),
        (|d| d.context = None, "a text needs a `context`"),
        (|d| d.command = None, "a text needs a `command`"),
        (
            |d| d.command = words("send \u{202e}secret"),
            "nobody can see",
        ),
        (
            |d| d.command = words("send\u{200b} secret"),
            "nobody can see",
        ),
        (
            |d| d.command = words("send \u{1b}[8msecret"),
            "nobody can see",
        ),
        (
            |d| d.text = words(&"secret".repeat(MAX_TEXT)),
            "make it shorter",
        ),
        (
            |d| d.evidence = words(&"secret".repeat(MAX_EVIDENCE)),
            "a few lines with links",
        ),
        (
            |d| second(d).path = words("../secret"),
            "remark 2 needs a `path`",
        ),
        (
            |d| second(d).lines = words("secret"),
            "remark 2 needs `lines`",
        ),
        (|d| second(d).lines = words("0"), "remark 2 needs `lines`"),
        (|d| second(d).lines = words("5-4"), "remark 2 needs `lines`"),
        (|d| second(d).lines = words("5-8"), "the one to 3 lines"),
        (
            |d| second(d).side = words("secret"),
            "remark 2: its `side` is",
        ),
        (|d| second(d).text = None, "remark 2 needs a `text`"),
        (
            |d| second(d).change = change("secret"),
            "remark 2: `to` in `change` has to be the id of a commit",
        ),
        (
            |d| {
                d.change = None;
                second(d).change = None;
            },
            "remark 1 needs a `change`",
        ),
        (
            |d| {
                second(d).answers = Some(DraftAnswered {
                    who: words("secret"),
                    ..DraftAnswered::default()
                })
            },
            "remark 2: `answers` needs `id`",
        ),
        (
            |d| d.remarks = Some(vec![DraftRemark::default(); MAX_REMARKS + 1]),
            "at most 50 remarks",
        ),
    ];
    for (change, said) in cases {
        let (mut draft, found) = with_remarks();
        change(&mut draft);
        let refusal = refused(check(&draft, &found));
        assert!(refusal.contains(said), "{refusal}");
        assert!(!refusal.contains("secret"), "{refusal}");
    }

    let empty = Draft {
        text: None,
        ..plain()
    };
    assert!(refused(check(&empty, &[])).contains("there is nothing to send"));
    let (mut large, mut found) = with_remarks();
    let one = DraftRemark {
        text: words(&"漢".repeat(MAX_REMARK)),
        ..large.remarks.as_ref().expect("remarks")[0].clone()
    };
    large.remarks = Some(vec![one; 30]);
    found = vec![found.swap_remove(0); 30];
    assert!(refused(check(&large, &found)).contains("At most 512 KB"));
}

/// Each field of words that an agent writes, by its name in a refusal. The command is not among them.
type Field = (&'static str, fn(&mut Draft, &str));

fn fields() -> Vec<Field> {
    fn second(draft: &mut Draft) -> &mut DraftRemark {
        &mut draft.remarks.as_mut().expect("remarks")[1]
    }
    fn answers(draft: &mut Draft) -> &mut DraftAnswered {
        second(draft).answers.as_mut().expect("answers")
    }
    vec![
        ("the `title` of a text", |d, raw| d.title = words(raw)),
        ("the `to` of a text", |d, raw| d.to = words(raw)),
        ("the `context`", |d, raw| d.context = words(raw)),
        ("the `text`", |d, raw| d.text = words(raw)),
        ("the `evidence`", |d, raw| d.evidence = words(raw)),
        ("remark 2: its `path`", |d, raw| second(d).path = words(raw)),
        ("remark 2: its `text`", |d, raw| second(d).text = words(raw)),
        ("remark 2: `id` in `answers`", |d, raw| {
            answers(d).id = words(raw)
        }),
        ("remark 2: `who` in `answers`", |d, raw| {
            answers(d).who = words(raw)
        }),
        ("remark 2: `text` in `answers`", |d, raw| {
            answers(d).text = words(raw)
        }),
    ]
}

/// What is taken of a draft with these words in one field.
fn with(set: fn(&mut Draft, &str), raw: &str) -> Result<Content, Refusal> {
    let (mut draft, found) = with_remarks();
    set(&mut draft, raw);
    check(&draft, &found)
}

/// Nobody sees these, whatever is beside them.
const UNSEEN: &[char] = &[
    '\0',
    '\u{1b}',
    '\u{7f}',
    '\u{9b}',
    '\u{ad}',
    '\u{34f}',
    '\u{115f}',
    '\u{1160}',
    '\u{17b4}',
    '\u{180b}',
    '\u{180e}',
    '\u{200b}',
    '\u{2028}',
    '\u{202a}',
    '\u{202e}',
    '\u{2060}',
    '\u{2063}',
    '\u{2066}',
    '\u{2069}',
    '\u{2800}',
    '\u{3164}',
    '\u{fe00}',
    '\u{feff}',
    '\u{ffa0}',
    '\u{fffb}',
    '\u{1d159}',
    '\u{1d173}',
    '\u{e0100}',
    '\u{e0101}',
    '\u{e01ef}',
    '\u{fffc}',
    '\u{13441}',
    '\u{13442}',
    '\u{1da7f}',
];

#[test]
fn what_nobody_can_see_is_refused_in_every_field_with_its_place() {
    let tags = ('\u{e0000}'..='\u{e007f}').filter(|c| u32::from(*c) % 16 == 1);
    // Behind a letter these two do nothing.
    let others = ['\u{200d}', '\u{fe0f}'].into_iter().chain(tags);
    let unseen: Vec<char> = UNSEEN.iter().copied().chain(others).collect();
    let mut all = fields();
    all.push(("the `command`", |d, raw| d.command = words(raw)));
    for (field, set) in all {
        for c in &unseen {
            let is_path = field.contains("path");
            let first = if is_path { "" } else { "kestrel\n" };
            let refusal = refused(with(set, &format!("{first}kest{c}rel")));
            let line = if is_path { 1 } else { 2 };
            let wanted = format!(
                "{field} has U+{:04X} at line {line}, character 5,",
                u32::from(*c)
            );
            assert!(refusal.starts_with(&wanted), "{refusal}");
            assert!(!refusal.contains("kest"), "{refusal}");
        }
    }
}

/// A selector, a joiner, a mark of direction or a tag where it does nothing could spell a message.
#[test]
fn what_changes_nothing_beside_it_is_refused() {
    for raw in [
        "a\u{fe0f}b",
        "1\u{fe0f}",
        "❤\u{fe0f}\u{fe0f}",
        "😀\u{e0101}",
        "a\u{200d}b",
        "a\u{200c}b",
        "می\u{200c}\u{200c}شود",
        "a\u{200e}b",
        "a\u{200f}b",
        "שלום\na\u{200f}",
        "שלום\u{200f}\u{200e}",
        "שלום\u{202e}",
        "a \u{2066}b\u{2069}",
        "🏴\u{e0068}\u{e0069}\u{e007f}",
        "🏴\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}",
        "😀\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
    ] {
        let refusal = refused(with(|d, raw| d.text = words(raw), raw));
        assert!(
            refusal.starts_with("the `text` has U+"),
            "{raw:?}: {refusal}"
        );
        let refusal = refused(with(|d, raw| d.command = words(raw), raw));
        assert!(
            refusal.starts_with("the `command` has U+"),
            "{raw:?}: {refusal}"
        );
    }
}

/// Honest words with characters that nobody sees by themselves.
const HONEST: &[&str] = &[
    "Plain, with “quotes”, a – dash and é, and a mark of its own: e\u{301}.",
    "👩\u{200d}👩\u{200d}👧\u{200d}👦 👩🏽\u{200d}⚕\u{fe0f} ❤\u{fe0f}\u{200d}🔥 🙂\u{200d}↔\u{fe0f} 👍🏿",
    "☎\u{fe0e} 1\u{fe0f}\u{20e3}",
    "🇯🇵🇧🇷 🏳\u{fe0f}\u{200d}🌈 🏴\u{200d}☠\u{fe0f}",
    "🏴\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}\
     🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}\
     🏴\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
    "این را نمی\u{200c}خواهیم، PDF\u{200c}ها در سال ۱۴۰۵ ه\u{200d}. ش.",
    "السلام عليكم، شكرًا لك ۝",
    "क\u{94d}\u{200d}ष और क\u{94d}\u{200c}ष, नमस्ते",
    "𑐎\u{11442}\u{200d}𑐎 ᯂ\u{200c}ᯂ",
    // A private sign, a mark and an emoji of later versions, and a place that has none yet.
    "\u{f8ff} ب\u{10efc} \u{1fae9} \u{1faff}",
    "→\u{fe0f} ✓\u{fe0e}",
    "ශ\u{dca}\u{200d}රී ලංකා",
    "葛飾区の件、ありがとうございます。「はい」",
    "한국어, Ελληνικά, Русский, ไทย, ខ្មែរ, አማርኛ",
];

/// The same, which only somebody who reads needs.
const HONEST_TO_READ: &[&str] = &[
    "אני כותב C++\u{200e} ו־C#\u{200e}!\u{200f}",
    "הקובץ \u{2068}a.txt!\u{2069} נמחק, \u{2066}C++\u{2069}.",
    "Vraiment\u{202f}? «\u{a0}Oui\u{a0}»",
    "東京\u{3000}大阪",
];

#[test]
fn honest_words_of_any_language_are_taken_as_they_are() {
    for raw in HONEST.iter().chain(HONEST_TO_READ) {
        // What is one line has plain spaces.
        let plain = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        for (field, set) in fields() {
            let made = with(set, raw).unwrap_or_else(|no| panic!("{field}: {}", no.message));
            assert!(is_sound(&made), "{field}: {raw}");
            let kept = [
                &made.title,
                &made.to,
                &made.context,
                &made.text,
                &made.remarks[1].path,
                &made.remarks[1].text,
            ];
            let answers = made.remarks[1].answers.as_ref().expect("answers");
            let theirs = [&answers.id, &answers.who, &answers.text];
            let mut all = kept.into_iter().chain(theirs).chain(&made.evidence);
            assert!(all.any(|one| one == raw || *one == plain), "{field}: {raw}");
        }
    }
}

#[test]
fn a_command_holds_words_of_any_language_but_no_blank_that_a_shell_does_not_know() {
    let set: fn(&mut Draft, &str) = |d, raw| d.command = words(raw);
    for raw in [
        HONEST[0],
        "🇯🇵 👍🏿 السلام عليكم، شكرًا لك ۝",
        "नमस्ते 葛飾区の件、「はい」 한국어, Ελληνικά, ไทย, ខ្មែរ",
    ] {
        let command = format!("set -eu\n\tgit commit -m '{raw}'");
        let made = with(set, &command).expect("is taken");
        assert_eq!(made.command, command);
        assert!(is_sound(&made), "{raw}");
    }
    // Nothing unseen, also where it does something: this looks like the plain path and names another.
    let other = "rm -r داده\u{200c}/";
    let joined = "👩\u{200d}👧 ❤\u{fe0f}";
    let flag = "🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}";
    for raw in [other, joined, flag].iter().chain(HONEST_TO_READ) {
        assert!(refused(with(set, raw)).starts_with("the `command` has U+"));
    }
    let refusal = refused(with(set, "send\u{a0}--to 63"));
    assert!(
        refusal.contains("U+00A0 at line 1, character 5"),
        "{refusal}"
    );
    assert!(refusal.contains("write a plain space"), "{refusal}");
}

#[test]
fn what_the_person_pasted_without_seeing_it_is_left_out() {
    let old = content();
    for c in UNSEEN.iter().chain(&['\u{e0041}', '\u{200d}', '\u{fe0f}']) {
        // The end of a line in other programs stays one.
        let instead = if *c == '\u{2028}' { "\n" } else { "" };
        let pasted = format!("No{c}t this{c} year.");
        let wanted = format!("No{instead}t this{instead} year.");
        let new = edited(&old, &pasted, &[(2, pasted.clone())]);
        let new = new.expect("is taken").expect("is new");
        assert_eq!((&new.text, &new.remarks[1].text), (&wanted, &wanted));
        assert!(is_sound(&new), "{c:?}");
        let same = edited(&old, &format!("{c}{}{c}", old.text), &[]);
        assert_eq!(same, Ok(None), "{c:?}");
    }
    for raw in HONEST.iter().chain(HONEST_TO_READ) {
        let new = edited(&old, raw, &[]).expect("is taken").expect("is new");
        assert_eq!(new.text, *raw);
    }
    // What is left is whole, also where something stood between two that belong together.
    for raw in [
        "😀\u{200b}\u{200d}😀",
        "ا\u{200c}\u{200b}\u{200c}ب",
        "🏴\u{e0067}\u{200b}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
        "x\n[posted by an\u{200b} AI agent, x]",
    ] {
        let new = edited(&old, raw, &[]).expect("is taken").expect("is new");
        assert!(is_sound(&new), "{raw:?}: {:?}", new.text);
        assert!(!new.text.contains("posted"), "{:?}", new.text);
    }
}

/// A review may be about just such a line, and who files it cannot change what a commit holds.
#[test]
fn a_line_of_code_shows_that_it_has_something_that_nobody_can_see() {
    let (draft, mut found) = with_remarks();
    let long = format!(
        "-{}🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
        "x".repeat(495)
    );
    for (line, wanted) in [
        (
            "-if a\u{202e}b\u{2066} {",
            "-if a\u{fffd}b\u{fffd} {".to_owned(),
        ),
        ("-\t\u{1b}[8m", "-\t\u{fffd}[8m".to_owned()),
        (
            "-'می\u{200c}شود' ❤\u{fe0f}",
            "-'می\u{200c}شود' ❤\u{fe0f}".to_owned(),
        ),
        // It is cut in the flag, whose letters then belong to none.
        (
            long.as_str(),
            format!("-{}🏴\u{fffd}\u{fffd}…", "x".repeat(495)),
        ),
    ] {
        found[1] = Ok(Found {
            commit: commit("b"),
            code: vec![line.to_owned()],
        });
        let made = check(&draft, &found).expect("is taken");
        assert_eq!(made.remarks[1].code, [wanted]);
        assert!(is_sound(&made), "{line:?}");
    }
}

#[test]
fn remarks_that_answer_nobody_are_at_one_commit() {
    let (mut draft, found) = with_remarks();
    let made = check(&draft, &found).expect("one of them answers");
    assert_eq!(going_out(&made, false).commit, Some(commit("a")));
    draft.remarks.as_mut().expect("remarks")[1].answers = None;
    assert!(refused(check(&draft, &found)).contains("give them the same `change`"));
    draft.remarks.as_mut().expect("remarks").clear();
    let made = check(&draft, &[]).expect("is taken");
    assert_eq!(going_out(&made, false).commit, None);
}

#[test]
fn a_change_without_its_end_is_told_what_a_text_needs() {
    let (mut draft, found) = with_remarks();
    draft.change = Some(DraftChange::default());
    let refusal = refused(check(&draft, &found));
    assert!(
        refusal.starts_with("remark 1 needs a `change`"),
        "{refusal}"
    );
    assert!(!refusal.contains("leave"), "{refusal}");
}

#[test]
fn whatever_ends_its_lines_the_persons_version_is_sound() {
    for text in ["x\ry", "x\r\ny", "x\r\r\ny", "x\r\r\r\ny"] {
        let new = edited(&content(), text, &[(1, text.into())]);
        let new = new.expect("is taken").expect("is new");
        assert!(is_sound(&new), "{text:?}");
        assert!(!new.text.contains('\r'), "{text:?}");
    }
}

#[test]
fn a_remark_whose_lines_were_not_read_is_refused_with_the_reason() {
    for (missing, said) in [
        (
            Missing::File,
            "remark 2: its `change` has no file with that `path`",
        ),
        (
            Missing::Line {
                there: vec![(3, 9), (40, 40)],
            },
            "remark 2: its `lines` are not in the diff of its `change` on that `side`, and a remark can only be at \
             lines that are. On that side it has of that file: 3-9, 40.",
        ),
        (Missing::Unread, "remark 2: its lines cannot be shown"),
    ] {
        let (draft, mut found) = with_remarks();
        found[1] = Err(missing);
        let refusal = refused(check(&draft, &found));
        assert!(refusal.starts_with(said), "{refusal}");
    }
    let (draft, mut found) = with_remarks();
    found.pop();
    assert!(check(&draft, &found).is_err(), "nothing was read for one");
}

#[test]
fn the_list_shows_the_first_sentence_of_the_context() {
    for (context, wanted) in [
        ("This says no. It was decided.", "This says no."),
        ("## For [Mika](https://a.example/b.c)!\n\nMore", "For Mika!"),
        (
            "\n> **Ships** in\nversion 2.4 today",
            "Ships in version 2.4 today",
        ),
        ("An [open bracket. Then", "An [open bracket."),
        ("[a](b", "[a](b"),
        ("Was it `sent`? Yes", "Was it sent?"),
    ] {
        assert_eq!(purpose(context), wanted, "{context:?}");
    }
    assert_eq!(purpose(&"é".repeat(400)).chars().count(), MAX_PURPOSE);
}

#[test]
fn the_persons_version_has_other_words_and_nothing_else() {
    let old = content();
    assert_eq!(edited(&old, &old.text, &[]), Ok(None));
    assert_eq!(
        edited(
            &old,
            &format!(" {}\r\n", old.text),
            &[(1, old.remarks[0].text.clone())]
        ),
        Ok(None)
    );

    let new = edited(&old, "Hello", &[(2, "Not yet.".into())]);
    let new = new.expect("is taken").expect("is new");
    let mut wanted = old.clone();
    wanted.text = "Hello".into();
    wanted.remarks[1].text = "Not yet.".into();
    assert_eq!(new, wanted);

    let less = edited(&old, "", &[(1, " ".into())])
        .expect("is taken")
        .expect("is new");
    assert_eq!(less.remarks, [old.remarks[1].clone()]);
    assert!(is_sound(&less));

    let nothing = edited(&old, "", &[(1, String::new()), (2, String::new())]);
    assert!(refused(nothing).contains("say no to the text instead"));
    for number in [0, 3] {
        assert!(refused(edited(&old, "a", &[(number, "b".into())])).contains("no such remark"));
    }
}

#[test]
fn the_last_line_says_what_is_true_of_the_version() {
    let both = content();
    let out = going_out(&both, false);
    assert_eq!(out.text, format!("{}\n\n{AFTER_REVIEW}", both.text));
    assert_eq!(out.remarks, both.remarks);
    assert!(going_out(&both, true).text.ends_with(AFTER_EDITS));

    // Each answer stands alone under its comment.
    let answers = Content {
        text: String::new(),
        ..content()
    };
    let out = going_out(&answers, true);
    assert_eq!(out.text, "");
    assert_eq!(out.remarks[1].text, format!("Done.\n\n{AFTER_EDITS}"));

    let without = Content {
        last_line: false,
        ..content()
    };
    let out = going_out(&without, false);
    assert_eq!((out.text, out.remarks), (without.text, without.remarks));
}

#[test]
fn a_comment_is_about_lines_of_the_text_or_a_remark() {
    let one = content();
    let text = |first, last| Place::Text { first, last };
    let remark = |number| Place::Remark { number };
    for (place, said) in [
        (text(1, 1), "Version 2, line 1 \"Hello Mika,\""),
        (
            text(2, 3),
            "Version 2, lines 2-3 \"We will not ship to the islands this year.\"",
        ),
        (
            remark(1),
            "Version 2, remark 1 at src/stock.ts, lines 14-15",
        ),
        (remark(2), "Version 2, remark 2 at src/merge.ts, line 22"),
    ] {
        assert_eq!(check_place(place, &one), Ok(()));
        assert_eq!(label(place, 2, &one), said);
    }
    for place in [
        text(0, 1),
        text(2, 2),
        text(3, 2),
        text(1, 4),
        text(4, 4),
        remark(0),
        remark(3),
    ] {
        assert!(
            refused(check_place(place, &one)).contains("choose the place there"),
            "{place:?}"
        );
    }
}

// What can happen to a text.

const NOW: i64 = 1_000_000;

fn stages() -> Vec<Stage> {
    let told = || Told::Command { said: "no".into() };
    vec![
        Stage::Waiting,
        Stage::Returned { at: 1 },
        Stage::Approved { at: NOW - STOP_FOR },
        Stage::Sending { at: 1 },
        Stage::Sent {
            at: 1,
            told: told(),
        },
        Stage::NotSent {
            at: 1,
            told: told(),
        },
        Stage::Unknown {
            at: 1,
            because: Unsure::CutOff,
            said: String::new(),
        },
        Stage::Refused {
            at: 1,
            why: String::new(),
        },
        Stage::TakenBack { at: 1 },
    ]
}

fn standing(stage: Stage) -> Standing {
    Standing {
        version: 2,
        approvals: 3,
        stage,
    }
}

/// Each action as whoever may ask for it, with what it says of a text as [`standing`] makes it.
fn actions() -> Vec<(&'static str, By, Action)> {
    let end = |code| Action::End {
        approval: 3,
        outcome: Outcome::Ended {
            code,
            said: String::new(),
        },
    };
    vec![
        (
            "approve",
            By::Person,
            Action::Approve {
                version: 2,
                approvals: 3,
            },
        ),
        ("stop", By::Person, Action::Stop),
        ("send back", By::Person, Action::SendBack),
        ("refuse", By::Person, Action::Refuse { why: String::new() }),
        (
            "was sent",
            By::Person,
            Action::Settle {
                approvals: 3,
                was_sent: true,
            },
        ),
        (
            "was not",
            By::Person,
            Action::Settle {
                approvals: 3,
                was_sent: false,
            },
        ),
        ("edit", By::Person, Action::Change { on: 2 }),
        ("revise", By::Maker, Action::Change { on: 2 }),
        ("take back", By::Maker, Action::TakeBack),
        ("start", By::Hopper, Action::Start { approval: 3 }),
        ("end well", By::Hopper, end(0)),
        ("end badly", By::Hopper, end(1)),
        ("end unsure", By::Hopper, end(NOT_KNOWN)),
        (
            "interrupt",
            By::Hopper,
            Action::Interrupt {
                because: Unsure::Moved,
            },
        ),
    ]
}

fn name(stage: &Stage) -> &'static str {
    match stage {
        Stage::Waiting => "waiting",
        Stage::Returned { .. } => "returned",
        Stage::Approved { .. } => "approved",
        Stage::Sending { .. } => "sending",
        Stage::Sent { .. } => "sent",
        Stage::NotSent { .. } => "not sent",
        Stage::Unknown { .. } => "unknown",
        Stage::Refused { .. } => "refused",
        Stage::TakenBack { .. } => "taken back",
    }
}

/// Only an approval needs that no comment waits, and only sending back needs one.
fn unsent(action: &Action) -> usize {
    usize::from(*action == Action::SendBack)
}

#[test]
fn from_each_state_only_this_can_follow() {
    let open: &[(&str, &str)] = &[
        ("approve", "approved"),
        ("send back", "returned"),
        ("refuse", "refused"),
        ("edit", "waiting"),
        ("revise", "waiting"),
        ("take back", "taken back"),
    ];
    for stage in stages() {
        let from = name(&stage);
        let wanted: &[(&str, &str)] = match from {
            "waiting" | "returned" | "not sent" => open,
            "approved" => &[
                ("stop", "waiting"),
                ("start", "sending"),
                ("interrupt", "waiting"),
            ],
            "sending" => &[
                ("end well", "sent"),
                ("end badly", "not sent"),
                ("end unsure", "unknown"),
                ("interrupt", "unknown"),
            ],
            "unknown" => &[
                ("approve", "approved"),
                ("was sent", "sent"),
                ("was not", "not sent"),
            ],
            _ => &[],
        };
        let text = standing(stage);
        let mut found = Vec::new();
        for (called, by, action) in actions() {
            let waiting = unsent(&action);
            match decide(&text, waiting, by, action, NOW) {
                Ok(next) if next == text => assert_eq!(called, "interrupt", "{from}"),
                Ok(next) => {
                    assert!(next.is_sound(), "{from}, {called}: {next:?}");
                    found.push((called, name(&next.stage)));
                }
                Err(refusal) => {
                    assert_eq!(refusal.kind, RefusalKind::Conflict, "{from}, {called}");
                    assert!(
                        refusal.message.contains(':'),
                        "says what to do: {}",
                        refusal.message
                    );
                }
            }
        }
        assert_eq!(found, wanted, "{from}");
    }
}

/// Follows every way on from a sending that nobody but Hopper and the agent can go.
#[test]
fn what_has_started_is_started_again_only_by_the_person() {
    let mut open = vec![standing(Stage::Sending { at: NOW })];
    let mut seen = open.clone();
    while let Some(text) = open.pop() {
        for (_, by, action) in actions() {
            if by == By::Person {
                continue;
            }
            // Whatever number they say.
            for number in 1..=6 {
                let action = match action.clone() {
                    Action::Change { .. } => Action::Change { on: number },
                    Action::Start { .. } => Action::Start { approval: number },
                    Action::End { outcome, .. } => Action::End {
                        approval: number,
                        outcome,
                    },
                    other => other,
                };
                let is_start = matches!(action, Action::Start { .. });
                let later = NOW + STOP_FOR;
                let next = decide(&text, 0, by, action, later);
                assert!(!is_start || next.is_err(), "{text:?}");
                if let Ok(next) = next
                    && next.version < 6
                    && !seen.contains(&next)
                {
                    seen.push(next.clone());
                    open.push(next);
                }
            }
        }
    }
    let reached = |wanted| seen.iter().any(|text| name(&text.stage) == wanted);
    assert!(reached("waiting") && reached("unknown"));
    assert!(!reached("approved"));
}

#[test]
fn nobody_does_what_is_for_somebody_else() {
    for (called, by, action) in actions() {
        for other in [By::Person, By::Maker, By::Hopper] {
            let is_change = matches!(action, Action::Change { .. }) && other != By::Hopper;
            if other == by || is_change {
                continue;
            }
            for stage in stages() {
                let refusal = decide(&standing(stage), 0, other, action.clone(), NOW);
                let kind = refusal.expect_err(called).kind;
                assert_eq!(kind, RefusalKind::Forbidden, "{called} by {other:?}");
            }
        }
    }
}

#[test]
fn whoever_comes_too_late_is_told_so_in_words_for_them() {
    for stage in stages() {
        let to_person = stage.check_open(By::Person);
        let to_agent = stage.check_open(By::Maker);
        assert_eq!(to_person.is_ok(), stage.is_open());
        assert_eq!(to_agent.is_ok(), stage.is_open());
        if stage.is_open() {
            continue;
        }
        let (to_person, to_agent) = (refused(to_person), refused(to_agent));
        for for_an_agent in ["the person", "they", "file "] {
            assert!(!to_person.contains(for_an_agent), "{to_person}");
        }
        assert!(!to_agent.contains("you said"), "{to_agent}");
        let action = Action::Approve {
            version: 2,
            approvals: 3,
        };
        if !matches!(stage, Stage::Unknown { .. }) {
            let refusal = refused(decide(&standing(stage), 0, By::Person, action, NOW));
            assert_eq!(refusal, to_person);
        }
    }
}

#[test]
fn an_approval_is_of_what_the_person_saw() {
    let waiting = standing(Stage::Waiting);
    let approve = |text: &Standing, version, approvals, unsent| {
        let action = Action::Approve { version, approvals };
        decide(text, unsent, By::Person, action, NOW)
    };
    let approved = approve(&waiting, 2, 3, 0).expect("is approved");
    assert_eq!((approved.version, approved.approvals), (2, 4));
    assert!(refused(approve(&waiting, 1, 3, 0)).contains("version 2 is the newest now"));
    assert!(refused(approve(&waiting, 2, 3, 1)).contains("were not sent"));

    // The same press arrives once more: at once, after a stop, and after the sending.
    let sending = Standing {
        stage: Stage::Sending { at: NOW },
        ..approved.clone()
    };
    let stopped = decide(&approved, 0, By::Person, Action::Stop, NOW).expect("is stopped");
    let unknown = Action::Interrupt {
        because: Unsure::CutOff,
    };
    let unknown = decide(&sending, 0, By::Hopper, unknown, NOW).expect("is not known");
    for text in [&approved, &sending, &stopped, &unknown] {
        assert!(approve(text, 2, 3, 0).is_err(), "{text:?}");
    }
    // Somebody who looked again can have it sent.
    for text in [&stopped, &unknown] {
        assert!(approve(text, 2, 4, 0).is_ok(), "{text:?}");
    }
    let late = Action::Settle {
        approvals: 3,
        was_sent: true,
    };
    assert!(decide(&unknown, 0, By::Person, late, NOW).is_err());
}

#[test]
fn a_sending_starts_in_its_time_and_for_its_approval() {
    let text = standing(Stage::Approved { at: NOW });
    let start = |approval, after| {
        decide(
            &text,
            0,
            By::Hopper,
            Action::Start { approval },
            NOW + after,
        )
        .map(|next| next.stage)
    };
    for early in [0, STOP_FOR - 1] {
        assert!(refused(start(3, early)).contains("can still be stopped"));
    }
    for after in [STOP_FOR, STOP_FOR + LATE] {
        assert_eq!(start(3, after), Ok(Stage::Sending { at: NOW + after }));
    }
    for after in [STOP_FOR + LATE + 1, -1] {
        assert_eq!(start(3, after), Ok(Stage::Waiting), "{after}");
    }
    assert!(refused(start(2, STOP_FOR)).contains("start nothing"));
}

#[test]
fn a_new_version_is_made_from_the_newest_one() {
    let text = standing(Stage::Returned { at: 1 });
    for by in [By::Person, By::Maker] {
        let next = decide(&text, 1, by, Action::Change { on: 2 }, NOW).expect("is taken");
        assert_eq!(
            (next.version, next.approvals, next.stage),
            (3, 3, Stage::Waiting)
        );
        let refusal = refused(decide(&text, 0, by, Action::Change { on: 1 }, NOW));
        assert!(refusal.contains("read that one first"), "{refusal}");
    }
}

#[test]
fn comments_that_wait_go_with_a_no_and_an_agent_never_hears_of_them() {
    let waiting = standing(Stage::Waiting);
    let ask = |by, action| decide(&waiting, 2, by, action, NOW);
    assert!(
        ask(
            By::Person,
            Action::Refuse {
                why: " Not us. ".into()
            }
        )
        .is_ok_and(|next| {
            next.stage
                == Stage::Refused {
                    at: NOW,
                    why: "Not us.".into(),
                }
        })
    );
    assert!(ask(By::Maker, Action::TakeBack).is_ok());
    assert!(ask(By::Maker, Action::Change { on: 2 }).is_ok());
    let none = decide(&waiting, 0, By::Person, Action::SendBack, NOW);
    assert!(refused(none).contains("write one first"));
}

#[test]
fn what_a_command_printed_is_kept_without_keys_and_by_its_end() {
    // No real key. It is put together here, so that no scanner takes this file for a leak.
    let key = format!("ghp_{}", "Zq7".repeat(8));
    let printed = format!("{}\n\u{1b}[1;31m{key}\u{1b}[0m refused\n", "x".repeat(5000));
    let sending = standing(Stage::Sending { at: 1 });
    let outcome = Outcome::Ended {
        code: 1,
        said: printed,
    };
    let action = Action::End {
        approval: 3,
        outcome,
    };
    let next = decide(&sending, 0, By::Hopper, action, NOW).expect("is over");
    let Stage::NotSent {
        told: Told::Command { said },
        ..
    } = &next.stage
    else {
        panic!("{next:?}")
    };
    assert!(
        said.ends_with("x\n[hidden] refused"),
        "{}",
        &said[said.len() - 60..]
    );
    assert!(next.is_sound());
}

#[test]
fn what_a_command_printed_is_kept_without_what_nobody_can_see() {
    // No real key, as above.
    let (start, end) = ("ghp_".to_owned() + &"Zq7".repeat(4), "Zq7".repeat(4));
    let kept = |printed: String| {
        let action = Action::End {
            approval: 3,
            outcome: Outcome::Ended {
                code: 1,
                said: printed,
            },
        };
        let sending = standing(Stage::Sending { at: 1 });
        match decide(&sending, 0, By::Hopper, action, NOW)
            .expect("is over")
            .stage
        {
            Stage::NotSent {
                told: Told::Command { said },
                ..
            } => said,
            other => panic!("{other:?}"),
        }
    };
    for (printed, wanted) in [
        (
            "no\u{202e}t s\u{200b}ent\u{e0041}\r\n",
            "not sent".to_owned(),
        ),
        (
            "می\u{200c}شود ❤\u{fe0f}",
            "می\u{200c}شود ❤\u{fe0f}".to_owned(),
        ),
        (&format!("{start}\u{200b}{end}"), "[hidden]".to_owned()),
        (&format!("{start}\u{b}{end}"), "[hidden]".to_owned()),
        (&format!("{start}\u{c}{end}"), "[hidden]".to_owned()),
        (&format!("{start}\u{85}{end}"), "[hidden]".to_owned()),
        // The flag itself is cut off, and its unseen letters go with it.
        (
            &format!(
                "🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}{}",
                "x".repeat(3997)
            ),
            "x".repeat(3997),
        ),
    ] {
        let said = kept(printed.to_owned());
        let start: String = said.chars().take(20).collect();
        assert!(said == wanted, "{start:?}");
    }
}

/// Nothing is left that a check would refuse, whatever stood side by side.
#[test]
fn what_is_left_when_the_unseen_is_taken_out_has_nothing_unseen() {
    let signs = [
        'a',
        '1',
        '\n',
        '\u{a0}',
        'ا',
        'ש',
        '😀',
        '🏴',
        '\u{20e3}',
        '\u{200b}',
        '\u{200c}',
        '\u{200d}',
        '\u{200f}',
        '\u{fe0f}',
        '\u{e0067}',
        '\u{2028}',
    ];
    let mut all = vec![String::new()];
    for _ in 0..4 {
        let longer = all
            .iter()
            .flat_map(|one| signs.map(|c| format!("{one}{c}")));
        all = longer.collect();
        for one in &all {
            let left = seen::without_unseen(one);
            assert_eq!(seen::without_unseen(&left), left, "{one:?}");
            let shown = seen::with_unseen_shown(one);
            assert_eq!(seen::with_unseen_shown(&shown), shown, "{one:?}");
        }
    }
}

#[test]
fn a_standing_that_nothing_makes_is_not_sound() {
    assert!(Standing::first().is_sound());
    for stage in stages() {
        let never = matches!(
            stage,
            Stage::Approved { .. }
                | Stage::Sending { .. }
                | Stage::Sent { .. }
                | Stage::NotSent { .. }
                | Stage::Unknown { .. }
        );
        let text = Standing {
            approvals: 0,
            ..standing(stage)
        };
        assert_eq!(text.is_sound(), !never, "{text:?}");
    }
    assert!(
        !Standing {
            version: 0,
            ..Standing::first()
        }
        .is_sound()
    );
    assert!(!standing(Stage::Returned { at: -1 }).is_sound());
    let unseen = Told::Command {
        said: "no\u{202e}t sent".into(),
    };
    let unseen = Stage::NotSent {
        at: 1,
        told: unseen,
    };
    assert!(!standing(unseen).is_sound());
}

#[test]
fn a_text_is_changed_by_the_agent_that_filed_it_or_a_foreman() {
    let operator = |agent| Caller::Operator {
        agent,
        job: JobId::mint(1),
        floor: FloorId::mint(1),
        worksite: WorksiteKey::parse("/work/repo").expect("a worksite"),
    };
    let author = AgentId::mint(1);
    let (here, there) = ("/work/repo", "/work/other");
    let key = |raw: &str| WorksiteKey::parse(raw).expect("a worksite");
    let by = |caller: &Caller, own: Option<&str>, author: &AgentId| {
        by(caller, own.map(key).as_ref(), (&key(here), author))
    };
    let foreman = Caller::Foreman {
        agent: AgentId::mint(3),
        floor: FloorId::mint(1),
    };
    assert_eq!(by(&Caller::Human, None, &author), Ok(By::Person));
    assert_eq!(
        by(&operator(author.clone()), Some(here), &author),
        Ok(By::Maker)
    );
    assert_eq!(by(&foreman, Some(here), &author), Ok(By::Maker));
    for own in [Some(there), None] {
        let refusal = by(&foreman, own, &author).expect_err("is of another worksite");
        assert_eq!(refusal.kind, RefusalKind::Forbidden);
    }
    assert!(
        refused(by(&operator(AgentId::mint(2)), Some(here), &author)).contains("say in the ticket")
    );
    assert!(may_file(&foreman).is_ok() && may_file(&Caller::Human).is_err());
}

#[test]
fn a_post_names_the_comments_by_their_numbers() {
    assert_eq!(sent_words(OutboxNumber(12), &[3]), "Comment 3 on O12.");
    assert_eq!(
        sent_words(OutboxNumber(12), &[1, 2, 4]),
        "Comments 1, 2 and 4 on O12."
    );
}

#[test]
fn a_ticket_is_told_what_came_of_a_text_and_not_what_goes_on() {
    let told = |by| Stage::NotSent { at: 1, told: by };
    let said = || "kestrel".to_owned();
    let silent = [
        Stage::Waiting,
        Stage::Returned { at: 1 },
        Stage::Approved { at: 1 },
        Stage::Sending { at: 1 },
        Stage::TakenBack { at: 1 },
    ];
    for stage in silent {
        assert_eq!(stage.told(OutboxNumber(3)), None, "{stage:?}");
    }
    for (stage, starts) in [
        (
            told(Told::Command { said: said() }),
            "The command of O3 failed, which is no proof that nothing was sent.",
        ),
        (
            told(Told::Person),
            "O3 was not sent, and can still be sent from the outbox.",
        ),
        (
            Stage::Unknown {
                at: 1,
                because: Unsure::NoAnswer,
                said: said(),
            },
            "Nobody knows whether O3 was sent.",
        ),
    ] {
        let words = stage.told(OutboxNumber(3)).expect("words");
        assert!(words.starts_with(starts), "{words}");
        assert!(!words.contains("kestrel"), "{words}");
        // This one is the person's own post, and gives no orders under their name.
        let is_theirs = matches!(
            stage,
            Stage::NotSent {
                told: Told::Person,
                ..
            }
        );
        assert_eq!(
            words.contains("Do not send it in another way"),
            !is_theirs,
            "{words}"
        );
        assert!(stage.needs_person());
    }
}
