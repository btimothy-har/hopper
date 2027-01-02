use super::*;

fn words(text: &str) -> Option<Words> {
    Some(Words::One(text.into()))
}

fn points(all: &[(&str, &str)]) -> Option<BTreeMap<String, Words>> {
    let all = all.iter();
    Some(
        all.map(|(a, b)| ((*a).to_owned(), Words::One((*b).into())))
            .collect(),
    )
}

fn file(name: &str, content: &[u8]) -> File {
    File {
        name: name.into(),
        content: content.to_vec(),
    }
}

fn change(path: &str, lines: &[&str]) -> FileChange {
    FileChange {
        path: path.into(),
        was: None,
        kind: ChangeKind::Changed,
        added: 1,
        removed: 1,
        cut: None,
        parts: vec![Part {
            now: 1,
            before: 1,
            lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        }],
    }
}

fn thing(kind: &str) -> DraftThing {
    DraftThing {
        kind: words(kind),
        name: words("Time for one page"),
        from: words("Run at 14:47"),
        ..DraftThing::default()
    }
}

fn version(name: &str, text: &str) -> DraftVersion {
    DraftVersion {
        name: words(name),
        text: words(text),
        ..DraftVersion::default()
    }
}

/// All eight kinds, and everything that a payload may have.
fn whole() -> (Draft, Vec<File>, Vec<FileChange>) {
    let step = |file: &str, text: &str| DraftStep {
        file: words(file),
        text: words(text),
    };
    let first = DraftStop {
        title: words("The second visit\nis fast"),
        words: words("Why.\n\n(A) Now it is kept.\n\n(B) Under its hash."),
        show: Some(vec![
            DraftThing {
                versions: Some(vec![
                    version("Before", "visit,ms\nfirst,812\nsecond,807"),
                    version("Now", "visit,ms\nfirst,820\nsecond,31"),
                ]),
                points: points(&[("(A)", "second")]),
                ..thing("table")
            },
            DraftThing {
                kind: words("code"),
                file: words("./src/thumbs.py"),
                lines: Some(Words::Number(2)),
                points: points(&[("B", "key = sha256(picture)")]),
                ..DraftThing::default()
            },
            DraftThing {
                file: words("log.txt"),
                ..thing("text")
            },
            DraftThing {
                text: words("a,b\n1,2"),
                draw: words("lines"),
                ..thing("chart")
            },
        ]),
    };
    let second = DraftStop {
        title: words("What you see"),
        words: None,
        show: Some(vec![
            DraftThing {
                text: words("flowchart LR\n  a[Hold the stock] --> b"),
                ..thing("diagram")
            },
            DraftThing {
                steps: Some(vec![
                    step("now.svg", "10:00 Ana opens Pay"),
                    step("a/b.png", ""),
                ]),
                ..thing("pictures")
            },
            DraftThing {
                url: words("http://localhost:3000/pay"),
                ..thing("link")
            },
            DraftThing {
                file: words("try.html"),
                ..thing("page")
            },
        ]),
    };
    let draft = Draft {
        title: words("Thumbnails are made once"),
        stops: Some(vec![first, second]),
    };
    let files = vec![
        file("log.txt", b"one\ntwo\n"),
        file("now.svg", b"<svg/>"),
        file("a/b.png", b"\x89PNG\r\n\x1a\n..."),
        file("try.html", b"<p data-place=\"Retry delay\">3 s</p>"),
    ];
    let lines = [
        " import x",
        "-key = name",
        "+key = sha256(picture)",
        " save(key)",
    ];
    (draft, files, vec![change("src/thumbs.py", &lines)])
}

fn refused(edit: impl FnOnce(&mut Draft, &mut Vec<File>)) -> String {
    let (mut draft, mut files, changes) = whole();
    edit(&mut draft, &mut files);
    let refusal = check(&draft, &files, &changes).expect_err("refused");
    refusal.message
}

fn first_thing(draft: &mut Draft) -> &mut DraftThing {
    let stop = &mut draft.stops.as_mut().expect("stops")[0];
    &mut stop.show.as_mut().expect("things")[0]
}

fn only(draft: &mut Draft, thing: DraftThing) {
    *first_thing(draft) = thing;
}

#[test]
fn a_payload_of_every_kind_is_taken_in_one_tidy_form() {
    let (draft, files, changes) = whole();
    let named = ["a/b.png", "log.txt", "now.svg", "try.html"].map(String::from);
    assert_eq!(draft.files(), named.clone().into());
    assert_eq!(draft.code(), ["src/thumbs.py".to_owned()].into());
    let checked = check(&draft, &files, &changes).expect("taken");
    assert_eq!(checked.files, named.into());
    assert_eq!(told(&checked, &files, &changes), Vec::<String>::new());
    let kinds = checked.stops.iter().flat_map(|stop| &stop.show);
    let kinds: Vec<_> = kinds.map(|thing| thing.shown.kind()).collect();
    let wanted = "table code text chart diagram pictures link page";
    assert_eq!(kinds.join(" "), wanted);
    assert_eq!(checked.stops[0].title, "The second visit is fast");
    let table = &checked.stops[0].show[0];
    assert_eq!(table.shown.version_names(), ["Before", "Now"]);
    let Shown::Table { versions } = &table.shown else {
        panic!("a table");
    };
    // A place that is named once counts in each version.
    assert!(versions.iter().all(|one| one.points["A"] == "second"));
    let code = &checked.stops[0].show[1];
    assert_eq!(code.name, "src/thumbs.py");
    let Shown::Code { versions } = &code.shown else {
        panic!("code");
    };
    assert_eq!(versions[0].content.lines.as_deref(), Some("2"));
    assert_eq!(stop_of(&checked.stops, "src/thumbs.py"), Some(1));
    assert_eq!(stop_of(&checked.stops, "src/other.py"), None);
}

#[test]
fn what_cannot_be_kept_is_refused_with_where_it_is() {
    let gone = refused(|_, files| files.retain(|file| file.name != "now.svg"));
    assert!(
        gone.starts_with("stop 2, thing 2, step 1: the file now.svg"),
        "{gone}"
    );
    let kind = refused(|draft, _| only(draft, thing("video")));
    let kinds = "code, text, table, chart, diagram, pictures, link or page";
    assert!(kind.starts_with("stop 1, thing 1 needs a `kind`"), "{kind}");
    assert!(kind.contains(kinds), "{kind}");
    let blank = DraftThing {
        text: words(" \n"),
        ..thing("text")
    };
    for empty in [thing("table"), blank] {
        let empty = refused(|draft, _| only(draft, empty.clone()));
        assert!(
            empty.starts_with("stop 1, thing 1 has no content: give it"),
            "{empty}"
        );
    }
    for nothing in ["", " \n"] {
        let empty = refused(|_, files| files[0].content = nothing.into());
        let said = "stop 1, thing 3 has no content: the file log.txt is empty";
        assert!(empty.starts_with(said), "{empty}");
    }
    for url in ["shop.html", "javascript:alert(1)", "http://a b", "//x"] {
        let link = DraftThing {
            url: words(url),
            ..thing("link")
        };
        let said = refused(|draft, _| only(draft, link));
        assert!(
            said.contains("http:// or https://") && !said.contains(url),
            "{said}"
        );
    }
    let no_picture = refused(|_, files| files[2].content = b"hello".to_vec());
    assert!(
        no_picture.contains("step 2: the file a/b.png is no picture"),
        "{no_picture}"
    );
    let no_text = refused(|_, files| files[0].content = vec![0xff, 0xfe]);
    assert!(no_text.contains("is no text"), "{no_text}");
    let outside = DraftThing {
        file: words("../secret"),
        ..thing("text")
    };
    let outside = refused(|draft, _| only(draft, outside));
    assert!(outside.contains("without `..`"), "{outside}");
    let code = DraftThing {
        file: words("src/none.py"),
        ..thing("code")
    };
    let code = refused(|draft, _| only(draft, code));
    assert!(
        code.contains("no file src/none.py in the repository"),
        "{code}"
    );
    let untitled = refused(|draft, _| draft.title = words(" \n"));
    assert!(untitled.contains("needs a `title`"), "{untitled}");
    let no_stops = refused(|draft, _| draft.stops = None);
    assert!(no_stops.contains("needs `stops`"), "{no_stops}");
}

#[test]
fn what_is_too_large_is_refused_with_what_to_do() {
    let long = "x".repeat(MAX_PAYLOAD + 1);
    let long = refused(|draft, _| first_thing(draft).versions = Some(vec![version("", &long)]));
    assert!(
        long.contains("stop 1, thing 1 has the most of it"),
        "{long}"
    );
    assert!(long.contains("put long content into files"), "{long}");
    let all = refused(|_, files| files[0].content = vec![b'x'; MAX_MADE]);
    assert!(
        all.contains("the file log.txt of stop 1, thing 3 has the most"),
        "{all}"
    );
    assert!(all.contains("At most 6 MB are kept"), "{all}");
    let (draft, mut files, changes) = whole();
    files.push(file("not-named.txt", &vec![b'x'; MAX_MADE]));
    let checked = check(&draft, &files, &changes).expect("nobody asked for that one");
    assert!(!checked.files.contains("not-named.txt"));
    assert_eq!(MAX_MADE + MAX_CHANGES, MAX_ALL);
}

/// Nothing that is kept stays out of the count, however small each of it is.
#[test]
fn many_small_things_are_too_large_together() {
    let step = DraftStep {
        file: words("now.svg"),
        text: words(&"x".repeat(500)),
    };
    let pictures = DraftVersion {
        steps: Some(vec![step; MAX_STEPS]),
        ..DraftVersion::default()
    };
    let link = DraftVersion {
        url: words(&format!("https://example.com/{}", "x".repeat(1900))),
        ..DraftVersion::default()
    };
    for (kind, one) in [("pictures", pictures), ("link", link)] {
        let many = DraftThing {
            versions: Some(vec![one; MAX_VERSIONS]),
            ..thing(kind)
        };
        let said = refused(|draft, _| {
            let stop = DraftStop {
                title: words("One"),
                show: Some(vec![many; MAX_THINGS]),
                ..DraftStop::default()
            };
            draft.stops = Some(vec![stop; MAX_STOPS]);
        });
        assert!(said.contains("put long content into files"), "{said}");
    }
    let (draft, files, mut changes) = whole();
    let other = change(&"d/".repeat(100), &[]);
    changes.extend(vec![other; MAX_CHANGES / 200]);
    let refusal = check(&draft, &files, &fit(changes, |_| false)).expect_err("too many");
    assert!(
        refusal.message.contains("files, which are too many"),
        "{refusal}"
    );
}

#[test]
fn a_letter_without_a_place_is_told_and_not_refused() {
    let (mut draft, files, changes) = whole();
    first_thing(&mut draft).points = points(&[("A", "third"), ("C", "row 2")]);
    let stops = draft.stops.as_mut().expect("stops");
    stops[1].words = words("(D) Nowhere. (E) is in the middle of a line.");
    let checked = check(&draft, &files, &changes).expect("taken");
    let said = told(&checked, &files, &changes);
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].starts_with("stop 1, thing 1: the place of (A) was not found"));
    assert!(said[1].starts_with("stop 1: (C) has a place and stands in front of no"));
    assert!(said[2].starts_with("stop 2: (D) has no place"));
}

#[test]
fn places_are_found_by_words_and_by_numbers() {
    use super::places::{is_in_code, is_there};
    let text = "Hold  the `stock`\nthen pay\n";
    for place in [
        "hold the stock",
        "then pay",
        "2",
        "line 1",
        "1-2",
        "Hold\nthen pay",
    ] {
        assert!(is_there(text, place), "{place:?}");
    }
    for place in ["sell", "line 3", "2-1", "0"] {
        assert!(!is_there(text, place), "{place:?}");
    }
    let mut code = change("a", &[" one", "-two", "+three"]);
    for (place, is_in) in [
        ("two", true),
        ("lines 1-2", true),
        ("line 3", false),
        ("four", false),
    ] {
        assert_eq!(is_in_code(&code, place), is_in, "{place:?}");
    }
    // Nobody can tell what is in the lines that were left out.
    code.cut = Some(Cut::Parts);
    assert!(is_in_code(&code, "four"));
}

fn spot(words: &str, number: Option<u32>) -> Spot {
    Spot {
        words: words.into(),
        number,
    }
}

fn one<T: Clone>(at: T) -> Option<Range<T>> {
    Some(Range {
        first: at.clone(),
        last: at,
    })
}

fn on_thing(stop: u32, thing: u32, version: u32, at: Option<Range<Spot>>) -> Place {
    Place::Thing {
        stop,
        thing,
        version,
        at,
    }
}

fn on_file(stop: Option<u32>, lines: Option<(Side, u32, Side, u32)>) -> Place {
    Place::File {
        path: "src/thumbs.py".into(),
        stop,
        at: lines.map(|(a, m, b, n)| Range {
            first: Line { side: a, number: m },
            last: Line { side: b, number: n },
        }),
    }
}

#[test]
fn a_place_is_said_in_words() {
    use Side::{Before, Now};
    let (draft, files, changes) = whole();
    let stops = check(&draft, &files, &changes).expect("taken").stops;
    let rows = Some(Range {
        first: spot("first", Some(1)),
        last: spot("second", Some(2)),
    });
    for (place, said) in [
        (Place::Stop { stop: 2 }, "Stop 2"),
        (
            on_thing(1, 1, 2, one(spot("second", Some(2)))),
            r#"Stop 1, "Time for one page", Now, row 2 "second""#,
        ),
        (
            on_thing(1, 1, 1, rows),
            r#"Stop 1, "Time for one page", Before, rows 1-2 "first" to "second""#,
        ),
        (
            on_thing(1, 3, 1, one(spot("", Some(2)))),
            r#"Stop 1, "Time for one page", line 2"#,
        ),
        (on_thing(2, 3, 1, None), r#"Stop 2, "Time for one page""#),
        (
            on_thing(2, 4, 1, one(spot("Retry delay", None))),
            r#"Stop 2, "Time for one page", "Retry delay""#,
        ),
        (
            on_file(Some(1), Some((Now, 2, Now, 3))),
            "Stop 1, src/thumbs.py, lines 2-3",
        ),
        (
            on_file(None, Some((Before, 2, Before, 2))),
            "src/thumbs.py, removed line 2",
        ),
        (
            on_file(None, Some((Before, 2, Now, 3))),
            "src/thumbs.py, removed line 2 to line 3",
        ),
        (on_file(None, None), "src/thumbs.py"),
    ] {
        let place = check_place(place, &stops, &changes).expect(said);
        assert_eq!(label(&place, &stops), said);
    }
    assert_eq!(
        label(&Place::Comment { number: 3 }, &stops),
        "Answer to comment 3"
    );
    let long = on_thing(2, 4, 1, one(spot(&"é".repeat(100), None)));
    assert!(label(&long, &stops).ends_with("é…\""));
}

#[test]
fn a_place_that_is_not_there_takes_no_comment() {
    use Side::{Before, Now};
    let (draft, files, changes) = whole();
    let stops = check(&draft, &files, &changes).expect("taken").stops;
    let turned = Some(Range {
        first: spot("second", Some(2)),
        last: spot("first", Some(1)),
    });
    for place in [
        Place::Stop { stop: 0 },
        Place::Stop { stop: 3 },
        on_thing(1, 5, 1, None),
        on_thing(1, 1, 3, None),
        on_thing(1, 1, 1, turned),
        on_thing(1, 1, 1, one(spot("", None))),
        // Code is a file, and a link has no places.
        on_thing(1, 2, 1, one(spot("key", None))),
        on_thing(2, 3, 1, one(spot("key", None))),
        on_file(Some(9), None),
        on_file(None, Some((Now, 4, Now, 4))),
        on_file(None, Some((Now, 2, Before, 2))),
        Place::File {
            path: "src/other.py".into(),
            stop: None,
            at: None,
        },
        Place::Comment { number: 1 },
    ] {
        let said = format!("{place:?}");
        assert!(check_place(place, &stops, &changes).is_err(), "{said}");
    }
    // A number where nothing is counted says nothing.
    let counted = on_thing(2, 4, 1, one(spot("Retry\ndelay", Some(7))));
    let plain = on_thing(2, 4, 1, one(spot("Retry delay", None)));
    assert_eq!(check_place(counted, &stops, &changes), Ok(plain));
}

#[test]
fn an_answer_stands_under_the_first_comment() {
    let under = |number| Ok(Place::Comment { number });
    assert_eq!(check_answer(3, Some((true, None))), under(3));
    assert_eq!(check_answer(3, Some((true, Some(1)))), under(1));
    assert!(check_answer(3, Some((false, None))).is_err());
    assert!(check_answer(3, None).is_err());
}

#[test]
fn comments_are_bounded_and_named_by_number_alone() {
    assert_eq!(comment(" hi\n"), Ok("hi".into()));
    assert!(comment(" ").is_err() && comment(&"a".repeat(MAX_COMMENT + 1)).is_err());
    assert!(check_unsent(MAX_UNSENT - 1).is_ok() && check_unsent(MAX_UNSENT).is_err());
    assert!(check_not_sent(false).is_ok() && check_not_sent(true).is_err());
    let number = WalkthroughNumber(12);
    assert_eq!(sent_words(number, &[4]), "Comment 4 on W12.");
    assert_eq!(
        sent_words(number, &[4, 5, 7]),
        "Comments 4, 5 and 7 on W12."
    );
}
