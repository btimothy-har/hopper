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
fn an_edit_is_known_by_what_it_cannot_change() {
    let old = content();
    for (text, remarks) in [
        ("Hello", vec![]),
        ("", vec![(1, "")]),
        ("Hello", vec![(2, "")]),
        (old.text.as_str(), vec![(1, "Not yet."), (2, "Nor this.")]),
        ("Alone", vec![(1, ""), (2, "")]),
    ] {
        let remarks: Vec<_> = remarks
            .into_iter()
            .map(|(n, t)| (n, t.to_owned()))
            .collect();
        let new = edited(&old, text, &remarks)
            .expect("is taken")
            .expect("is new");
        assert!(is_edit_of(&new, &old), "{text:?}, {remarks:?}");
    }

    assert!(!is_edit_of(&old, &old));
    let others: [fn(&mut Content); 9] = [
        |one| one.title.push('!'),
        |one| one.to.push('!'),
        |one| one.context.push('!'),
        |one| one.evidence = Some("- another run".into()),
        |one| one.command.push('!'),
        |one| one.last_line = !one.last_line,
        |one| one.remarks[0].code[0].push('!'),
        |one| one.remarks.swap(0, 1),
        |one| one.remarks.push(one.remarks[0].clone()),
    ];
    for (n, change) in others.iter().enumerate() {
        let mut new = old.clone();
        new.text = "Hello".into();
        change(&mut new);
        assert!(!is_edit_of(&new, &old), "{n}");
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
                Ok(next) if next == text => assert!(
                    called == "interrupt" || (from, called) == ("taken back", "send back"),
                    "{from}, {called}"
                ),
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
fn comments_that_wait_on_a_text_that_was_taken_back_can_be_sent_and_nothing_else_is_done_with_it() {
    let text = standing(Stage::TakenBack { at: 1 });
    for (called, by, action) in actions() {
        let next = decide(&text, 1, by, action, NOW);
        let is_taken = matches!(called, "send back" | "interrupt");
        assert_eq!(next.ok(), is_taken.then(|| text.clone()), "{called}");
    }
}

#[test]
fn an_approval_too_many_is_refused() {
    let text = Standing {
        approvals: u32::MAX,
        ..standing(Stage::Waiting)
    };
    let yes = Action::Approve {
        version: 2,
        approvals: u32::MAX,
    };
    assert!(refused(decide(&text, 0, By::Person, yes, NOW)).contains("file it as a new text"));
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
    let foreman = Caller::Foreman {
        agent: AgentId::mint(3),
        floor: FloorId::mint(1),
    };
    assert_eq!(by(&Caller::Human, &author), Ok(By::Person));
    assert_eq!(by(&operator(author.clone()), &author), Ok(By::Maker));
    assert_eq!(by(&foreman, &author), Ok(By::Maker));
    assert!(refused(by(&operator(AgentId::mint(2)), &author)).contains("say in the ticket"));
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
            "O3 could not be sent.",
        ),
        (told(Told::Person), "O3 was not sent."),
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
        assert!(stage.needs_person());
    }
}
