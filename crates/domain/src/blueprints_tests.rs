use super::*;
use crate::{AgentId, RefusalKind, WorksiteKey};

fn step(kind: StepKind) -> NewStep {
    NewStep {
        kind,
        goal: format!("a {kind}"),
        criteria: vec!["it holds".into()],
    }
}

fn blueprint(kinds: &[StepKind]) -> Blueprint {
    let steps: Vec<NewStep> = kinds.iter().map(|kind| step(*kind)).collect();
    let ticket = [TicketNumber(4)];
    file(&["show the queue".into()], &ticket, &steps, &ticket).expect("a blueprint")
}

fn found(wrong: &str, seen: Seen) -> Finding {
    Finding {
        wrong: wrong.into(),
        evidence: Evidence {
            seen,
            how: "run it".into(),
        },
    }
}

/// The only criterion, or the only goal.
fn judged(holding: Holding) -> Vec<Judged> {
    vec![Judged {
        number: 1,
        holding,
        how: "looked".into(),
    }]
}

fn report(breaks: usize) -> Outcome {
    about(&[], breaks)
}

fn says(criterion: Holding, fixes: &[(u32, bool)]) -> Outcome {
    match about(fixes, 0) {
        Outcome::Reported(report) => Outcome::Reported(Report {
            criteria: judged(criterion),
            ..report
        }),
        failed @ Outcome::Failed(_) => failed,
    }
}

fn about(fixes: &[(u32, bool)], breaks: usize) -> Outcome {
    Outcome::Reported(Report {
        criteria: judged(Holding::Holds),
        goals: judged(Holding::Holds),
        breaks: vec![found("wrong", Seen::Read); breaks],
        fixes: fixes
            .iter()
            .map(|(n, fixed)| Fix {
                item: ItemId::Blocking(*n),
                fixed: *fixed,
                remark: "looked".into(),
            })
            .collect(),
    })
}

fn checked(blueprint: &Blueprint, outcome: &Outcome) -> Blueprint {
    let Stage::Checking { check } = blueprint.stage else {
        panic!("not being checked: {:?}", blueprint.stage);
    };
    look(blueprint, check, outcome, &[], "tree", 0).expect("it waits for this check")
}

fn end(blueprint: &Blueprint) -> Blueprint {
    end_step(blueprint, "did it", Files::Seen).expect("ends")
}

fn fix(blueprint: &Blueprint, ids: &[u32]) -> Blueprint {
    let answers: Vec<_> = ids
        .iter()
        .map(|n| (ItemId::Blocking(*n), ItemAnswer::Fixed, "done".to_owned()))
        .collect();
    answer_items(blueprint, &answers).expect("answers")
}

fn decline(blueprint: &Blueprint, id: ItemId) -> Blueprint {
    answer_items(blueprint, &[(id, ItemAnswer::Declined, "no".into())]).expect("answers")
}

fn held(blueprint: &Blueprint) -> (u32, &Reason) {
    match &blueprint.stage {
        Stage::Held { hold, because } => (*hold, because),
        other => panic!("not held: {other:?}"),
    }
}

fn verdict(blueprint: &Blueprint, verdict: Verdict) -> Result<Blueprint, Refusal> {
    answer_hold(
        blueprint,
        Judge::Person,
        held(blueprint).0,
        verdict,
        "do this",
    )
}

#[test]
fn a_blueprint_is_for_tickets_the_operator_holds_and_every_checked_step_has_criteria() {
    let goals = ["g".to_owned()];
    let (one, two) = (TicketNumber(1), TicketNumber(2));
    let build = [step(StepKind::Build)];
    let bare = |kind| {
        [NewStep {
            criteria: vec![],
            ..step(kind)
        }]
    };
    let kind = |made: Result<Blueprint, Refusal>| made.map_err(|e| e.kind).map(|p| p.tickets);
    assert_eq!(
        kind(file(&goals, &[one, one], &build, &[one])),
        Ok(vec![one])
    );
    assert!(file(&goals, &[one], &bare(StepKind::Research), &[one]).is_ok());
    for (goals, tickets, steps, expected) in [
        (&goals[..], &[two][..], &build[..], RefusalKind::Conflict),
        (&goals, &[], &build, RefusalKind::Invalid),
        (&goals, &[one], &[], RefusalKind::Invalid),
        (&[], &[one], &build, RefusalKind::Invalid),
        (&[" ".to_owned()], &[one], &build, RefusalKind::Invalid),
        (&goals, &[one], &bare(StepKind::Build), RefusalKind::Invalid),
        (
            &goals,
            &[one],
            &vec![step(StepKind::Build); 31],
            RefusalKind::Invalid,
        ),
    ] {
        assert_eq!(kind(file(goals, tickets, steps, &[one])), Err(expected));
    }
}

#[test]
fn steps_go_one_after_another_and_only_research_goes_unchecked() {
    let blueprint = end(&blueprint(&[
        StepKind::Research,
        StepKind::Design,
        StepKind::Build,
    ]));
    assert_eq!(blueprint.steps[0].ended, Some(Ended::Unchecked));
    assert_eq!(
        (blueprint.open_step(), &blueprint.stage),
        (Some(1), &Stage::Working)
    );
    assert!(!blueprint.is_last_build());
    let blueprint = checked(&end(&blueprint), &report(0));
    assert_eq!(blueprint.steps[1].ended, Some(Ended::Passed));
    assert!(blueprint.is_last_build());
    let blueprint = checked(&end(&blueprint), &report(0));
    assert_eq!(
        (blueprint.open_step(), &blueprint.stage),
        (None, &Stage::Finished)
    );
    assert!(end_step(&blueprint, "again", Files::Seen).is_err());
    assert!(stop(&blueprint, "late", 0).is_err());
}

#[test]
fn what_must_be_fixed_is_looked_at_again() {
    let blueprint = checked(&end(&blueprint(&[StepKind::Build])), &report(2));
    assert_eq!(blueprint.stage, Stage::Working);
    let refused = end_step(&blueprint, "done", Files::Seen).expect_err("open items");
    assert!(refused.message.contains("B1, B2"), "{refused}");
    let again = checked(
        &end(&fix(&blueprint, &[1, 2])),
        &about(&[(1, true), (2, false)], 1),
    );
    let states: Vec<_> = again.steps[0]
        .items
        .iter()
        .map(|i| (i.id.to_string(), &i.state))
        .collect();
    assert_eq!(
        states,
        [
            ("B1".to_owned(), &ItemState::Resolved),
            ("B2".to_owned(), &ItemState::Open),
            ("B3".to_owned(), &ItemState::Open),
        ]
    );
    assert!(
        answer_items(
            &again,
            &[(ItemId::Blocking(1), ItemAnswer::Fixed, "x".into())]
        )
        .is_err()
    );
    // The third look is the last one the operator settles alone.
    let third = checked(
        &end(&fix(&again, &[2, 3])),
        &about(&[(2, true), (3, false)], 0),
    );
    assert_eq!(held(&third).1, &Reason::NotSettled);
    let on = verdict(&third, Verdict::Continue).expect("goes on");
    let fourth = checked(&end(&fix(&on, &[3])), &about(&[(3, true)], 0));
    assert_eq!(fourth.stage, Stage::Finished);
    let passed = verdict(&third, Verdict::Approve).expect("passes");
    assert_eq!(passed.steps[0].items[2].state, ItemState::Accepted);
    assert!(matches!(
        passed.steps[0].ended,
        Some(Ended::Approved {
            by: Judge::Person,
            ..
        })
    ));
    assert!(verdict(&third, Verdict::Refuse).is_err());
}

#[test]
fn suggestions_of_an_older_blueprint_stop_nothing() {
    let mut blueprint = checked(&end(&blueprint(&[StepKind::Build])), &report(1));
    blueprint.steps[0].items.push(Item {
        id: ItemId::Suggestion(1),
        text: "nicer".into(),
        criterion: None,
        evidence: None,
        remark: None,
        state: ItemState::Open,
    });
    let after = checked(&end(&fix(&blueprint, &[1])), &about(&[(1, true)], 0));
    assert_eq!(after.stage, Stage::Finished);
}

#[test]
fn what_could_not_be_checked_waits_for_a_word() {
    let ended = end(&blueprint(&[StepKind::Build]));
    let after = checked(&ended, &says(Holding::Unchecked, &[]));
    let what = vec![Unchecked {
        criterion: "it holds".into(),
        missing: "looked".into(),
    }];
    assert_eq!(held(&after).1, &Reason::NotChecked { what });
    let told = notices(&ended, &after, Mover::Checker(None), "kestrel", "");
    let told = told.foreman.expect("a line");
    assert!(told.contains("- it holds: looked"), "{told}");

    let foreman = |verdict, why| answer_hold(&after, Judge::Foreman, held(&after).0, verdict, why);
    assert!(foreman(Verdict::Approve, "").is_err());
    let passed = foreman(Verdict::Approve, "I saw it").expect("passes");
    assert_eq!(passed.stage, Stage::Finished);
    // With a direction the operator goes on, and the step is checked again though no file changed.
    let on = foreman(Verdict::Continue, "start the service").expect("goes on");
    assert_eq!(on.stage, Stage::Working);
    assert_eq!(checked(&end(&on), &report(0)).stage, Stage::Finished);
}

#[test]
fn what_fails_goes_first_and_what_was_not_checked_is_not_forgotten() {
    let both = Outcome::Reported(Report {
        criteria: judged(Holding::Fails),
        goals: judged(Holding::Unchecked),
        ..Report::default()
    });
    let found = checked(&end(&blueprint(&[StepKind::Build])), &both);
    assert_eq!(found.stage, Stage::Working);
    let item = &found.steps[0].items[0];
    let words = (item.criterion.as_deref(), item.text.as_str());
    assert_eq!(words, (Some("it holds"), "looked"));

    // It still fails: that is the same item, not a second one.
    let still = |fixed: &Blueprint| {
        checked(
            &end(&fix(fixed, &[1])),
            &says(Holding::Fails, &[(1, false)]),
        )
    };
    let third = still(&still(&found));
    assert_eq!(held(&third).1, &Reason::NotSettled);
    assert_eq!(third.steps[0].items.len(), 1);

    // Let pass, it is not raised again.
    let mut unseen = third.clone();
    unseen.steps[0].look_due = true;
    let looks = verdict(&unseen, Verdict::Approve).expect("let pass");
    let after = checked(&looks, &says(Holding::Fails, &[]));
    assert_eq!(after.stage, Stage::Finished);
}

#[test]
fn declining_what_must_be_fixed_holds_the_blueprint() {
    let found = checked(&end(&blueprint(&[StepKind::Build])), &report(2));
    let blueprint = end(&decline(&fix(&found, &[1]), ItemId::Blocking(2)));
    assert_eq!(held(&blueprint).1, &Reason::Declined);
    assert!(end_step(&blueprint, "x", Files::Seen).is_err());
    assert!(verdict(&blueprint, Verdict::Continue).is_err());

    // What was fixed is still looked at.
    let approved = verdict(&blueprint, Verdict::Approve).expect("approved");
    assert_eq!(approved.steps[0].items[1].state, ItemState::Accepted);
    assert_eq!(
        checked(&approved, &about(&[(1, true)], 0)).stage,
        Stage::Finished
    );

    let refused = verdict(&blueprint, Verdict::Refuse).expect("refused");
    assert_eq!(refused.steps[0].items[1].state, ItemState::Open);
    assert!(end_step(&refused, "x", Files::Seen).is_err());

    let all = end(&decline(
        &decline(&found, ItemId::Blocking(1)),
        ItemId::Blocking(2),
    ));
    let passed = verdict(&all, Verdict::Approve).expect("approved");
    assert_eq!(passed.stage, Stage::Finished);
}

#[test]
fn a_finding_keeps_how_it_was_seen_and_blocks_either_way() {
    let blueprint = end(&blueprint(&[StepKind::Build]));
    for seen in Seen::ALL {
        let outcome = Outcome::Reported(Report {
            criteria: judged(Holding::Holds),
            goals: judged(Holding::Holds),
            breaks: vec![found("wrong", *seen)],
            fixes: Vec::new(),
        });
        let after = checked(&blueprint, &outcome);
        let [fault] = &after.steps[0].items[..] else {
            panic!("not one item: {after:?}");
        };
        let evidence = fault.evidence.as_ref().expect("evidence");
        assert_eq!((evidence.seen, evidence.how.as_str()), (*seen, "run it"));
        assert!(end_step(&after, "did it", Files::Seen).is_err());
    }
}

#[test]
fn no_report_is_never_a_pass() {
    let blueprint = end(&blueprint(&[StepKind::Build]));
    for outcome in [
        Outcome::Failed("it took too long".into()),
        Outcome::Reported(Report {
            criteria: judged(Holding::Holds),
            goals: judged(Holding::Holds),
            breaks: vec![found("  ", Seen::Reproduced)],
            ..Report::default()
        }),
        // It leaves out the goal.
        Outcome::Reported(Report {
            criteria: judged(Holding::Holds),
            ..Report::default()
        }),
        report(51),
    ] {
        let after = checked(&blueprint, &outcome);
        assert!(
            matches!(held(&after).1, Reason::CheckFailed { .. }),
            "{outcome:?}"
        );
        assert_eq!((after.steps[0].looks, &after.steps[0].items), (0, &vec![]));
        let hold = held(&after).0;
        // The foreman may let it pass without the person, but not without a reason that stays on the blueprint.
        let approve = |judge, why| answer_hold(&after, judge, hold, Verdict::Approve, why);
        let by = Judge::Foreman;
        assert_eq!(approve(by, " ").unwrap_err().kind, RefusalKind::Invalid);
        let why = "I ran the tests myself";
        let passed = approve(by, why).expect("passes");
        assert_eq!(passed.stage, Stage::Finished);
        let text = why.to_owned();
        assert_eq!(passed.steps[0].ended, Some(Ended::Approved { by, text }));
        let by_person = approve(Judge::Person, "").expect("passes");
        assert_eq!(by_person.stage, Stage::Finished);
        let again = answer_hold(&after, Judge::Foreman, hold, Verdict::Continue, "");
        assert!(matches!(
            again.expect("again").stage,
            Stage::Checking { .. }
        ));
    }
}

#[test]
fn a_second_look_has_to_speak_of_every_fix_once() {
    let blueprint = checked(&end(&blueprint(&[StepKind::Build])), &report(2));
    let blueprint = end(&fix(&blueprint, &[1, 2]));
    for fixes in [&[][..], &[(1, true)], &[(1, true), (2, true), (2, false)]] {
        let after = checked(&blueprint, &about(fixes, 0));
        assert!(
            matches!(held(&after).1, Reason::CheckFailed { .. }),
            "{fixes:?}"
        );
        let mut steps = blueprint.steps.clone();
        steps[0].checks.push(Check {
            number: 2,
            used: vec![],
            started_at: None,
            ended_at: Some(0),
            limit_ms: None,
        });
        assert_eq!(after.steps, steps, "only that it was run is kept");
    }
    let known = checked(&blueprint, &about(&[(1, true), (2, true), (7, false)], 0));
    assert_eq!(
        known.stage,
        Stage::Finished,
        "a word about nothing we asked"
    );
}

#[test]
fn every_check_says_what_it_took_whatever_came_of_it() {
    let used = |model: &str| Used {
        model: model.into(),
        input: 100,
        output: 10,
        cache_read: 0,
        cache_write: 0,
    };
    let first = end(&blueprint(&[StepKind::Build]));
    let failed = Outcome::Failed("x".into());
    let failed = look(&first, 1, &failed, &[used("a")], "tree", 0).expect("held");
    let again = verdict(&failed, Verdict::Continue).expect("again");
    let passed = look(&again, 3, &report(0), &[used("b"), used("c")], "tree", 0).expect("passes");
    let checks = [(1, vec![used("a")]), (3, vec![used("b"), used("c")])];
    let checks = checks.map(|(number, used)| Check {
        number,
        used,
        started_at: None,
        ended_at: Some(0),
        limit_ms: None,
    });
    assert_eq!(passed.steps[0].checks, checks);
}

#[test]
fn every_run_of_a_check_says_how_long_it_took() {
    const MINUTE: i64 = 60_000;
    let first = end(&blueprint(&[StepKind::Build]));
    let limit = 60 * MINUTE;
    let running = begin(&first, 1, limit, 0).expect("waited for");
    let spent = |blueprint: &Blueprint, now| -> Vec<(usize, Spent)> {
        let looks = blueprint.looks(now).into_iter();
        looks.map(|run| (run.look, run.spent)).collect()
    };
    assert_eq!(
        spent(&running, 4 * MINUTE),
        [(1, Spent::Running(4 * MINUTE))]
    );
    // The server ended, and the next one runs the same check again.
    let again = begin(&running, 1, limit, 10 * MINUTE).expect("waited for");
    let both = [(1, Spent::CutOff), (1, Spent::Running(MINUTE))];
    assert_eq!(spent(&again, 11 * MINUTE), both);
    let failed = Outcome::Failed("too slow".into());
    let held_one = look(&again, 1, &failed, &[], "tree", 70 * MINUTE).expect("held");
    let took = [(1, Spent::CutOff), (1, Spent::Took(limit))];
    assert_eq!(spent(&held_one, 99 * MINUTE), took);
    let why = "too slow (it ran for 60 minutes, and the limit is 60 minutes)";
    assert_eq!(held(&held_one).1, &Reason::CheckFailed { why: why.into() });

    // The next check of the step is its second look, and one that is stopped ends there.
    let next = verdict(&held_one, Verdict::Continue).expect("again");
    let running = begin(&next, 3, limit, 100 * MINUTE).expect("waited for");
    let stopped = stop(&running, "enough", 101 * MINUTE).expect("stops");
    assert_eq!(spent(&stopped, 200 * MINUTE)[2], (2, Spent::Took(MINUTE)));
    assert_eq!(begin(&stopped, 3, limit, 0), None);
    let words = [
        Spent::Took(59_999),
        Spent::Running(90_000),
        Spent::Took(limit),
    ];
    let words = words.map(Spent::words);
    assert_eq!(
        words,
        [
            "took under a minute",
            "running for 1 minute",
            "took 60 minutes"
        ]
    );
}

#[test]
fn a_late_answer_meets_nothing() {
    let first = end(&blueprint(&[StepKind::Build]));
    let Stage::Checking { check } = first.stage else {
        panic!("checking");
    };
    let failed = checked(&first, &Outcome::Failed("x".into()));
    let again = verdict(&failed, Verdict::Continue).expect("again");
    assert_eq!(look(&again, check, &report(0), &[], "tree", 0), None);
    assert_eq!(
        look(
            &stop(&again, "enough", 0).expect("stops"),
            check + 2,
            &report(0),
            &[],
            "tree",
            0
        ),
        None
    );
    let old = held(&failed).0;
    let held_again = checked(&again, &Outcome::Failed("y".into()));
    let late = answer_hold(&held_again, Judge::Person, old, Verdict::Approve, "");
    assert_eq!(late.unwrap_err().kind, RefusalKind::Conflict);
}

#[test]
fn what_a_step_is_measured_by_changes_only_with_consent() {
    let start = blueprint(&[StepKind::Design, StepKind::Build]);
    let ahead = Change {
        reason: "found more".into(),
        later_steps: Some(vec![step(StepKind::Spec), step(StepKind::Build)]),
        ..Change::default()
    };
    let changed = change(&start, &ahead).expect("at once");
    assert_eq!((changed.steps.len(), &changed.stage), (3, &Stage::Working));

    let measure = Change {
        criteria: Some(vec!["less".into()]),
        ..ahead.clone()
    };
    let asked = change(&start, &measure).expect("asks");
    assert!(matches!(held(&asked).1, Reason::ChangeAsked { .. }));
    assert_eq!(asked.steps, start.steps);
    let agreed = verdict(&asked, Verdict::Approve).expect("agreed");
    assert_eq!(
        (agreed.steps.len(), &agreed.steps[0].criteria),
        (3, &vec!["less".to_owned()])
    );
    assert_eq!(
        verdict(&asked, Verdict::Refuse).expect("refused").steps,
        start.steps
    );

    for bad in [
        Change::default(),
        Change {
            reason: "why".into(),
            ..Change::default()
        },
        Change {
            reason: " ".into(),
            ..ahead.clone()
        },
        Change {
            goals: Some(vec![]),
            ..ahead.clone()
        },
        Change {
            criteria: Some(vec![]),
            ..ahead
        },
    ] {
        assert_eq!(
            change(&start, &bad).unwrap_err().kind,
            RefusalKind::Invalid,
            "{bad:?}"
        );
    }
    assert!(
        change(&end(&start), &measure).is_err(),
        "not during a check"
    );
}

#[test]
fn new_criteria_and_a_wider_check_need_a_new_look() {
    let mut answered = blueprint(&[StepKind::Build, StepKind::Build]);
    answered.steps[0].looks = 1;
    answered.steps[0].look_due = false;
    assert_eq!(
        end(&answered).open_step(),
        Some(1),
        "it needs no look as it is"
    );
    let less = Change {
        reason: "why".into(),
        later_steps: Some(vec![]),
        ..Change::default()
    };
    let last = change(&answered, &less).expect("changes");
    assert!(matches!(end(&last).stage, Stage::Checking { .. }));
    let other = Change {
        reason: "why".into(),
        criteria: Some(vec!["other".into()]),
        ..Change::default()
    };
    let agreed = verdict(&change(&answered, &other).expect("asks"), Verdict::Approve);
    assert!(matches!(
        end(&agreed.expect("agreed")).stage,
        Stage::Checking { .. }
    ));
}

#[test]
fn the_check_of_the_whole_change_cannot_be_dropped() {
    let start = blueprint(&[StepKind::Build, StepKind::Research, StepKind::Build]);
    let none = Change {
        reason: "why".into(),
        later_steps: Some(vec![]),
        ..Change::default()
    };
    assert!(
        change(&start, &none).is_ok(),
        "the open one is the last then"
    );
    let built = checked(&end(&start), &report(0));
    assert_eq!(
        change(&built, &none).unwrap_err().kind,
        RefusalKind::Conflict
    );
}

#[test]
fn items_are_known_by_letter_and_number() {
    for id in [ItemId::Blocking(1), ItemId::Suggestion(12)] {
        assert_eq!(ItemId::parse(&id.to_string()), Ok(id));
    }
    for bad in ["", "B", "B0", "B01", "b1", "B+1", "X1", "é1", "1", "B1 "] {
        assert!(ItemId::parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn operators_write_and_others_judge() {
    let (own, other) = (FloorId::mint(1), FloorId::mint(2));
    let (job, far) = (JobId::mint(1), JobId::mint(2));
    let foreman = Caller::Foreman {
        agent: AgentId::mint(1),
        floor: own.clone(),
    };
    let operator = Caller::Operator {
        agent: AgentId::mint(2),
        job: job.clone(),
        floor: own.clone(),
        worksite: WorksiteKey::parse("/work/repo").expect("a worksite"),
    };
    let writes = |who, job| check_writes(who, job).is_ok();
    assert!(writes(&operator, &job) && !writes(&operator, &far));
    assert!(!writes(&foreman, &job) && !writes(&Caller::Human, &job));
    assert_eq!(check_judges(&Caller::Human, &other), Ok(Judge::Person));
    assert_eq!(check_judges(&foreman, &own), Ok(Judge::Foreman));
    assert!(check_judges(&foreman, &other).is_err());
    assert!(check_judges(&operator, &own).is_err());
    let reads = |who, job, floor| check_reads(who, job, floor).is_ok();
    assert!(reads(&operator, &job, &own) && !reads(&operator, &far, &own));
    assert!(reads(&foreman, &far, &own) && !reads(&foreman, &far, &other));
}

#[test]
fn whoever_could_not_know_is_told() {
    let start = blueprint(&[StepKind::Build, StepKind::Build]);
    let checking = end(&start);
    let tell = |before: &Blueprint, after: &Blueprint, by| {
        let told = notices(before, after, by, "kestrel", "mind the gap");
        (
            told.operator.unwrap_or_default(),
            told.foreman.unwrap_or_default(),
        )
    };
    let none = (String::new(), String::new());
    assert_eq!(tell(&start, &checking, Mover::Operator), none);

    let passed = checked(&checking, &report(0));
    let (operator, foreman) = tell(&checking, &passed, Mover::Checker(None));
    assert!(
        operator.contains("Step 1 passed") && operator.contains("Step 2 is open"),
        "{operator}"
    );
    assert_eq!(foreman, "");
    let found = checked(&checking, &report(1));
    assert!(
        tell(&checking, &found, Mover::Checker(None))
            .0
            .contains("answer_items")
    );

    // It would only wait on, and the answer tells it.
    let failed = checked(&checking, &Outcome::Failed("x".into()));
    let (operator, foreman) = tell(&checking, &failed, Mover::Checker(None));
    assert_eq!(operator, "");
    assert!(foreman.contains("kestrel is held at step 1"), "{foreman}");
    let go_on = Mover::Judge(Judge::Person, Verdict::Approve);
    let let_pass = verdict(&failed, Verdict::Approve).expect("passes");
    let (operator, foreman) = tell(&failed, &let_pass, go_on);
    assert_eq!(
        operator,
        "The person approved at step 1:\n\nmind the gap\n\nStep 2 is open: see read_blueprint."
    );
    let without = notices(&failed, &let_pass, go_on, "kestrel", "");
    assert_eq!(
        without.operator.as_deref(),
        Some("The person approved at step 1. Step 2 is open: see read_blueprint.")
    );
    assert_eq!(foreman, "");
    let last = checked(&end(&passed), &report(0));
    assert!(
        tell(&end(&passed), &last, Mover::Checker(None))
            .0
            .contains("finish its tickets")
    );
}

/// Whatever anybody does in whatever order, a step ends as passed only after a report with nothing left to fix.
#[test]
fn random_work_never_passes_a_step_unseen() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut roll = |most: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % most
    };
    let kinds = StepKind::ALL;
    let (mut finished, mut holds) = (0, 0);
    for _ in 0..400 {
        let some: Vec<StepKind> = (0..=roll(3)).map(|_| kinds[roll(4) as usize]).collect();
        let mut blueprint = blueprint(&some);
        // The newest report on the open step said nothing that must be fixed, or it was let pass.
        for _ in 0..60 {
            let before = blueprint.clone();
            let mut clean_report = false;
            let files = [Files::Seen, Files::Unseen][roll(2) as usize];
            let next = match roll(8) {
                0 | 1 => end_step(&blueprint, "did it", files),
                2 | 3 => {
                    let open = blueprint
                        .open_step()
                        .map_or(&[][..], |at| &blueprint.steps[at].items);
                    let answers: Vec<_> = open
                        .iter()
                        .filter(|item| item.state == ItemState::Open)
                        .map(|item| {
                            let answer =
                                [ItemAnswer::Fixed, ItemAnswer::Declined][(roll(4) == 0) as usize];
                            (item.id, answer, "words".to_owned())
                        })
                        .collect();
                    answer_items(&blueprint, &answers)
                }
                4 | 5 => {
                    let open = blueprint
                        .open_step()
                        .map_or(&[][..], |at| &blueprint.steps[at].items);
                    let fixes: Vec<(u32, bool)> = open
                        .iter()
                        .filter(|item| matches!(item.state, ItemState::Fixed { .. }))
                        .filter_map(|item| match item.id {
                            ItemId::Blocking(n) => Some((n, roll(4) > 0)),
                            ItemId::Suggestion(_) => None,
                        })
                        .collect();
                    let new = [0, 0, 1][roll(3) as usize];
                    clean_report = new == 0 && fixes.iter().all(|(_, fixed)| *fixed);
                    let outcome = match roll(5) {
                        0 => Outcome::Failed("x".into()),
                        1 => {
                            clean_report = false;
                            says(Holding::ALL[1 + roll(2) as usize], &fixes)
                        }
                        _ => about(&fixes, new),
                    };
                    clean_report &= matches!(outcome, Outcome::Reported(_));
                    look(&blueprint, blueprint.count, &outcome, &[], "tree", 0)
                        .ok_or_else(|| Refusal::conflict("no check"))
                }
                6 => {
                    let verdicts = [Verdict::Continue, Verdict::Approve, Verdict::Refuse];
                    let judge = Judge::ALL[roll(2) as usize];
                    answer_hold(
                        &blueprint,
                        judge,
                        blueprint.count,
                        verdicts[roll(3) as usize],
                        "words",
                    )
                }
                _ => {
                    let mut wanted = Change {
                        reason: "why".into(),
                        ..Change::default()
                    };
                    if roll(2) == 0 {
                        wanted.criteria = Some(vec!["other".into()]);
                    } else {
                        wanted.later_steps = Some(vec![step(kinds[roll(4) as usize])]);
                    }
                    change(&blueprint, &wanted)
                }
            };
            let Ok(next) = next else { continue };
            if let Some(at) = before.open_step()
                && let Some(ended) = &next.steps[at].ended
            {
                let step = &next.steps[at];
                assert!(step.items.iter().all(|item| item.state != ItemState::Open));
                match ended {
                    Ended::Unchecked => assert_eq!(step.kind, StepKind::Research),
                    Ended::Passed => {
                        assert!(!step.items.iter().any(is_declined));
                        let settled = before.stage == Stage::Working
                            && !before.steps[at].look_due
                            && files == Files::Seen;
                        assert!(step.looks > 0 && (clean_report || settled), "{before:?}");
                    }
                    Ended::Approved { .. } => {
                        assert!(matches!(before.stage, Stage::Held { .. }));
                    }
                }
            }
            assert_eq!(next.open_step().is_none(), next.stage == Stage::Finished);
            assert!(next.count >= before.count);
            holds += u32::from(matches!(next.stage, Stage::Held { .. }));
            blueprint = next;
        }
        finished += u32::from(blueprint.stage == Stage::Finished);
    }
    assert!(
        finished > 100 && holds > 100,
        "{finished} finished, {holds} holds"
    );
}

/// A last build step with three criteria, checked once: the first holds, the second fails and the third could not be.
fn looked_once(goal: Holding) -> Blueprint {
    let mut filed = blueprint(&[StepKind::Build]);
    filed.steps[0].criteria = ["one", "two", "three"].map(str::to_owned).to_vec();
    let how = [Holding::Holds, Holding::Fails, Holding::Unchecked];
    let report = Report {
        criteria: says_of(&[(1, how[0]), (2, how[1]), (3, how[2])]),
        goals: says_of(&[(1, goal)]),
        ..Report::default()
    };
    checked(&end(&filed), &Outcome::Reported(report))
}

fn says_of(all: &[(usize, Holding)]) -> Vec<Judged> {
    let judged = |(number, holding): &(usize, Holding)| Judged {
        number: *number,
        holding: *holding,
        how: "looked".into(),
    };
    all.iter().map(judged).collect()
}

fn second(criteria: &[(usize, Holding)], fixes: &[(u32, bool)], breaks: usize) -> Outcome {
    let Outcome::Reported(report) = about(fixes, breaks) else {
        panic!("a report");
    };
    Outcome::Reported(Report {
        criteria: says_of(criteria),
        goals: vec![],
        ..report
    })
}

fn owed(blueprint: &Blueprint) -> (Option<&str>, Vec<usize>, Vec<usize>, Vec<usize>) {
    let owed = blueprint.owed().expect("an open step");
    let numbers = |all: &[(usize, &str)]| all.iter().map(|one| one.0).collect::<Vec<_>>();
    (
        owed.since,
        numbers(&owed.criteria),
        numbers(&owed.goals),
        numbers(&owed.held_criteria),
    )
}

#[test]
fn a_later_look_owes_only_what_did_not_hold() {
    let first = blueprint(&[StepKind::Build]);
    assert_eq!(owed(&first), (None, vec![1], vec![1], vec![]));
    let once = looked_once(Holding::Holds);
    assert_eq!(owed(&once), (Some("tree"), vec![2, 3], vec![], vec![1]));
    let held_goals = once.owed().expect("open").held_goals;
    assert_eq!(held_goals, [(1, "show the queue")]);
    // A goal that did not hold is owed like a criterion.
    assert_eq!(owed(&looked_once(Holding::Fails)).2, [1]);
}

#[test]
fn what_held_stays_on_the_step_with_the_look_that_saw_it() {
    let once = looked_once(Holding::Holds);
    let twice = checked(
        &end(&fix(&once, &[1])),
        &second(&[(2, Holding::Holds), (3, Holding::Holds)], &[(1, true)], 0),
    );
    assert_eq!(twice.stage, Stage::Finished);
    let last = twice.steps[0].seen.as_ref().expect("a look");
    let held: Vec<_> = last
        .criteria
        .iter()
        .map(|one| (one.words.as_str(), one.look))
        .collect();
    assert_eq!(held, [("one", 1), ("two", 2), ("three", 2)]);
    assert_eq!(last.goals[0].look, 1);
}

#[test]
fn a_new_finding_at_a_later_look_holds_the_blueprint_as_at_a_first_one() {
    let mut blueprint = looked_once(Holding::Holds);
    for _ in 0..2 {
        let report = second(&[(2, Holding::Holds), (3, Holding::Holds)], &[(1, true)], 1);
        let report = match blueprint.steps[0].looks {
            1 => report,
            _ => second(&[], &[(2, true)], 1),
        };
        let fixed = if blueprint.steps[0].looks == 1 { 1 } else { 2 };
        blueprint = checked(&end(&fix(&blueprint, &[fixed])), &report);
    }
    assert_eq!(held(&blueprint).1, &Reason::NotSettled);
}

#[test]
fn a_criterion_that_changed_is_the_only_held_one_to_be_owed_again() {
    let once = looked_once(Holding::Holds);
    let criteria = ["other", "two", "three"].map(str::to_owned).to_vec();
    let change_of = Change {
        reason: "why".into(),
        criteria: Some(criteria),
        ..Change::default()
    };
    let asked = change(&once, &change_of).expect("asks");
    let agreed = verdict(&asked, Verdict::Approve).expect("agreed");
    assert_eq!(owed(&agreed), (Some("tree"), vec![1, 2, 3], vec![], vec![]));
    let goals = Change {
        reason: "why".into(),
        goals: Some(vec!["show it all".into()]),
        ..Change::default()
    };
    let asked = change(&once, &goals).expect("asks");
    let agreed = verdict(&asked, Verdict::Approve).expect("agreed");
    assert_eq!(owed(&agreed), (Some("tree"), vec![2, 3], vec![1], vec![1]));
}

#[test]
fn a_step_that_became_the_last_build_step_since_its_look_gets_a_full_one() {
    let filed = blueprint(&[StepKind::Build, StepKind::Build]);
    let once = checked(&end(&filed), &report(1));
    assert_eq!(owed(&once), (Some("tree"), vec![], vec![], vec![1]));
    let less = Change {
        reason: "why".into(),
        later_steps: Some(vec![]),
        ..Change::default()
    };
    let last = change(&once, &less).expect("changes");
    assert_eq!(owed(&last), (None, vec![1], vec![1], vec![]));
}

#[test]
fn a_check_without_a_result_is_not_built_on() {
    let failed = Outcome::Failed("x".into());
    let first = checked(&end(&blueprint(&[StepKind::Build])), &failed);
    let again = verdict(&first, Verdict::Continue).expect("again");
    assert_eq!(owed(&again), (None, vec![1], vec![1], vec![]));
    let once = looked_once(Holding::Holds);
    let second_failed = checked(&end(&fix(&once, &[1])), &failed);
    let again = verdict(&second_failed, Verdict::Continue).expect("again");
    assert_eq!(again.steps[0].seen, once.steps[0].seen);
    // A report that is not taken is no look either.
    let unreadable = checked(&again, &second(&[], &[(1, true)], 0));
    assert!(matches!(held(&unreadable).1, Reason::CheckFailed { .. }));
    assert_eq!(unreadable.steps[0].seen, once.steps[0].seen);
}

#[test]
fn what_somebody_let_pass_is_not_owed_again() {
    let once = looked_once(Holding::Holds);
    let declined = end(&decline(&once, ItemId::Blocking(1)));
    let passed = verdict(&declined, Verdict::Approve).expect("passes");
    assert!(matches!(passed.stage, Stage::Checking { .. }));
    assert_eq!(owed(&passed), (Some("tree"), vec![3], vec![], vec![1]));
}

/// It was not asked, and a checker that says so all the same has found something.
#[test]
fn a_word_against_what_held_is_never_lost() {
    let once = looked_once(Holding::Holds);
    let answered = end(&fix(&once, &[1]));
    let rest = [(2, Holding::Holds), (3, Holding::Holds)];
    let broke = [(1, Holding::Fails), rest[0], rest[1]];
    let after = checked(&answered, &second(&broke, &[(1, true)], 0));
    let step = &after.steps[0];
    assert_eq!(step.items[1].criterion.as_deref(), Some("one"));
    assert_eq!((&after.stage, &step.ended), (&Stage::Working, &None));
    let held = &step.seen.as_ref().expect("a look").criteria;
    assert!(held.iter().all(|one| one.words != "one"), "{held:?}");
    let unsure = [(1, Holding::Unchecked), rest[0], rest[1]];
    let after = checked(&answered, &second(&unsure, &[(1, true)], 0));
    assert!(matches!(held_because(&after), Reason::NotChecked { .. }));
    let held = &after.steps[0].seen.as_ref().expect("a look").criteria;
    assert!(held.iter().all(|one| one.words != "one"), "{held:?}");
}

fn held_because(blueprint: &Blueprint) -> &Reason {
    held(blueprint).1
}
