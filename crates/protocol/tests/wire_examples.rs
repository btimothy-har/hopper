//! Keeps `web/src/wire.ts` honest. It holds one example of each shape as the Rust side sends it, in a TypeScript file
//! that names the type each must satisfy. The web app's type check then fails when the two disagree.
//!
//! `make wire` writes the file. Without it, this test fails when the file is out of date.

use hopper_domain::attachments::AttachmentType;
use hopper_domain::blueprints::{
    self, Call, Check, Ended, Evidence, Held, Item, ItemId, ItemState, Judge, LastLook, NewStep,
    Ran, Reason, Seen, Stage, Step, StepKind, Unchecked, Used, account,
};
use hopper_domain::fleet::JobLevel;
use hopper_domain::outbox::{
    self, Answered, Content, OutboxNumber, Remark, Standing, Told, Unsure,
};
use hopper_domain::routines::{TimeOfDay, Weekday};
use hopper_domain::sign_in::SignInCode;
use hopper_domain::tickets::{
    BlueprintChoice, CloseReason, LabelColour, LinkKind, TicketNumber, TicketState, UpdateKind,
};
use hopper_domain::walkthroughs::{
    self, ChangeKind, Code, Compared, Cut, Draw, FileChange, FileType, Line, Part, Pictures, Place,
    Range, Shown, Side, Source, Spot, Stop, Thing, Version, WalkthroughNumber,
};
use hopper_domain::{AgentId, AttachmentId, FloorId, JobId, SessionId, WorksiteKey};
use hopper_protocol::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Debug, Write};
use std::path::Path;

const FILE: &str = "../../web/tests/wire/examples.ts";

#[derive(Default)]
struct Examples {
    types: BTreeSet<&'static str>,
    text: String,
}

impl Examples {
    fn add<T: Serialize>(&mut self, name: &str, kind: &'static str, many: &str, value: &T) {
        self.types.insert(kind);
        let json = serde_json::to_string_pretty(value).expect("writes");
        writeln!(
            self.text,
            "\nexport const {name} = {json} satisfies {kind}{many};"
        )
        .expect("a string");
    }

    /// One shape, which must also read back as it was.
    fn one<T: Serialize + DeserializeOwned + PartialEq + Debug>(
        &mut self,
        name: &str,
        kind: &'static str,
        value: T,
    ) -> T {
        self.add(name, kind, "", &value);
        reads_back(&value);
        value
    }

    /// Every form of a shape that has several. `tag` is the field that tells them apart.
    fn each<T: Serialize + DeserializeOwned + PartialEq + Debug>(
        &mut self,
        name: &str,
        kind: &'static str,
        tag: &str,
        values: &[T],
    ) {
        self.add(name, kind, "[]", &values);
        values.iter().for_each(reads_back);
        let forms = values.iter().map(|value| {
            let value = serde_json::to_value(value).expect("writes");
            value[tag].as_str().expect("a tag").to_owned()
        });
        self.words(
            &format!("{name}Forms"),
            kind,
            &format!("[\"{tag}\"]"),
            forms,
        );
    }

    /// A closed set of words. The type check fails for a word too many as well as for one too few.
    fn words(
        &mut self,
        name: &str,
        kind: &'static str,
        field: &str,
        words: impl IntoIterator<Item = String>,
    ) {
        self.types.insert(kind);
        let words: BTreeSet<String> = words.into_iter().collect();
        writeln!(self.text, "\nexport const {name} = {{").expect("a string");
        for word in words {
            writeln!(self.text, "  {}: true,", property(&word)).expect("a string");
        }
        writeln!(self.text, "}} satisfies Record<{kind}{field}, true>;").expect("a string");
    }

    fn file(&self) -> String {
        let types: String = self.types.iter().map(|t| format!("  {t},\n")).collect();
        format!(
            "// Written by `make wire` from crates/protocol/tests/wire_examples.rs. Do not edit.\n\n\
             import type {{\n{types}}} from \"../../src/wire\";\n{}",
            self.text
        )
    }
}

/// A word as TypeScript writes the name of a property.
fn property(word: &str) -> String {
    let is_plain = word.chars().all(|c| c.is_alphanumeric() || c == '_');
    if is_plain {
        word.to_owned()
    } else {
        format!("\"{word}\"")
    }
}

fn reads_back<T: Serialize + DeserializeOwned + PartialEq + Debug>(value: &T) {
    let json = serde_json::to_string(value).expect("writes");
    assert_eq!(serde_json::from_str::<T>(&json).expect("reads"), *value);
}

fn words<T: Serialize>(all: &[T]) -> Vec<String> {
    all.iter()
        .map(|word| match serde_json::to_value(word) {
            Ok(Value::String(word)) => word,
            other => panic!("not a word: {other:?}"),
        })
        .collect()
}

fn worksite() -> WorksiteKey {
    WorksiteKey::parse("/work/repo").expect("a worksite")
}

fn job() -> JobRef {
    JobRef {
        id: JobId::mint(1),
        name: "kestrel".into(),
    }
}

fn foreman() -> Person {
    Person::Foreman {
        agent_id: AgentId::mint(1),
        floor_id: FloorId::mint(1),
    }
}

fn operator() -> Person {
    Person::Operator {
        agent_id: AgentId::mint(2),
        floor_id: FloorId::mint(1),
        job: job(),
    }
}

/// A ticket with nothing on it.
fn new_ticket() -> Ticket {
    Ticket {
        worksite: worksite(),
        number: TicketNumber(4),
        conversation_id: 9,
        title: "Show the queue".into(),
        body: "On the board, in order.".into(),
        state: TicketState::New,
        rank: None,
        holder: None,
        held_since: None,
        assigned_to: None,
        done_by: None,
        closed_as: None,
        filed_by: Person::Human,
        parent: None,
        children: ChildCount::default(),
        open_waits: vec![],
        labels: vec![],
        branch: None,
        pull: None,
        created_at: 1_800_000_000_000,
        updated_at: 1_800_000_000_000,
    }
}

fn claimed_ticket() -> Ticket {
    Ticket {
        number: TicketNumber(7),
        conversation_id: 12,
        state: TicketState::Claimed,
        holder: Some(operator()),
        held_since: Some(1_800_000_050_000),
        assigned_to: Some(job()),
        filed_by: foreman(),
        parent: Some(TicketNumber(4)),
        children: ChildCount { all: 2, closed: 1 },
        open_waits: vec![TicketNumber(5)],
        labels: vec![TicketLabel {
            name: "web".into(),
            colour: LabelColour::Cyan,
        }],
        branch: Some("job/show-the-queue".into()),
        pull: Some("https://example.com/pull/7".into()),
        ..new_ticket()
    }
}

fn other_ticket() -> TicketRef {
    TicketRef {
        number: TicketNumber(5),
        title: "Store the queue".into(),
        state: TicketState::Closed,
        closed_as: Some(CloseReason::Merged),
    }
}

fn attachment(removed_at: Option<i64>) -> Attachment {
    Attachment {
        id: AttachmentId::mint(1),
        name: "the board.png".into(),
        kind: AttachmentType::Png,
        size: 34_512,
        removed_at,
    }
}

fn conversations() -> Vec<Conversation> {
    let about = |id, about| Conversation {
        id,
        worksite: worksite(),
        about,
        unread: 2,
        unanswered: 1,
        read_through: 0,
    };
    vec![
        about(
            1,
            ConversationKind::Channel {
                name: "general".into(),
                description: "What fits no other channel".into(),
                archived_at: None,
            },
        ),
        about(
            9,
            ConversationKind::Ticket {
                number: TicketNumber(4),
                title: "Show the queue".into(),
                state: TicketState::New,
                parent: Some(TicketNumber(1)),
            },
        ),
        about(12, ConversationKind::Direct { agent: operator() }),
    ]
}

fn check_account() -> CheckAccount {
    let command = "cargo test --workspace";
    let took = |from, to| Ran::Took { from, to };
    let calls = [
        ("shell", command, took(0, 1_560_000)),
        ("shell", command, took(1_560_000, 1_800_000)),
        ("read", "src/sum.rs", took(1_500_000, 1_500_400)),
        (
            "shell",
            "make lint",
            Ran::Unanswered {
                from: Some(2_880_000),
            },
        ),
        ("shell", "ls", Ran::Unanswered { from: None }),
    ];
    let calls = calls.map(|(tool, about, ran)| Call {
        tool: tool.into(),
        about: about.into(),
        is_command: tool == "shell",
        ran,
    });
    CheckAccount {
        account: account(&calls, 3_600_000),
    }
}

fn agents() -> Vec<Agent> {
    let line = "Sign in again".to_owned();
    let states = [
        AgentState::Starting { line: None },
        AgentState::Idle,
        AgentState::Working,
        AgentState::Done,
        AgentState::Blocked {
            on: WaitsFor::SignIn,
            line: line.clone(),
        },
        AgentState::Failed { line },
        AgentState::Unknown,
        AgentState::Ended {
            why: "The program ended by itself".into(),
            again: None,
        },
        AgentState::Ended {
            why: "The program ended by itself".into(),
            again: Some(TryAgain { tries: 3, at: 7 }),
        },
        AgentState::Stopped,
        AgentState::Closed {
            note: Some("Its working copy was removed".into()),
        },
        AgentState::Closed { note: None },
    ];
    let agent = |state| Agent {
        person: operator(),
        worksite: worksite(),
        conversation_id: 12,
        state,
        since: Some(1_800_000_000_000),
        holds: vec![other_ticket()],
        copy: Some(Copy {
            path: "/work/copies/repo/kestrel".into(),
            branch: "job/kestrel".into(),
        }),
        level: Some(JobLevel::High),
        checking: Some(2),
        outdated: true,
    };
    let mut all: Vec<Agent> = states.map(agent).into();
    all.push(Agent {
        person: foreman(),
        since: None,
        holds: vec![],
        copy: None,
        level: None,
        checking: None,
        outdated: false,
        ..agent(AgentState::Idle)
    });
    all
}

fn transcript() -> Vec<TranscriptEntry> {
    let text = || "Ready when you are.".to_owned();
    let call = || "call-1".to_owned();
    [
        Said::Told { text: text() },
        Said::Said { text: text() },
        Said::Thought { text: text() },
        Said::Called {
            call: call(),
            tool: "bash".into(),
            arguments: serde_json::json!({"command": "git status"}),
        },
        Said::Returned {
            call: call(),
            text: text(),
            failed: false,
        },
        Said::Shortened { summary: text() },
        Said::Failed { text: text() },
    ]
    .into_iter()
    .map(|said| TranscriptEntry {
        at: Some(1_800_000_000_000),
        said,
    })
    .collect()
}

fn blueprint(stage: Stage) -> Blueprint {
    let text = || "It breaks on an empty queue.".to_owned();
    let step = |kind, ended| Step {
        kind,
        goal: "Show the queue in order".into(),
        criteria: vec!["The first ticket is on top".into()],
        result: None,
        looks: 0,
        look_due: true,
        seen: None,
        items: vec![],
        checks: vec![],
        ended,
    };
    let evidence = |seen| {
        Some(Evidence {
            seen,
            how: "`cargo test empty_queue`".into(),
        })
    };
    let items = [
        (ItemId::Blocking(1), ItemState::Open),
        (ItemId::Blocking(2), ItemState::Fixed { answer: text() }),
        (ItemId::Blocking(3), ItemState::Resolved),
        (
            ItemId::Suggestion(1),
            ItemState::Declined { answer: text() },
        ),
        (ItemId::Suggestion(2), ItemState::Accepted),
    ];
    let approved = Ended::Approved {
        by: Judge::Person,
        text: "Good enough".into(),
    };
    Blueprint {
        id: 6,
        worksite: worksite(),
        operator: operator(),
        blueprint: blueprints::Blueprint {
            goals: vec!["The board shows what comes next".into()],
            tickets: vec![TicketNumber(4)],
            steps: vec![
                step(StepKind::Research, Some(Ended::Unchecked)),
                step(StepKind::Design, Some(Ended::Passed)),
                step(StepKind::Spec, Some(approved)),
                Step {
                    result: Some("The board reads the ranks".into()),
                    looks: 2,
                    look_due: false,
                    seen: Some(LastLook {
                        tree: "a1b2c3d".into(),
                        whole: true,
                        criteria: vec![Held {
                            words: "The first ticket is on top".into(),
                            look: 1,
                        }],
                        goals: vec![],
                    }),
                    checks: vec![
                        Check {
                            number: 1,
                            used: vec![],
                            started_at: None,
                            ended_at: None,
                            limit_ms: None,
                        },
                        Check {
                            number: 2,
                            used: vec![Used {
                                model: "a-model".into(),
                                input: 12_000,
                                output: 1_300,
                                cache_read: 240_000,
                                cache_write: 8_000,
                            }],
                            started_at: Some(1_800_000_000_000),
                            ended_at: Some(1_800_000_060_000),
                            limit_ms: Some(3_600_000),
                        },
                    ],
                    items: items
                        .map(|(id, state)| Item {
                            id,
                            text: text(),
                            criterion: (id == ItemId::Blocking(3))
                                .then(|| "An empty queue shows nothing".into()),
                            evidence: match id {
                                ItemId::Blocking(1) => evidence(Seen::Reproduced),
                                ItemId::Blocking(2) => evidence(Seen::Read),
                                ItemId::Blocking(_) | ItemId::Suggestion(_) => None,
                            },
                            remark: Some("It still does".into()),
                            state,
                        })
                        .into(),
                    ..step(StepKind::Build, None)
                },
                step(StepKind::Build, None),
            ],
            stage,
            count: 3,
        },
        created_at: 1_800_000_000_000,
        updated_at: 1_800_000_060_000,
    }
}

fn held() -> Vec<Blueprint> {
    let change = blueprints::Change {
        reason: "The ticket changed".into(),
        goals: None,
        criteria: Some(vec!["The oldest ticket is on top".into()]),
        later_steps: Some(vec![NewStep {
            kind: StepKind::Research,
            goal: "Find out who reads it".into(),
            criteria: vec![],
        }]),
    };
    [
        Reason::Declined,
        Reason::NotSettled,
        Reason::CheckFailed {
            why: "The engine did not answer in time".into(),
        },
        Reason::NotChecked {
            what: vec![Unchecked {
                criterion: "It prints on paper".into(),
                missing: "A printer".into(),
            }],
        },
        Reason::ChangeAsked { change },
    ]
    .map(|because| blueprint(Stage::Held { hold: 3, because }))
    .into()
}

fn changes() -> Vec<Change> {
    let number = TicketNumber(4);
    [
        ChangeBody::TicketFiled { number },
        ChangeBody::TicketMoved {
            number,
            state: TicketState::Ready,
        },
        ChangeBody::TicketEdited { number },
        ChangeBody::TicketAssigned {
            number,
            job_id: Some(JobId::mint(1)),
        },
        ChangeBody::TicketAssigned {
            number,
            job_id: None,
        },
        ChangeBody::ScratchpadChanged { entry: 3 },
        ChangeBody::WorksiteAdded,
        ChangeBody::WorksiteChanged,
        ChangeBody::Posted {
            conversation_id: 1,
            post_id: 20,
            ticket: None,
        },
        ChangeBody::Posted {
            conversation_id: 9,
            post_id: 21,
            ticket: Some(number),
        },
        ChangeBody::ChannelChanged { conversation_id: 1 },
        ChangeBody::Read { conversation_id: 1 },
        ChangeBody::Receipt {
            conversation_id: 9,
            post_id: 21,
        },
        ChangeBody::AgentChanged {
            agent_id: AgentId::mint(2),
        },
        ChangeBody::BlueprintChanged { blueprint_id: 6 },
        ChangeBody::SummaryChanged { conversation_id: 1 },
        ChangeBody::RoutinesChanged,
        ChangeBody::WalkthroughChanged {
            number: WalkthroughNumber(12),
            ticket: number,
        },
        ChangeBody::OutboxChanged {
            number: OutboxNumber(7),
            ticket: number,
        },
    ]
    .into_iter()
    .zip(41..)
    .map(|(body, id)| Change {
        id,
        at: 1_800_000_000_000,
        worksite: worksite(),
        body,
    })
    .collect()
}

/// One of each kind of thing.
fn things() -> Vec<Thing> {
    fn versions<T>(content: T) -> Vec<Version<T>> {
        let points = [("A".to_owned(), "second".to_owned())].into();
        vec![Version {
            name: "Now".into(),
            content,
            points,
        }]
    }
    let text = || Source::Text {
        text: "visit,ms\nfirst,820\nsecond,31".into(),
    };
    let file = |name: &str| Source::File { file: name.into() };
    let shown = [
        Shown::Code {
            versions: versions(Code {
                file: "src/thumbs.py".into(),
                lines: Some("10-32".into()),
            }),
        },
        Shown::Text {
            versions: versions(file("log.txt")),
        },
        Shown::Table {
            versions: versions(text()),
        },
        Shown::Chart {
            draw: Draw::Bars,
            versions: versions(text()),
        },
        Shown::Diagram {
            versions: versions(text()),
        },
        Shown::Pictures {
            versions: versions(Pictures {
                steps: vec![walkthroughs::Step {
                    file: "now.png".into(),
                    text: "The second visit".into(),
                }],
            }),
        },
        Shown::Link {
            versions: versions(walkthroughs::Link {
                url: "http://localhost:3000/".into(),
            }),
        },
        Shown::Page {
            versions: versions(file("try.html")),
        },
    ];
    let thing = |shown| Thing {
        name: "Time for one page".into(),
        from: "Run at 14:47".into(),
        shown,
    };
    shown.map(thing).into()
}

fn comments() -> Vec<Comment> {
    let row = Spot {
        words: "second".into(),
        number: Some(2),
    };
    let line = |side, number| Line { side, number };
    let places = [
        (Place::Stop { stop: 1 }, "Stop 1"),
        (
            Place::Thing {
                stop: 1,
                thing: 3,
                version: 1,
                at: Some(Range {
                    first: row.clone(),
                    last: row,
                }),
            },
            r#"Stop 1, "Time for one page", Now, row 2 "second""#,
        ),
        (
            Place::File {
                path: "src/thumbs.py".into(),
                stop: None,
                at: Some(Range {
                    first: line(Side::Before, 11),
                    last: line(Side::Now, 11),
                }),
            },
            "src/thumbs.py, removed line 11 to line 11",
        ),
        (Place::Comment { number: 1 }, "Answer to comment 1"),
    ];
    let comment = |(number, (place, label)): (u32, (Place, &str))| Comment {
        number,
        author: if number == 4 {
            operator()
        } else {
            Person::Human
        },
        place,
        label: label.into(),
        text: "Is that with an empty disk cache?".into(),
        at: 1_800_000_000_000,
        sent_at: (number != 3).then_some(1_800_000_040_000),
    };
    (1..).zip(places).map(comment).collect()
}

fn walkthrough() -> Walkthrough {
    Walkthrough {
        worksite: worksite(),
        number: WalkthroughNumber(12),
        ticket: other_ticket(),
        title: "Thumbnails are made once".into(),
        author: operator(),
        at: 1_800_000_000_000,
        newer: Some(WalkthroughNumber(14)),
        stop_count: 1,
        sent: 3,
        unsent: 1,
        unread: 1,
        read_through: 3,
    }
}

fn walkthrough_detail() -> WalkthroughDetail {
    let file = |path: &str, kind, cut, stop| ChangedFile {
        path: path.into(),
        was: None,
        kind,
        added: 1,
        removed: 1,
        cut,
        stop,
    };
    WalkthroughDetail {
        walkthrough: walkthrough(),
        shows: Some(Compared::Commits {
            pulls: vec!["https://git.example/pulls/12".into()],
            from: Some("5".repeat(40)),
            to: "7".repeat(40),
        }),
        stops: vec![Stop {
            title: "The second visit is fast".into(),
            words: "(A) Now a thumbnail is kept.".into(),
            show: things(),
        }],
        files: vec![WalkthroughFile {
            name: "now.png".into(),
            kind: FileType::Png,
            size: 34_512,
        }],
        changes: vec![
            file("src/thumbs.py", ChangeKind::Changed, None, Some(1)),
            file("logo.png", ChangeKind::New, Some(Cut::Binary), None),
        ],
        comments: comments(),
    }
}

fn outbox_text() -> OutboxText {
    OutboxText {
        worksite: worksite(),
        number: OutboxNumber(7),
        ticket: other_ticket(),
        title: "Review of pull request 63".into(),
        to: "Tomas Reed".into(),
        purpose: "This asks Tomas for one change before his work goes in.".into(),
        author: operator(),
        at: 1_800_000_000_000,
        version_at: 1_800_000_060_000,
        standing: Standing {
            version: 2,
            approvals: 1,
            stage: outbox::Stage::Approved {
                at: 1_800_000_120_000,
            },
        },
        stop_within: Some(4200),
        unsent: 0,
    }
}

fn outbox_detail() -> OutboxDetail {
    let content = Content {
        title: "Review of pull request 63".into(),
        to: "Tomas Reed".into(),
        context: "This asks Tomas for one change before his work goes in.".into(),
        text: "Thank you, this is the right way to do it.".into(),
        remarks: vec![
            Remark {
                path: "src/stock.ts".into(),
                side: Side::Now,
                first: 14,
                last: 14,
                commit: "5".repeat(40),
                code: vec!["+  return entry.count;".into()],
                text: "This breaks for a tea that was never there.".into(),
                answers: None,
            },
            Remark {
                path: "src/page.ts".into(),
                side: Side::Before,
                first: 28,
                last: 28,
                commit: "7".repeat(40),
                code: vec!["-if (count < 5) warn();".into()],
                text: "Yes, as you say.".into(),
                answers: Some(Answered {
                    id: "T_1".into(),
                    who: "Nora Lind".into(),
                    text: "Was this right before?".into(),
                }),
            },
        ],
        evidence: Some("The warehouse says so in #12.".into()),
        command: "send-review 63".into(),
        last_line: true,
    };
    let edited = Content {
        text: "Thank you.".into(),
        evidence: None,
        ..content.clone()
    };
    let version = |number, author, content| TextVersion {
        number,
        author,
        at: 1_800_000_000_000,
        content,
    };
    let comment = |number, place, label: &str, sent_at| TextComment {
        number,
        version: 1,
        place,
        label: label.into(),
        text: "Shorter, please.".into(),
        at: 1_800_000_030_000,
        sent_at,
    };
    OutboxDetail {
        text: outbox_text(),
        versions: vec![
            version(1, operator(), content),
            version(2, Person::Human, edited),
        ],
        comments: vec![
            comment(
                1,
                outbox::Place::Text { first: 1, last: 1 },
                r#"Version 1, line 1 "Thank you, this is the right way to do it.""#,
                Some(1_800_000_040_000),
            ),
            comment(
                2,
                outbox::Place::Remark { number: 1 },
                "Version 1, remark 1 at src/stock.ts, line 14",
                None,
            ),
        ],
    }
}

fn outbox_stages() -> Vec<outbox::Stage> {
    let at = 1_800_000_000_000;
    vec![
        outbox::Stage::Waiting,
        outbox::Stage::Returned { at },
        outbox::Stage::Approved { at },
        outbox::Stage::Sending { at },
        outbox::Stage::Sent {
            at,
            told: Told::Person,
        },
        outbox::Stage::NotSent {
            at,
            told: Told::Command {
                said: "Not Found (HTTP 404)".into(),
            },
        },
        outbox::Stage::Unknown {
            at,
            because: Unsure::TookTooLong,
            said: String::new(),
        },
        outbox::Stage::Refused {
            at,
            why: "We do not answer there.".into(),
        },
        outbox::Stage::TakenBack { at },
    ]
}

fn examples() -> String {
    let mut out = Examples::default();

    out.words(
        "errorKinds",
        "ErrorKind",
        "",
        words(&[
            ErrorKind::Invalid,
            ErrorKind::Unauthorized,
            ErrorKind::Forbidden,
            ErrorKind::NotFound,
            ErrorKind::Conflict,
            ErrorKind::Unavailable,
            ErrorKind::Internal,
        ]),
    );
    out.words("ticketStates", "TicketState", "", words(TicketState::ALL));
    out.words("closeReasons", "CloseReason", "", words(CloseReason::ALL));
    out.words("labelColours", "LabelColour", "", words(LabelColour::ALL));
    out.words("linkKinds", "LinkKind", "", words(LinkKind::ALL));
    out.words("updateKinds", "UpdateKind", "", words(UpdateKind::ALL));

    out.one(
        "refused",
        "ErrorResponse",
        ErrorResponse {
            error: ErrorKind::Conflict,
            message: "ticket #4 is closed".into(),
        },
    );
    out.each(
        "people",
        "Person",
        "kind",
        &[Person::Human, Person::Program, foreman(), operator()],
    );
    out.one(
        "me",
        "Me",
        Me {
            person: Person::Human,
        },
    );
    out.one(
        "link",
        "LinkResponse",
        LinkResponse {
            path: "/sign-in#t=0123456789abcdef".into(),
        },
    );
    out.one(
        "code",
        "CodeResponse",
        CodeResponse {
            code: SignInCode::mint(12_345),
        },
    );
    out.one(
        "signIn",
        "SignIn",
        SignIn {
            code: "012 345".into(),
        },
    );
    out.one(
        "signInByLink",
        "SignInByLink",
        SignInByLink {
            token: "0123456789abcdef".into(),
        },
    );

    out.one(
        "worksites",
        "WorksitesResponse",
        WorksitesResponse {
            worksites: vec![Worksite {
                key: worksite(),
                label: "repo".into(),
                former: vec![WorksiteKey::parse("/work/old").expect("a worksite")],
            }],
            inactive: vec![Worksite {
                key: worksite(),
                label: "old".into(),
                former: vec![],
            }],
        },
    );
    out.one(
        "actOnWorksite",
        "ActOnWorksite",
        ActOnWorksite {
            worksite: worksite(),
            action: WorksiteAction::MakeInactive,
        },
    );
    out.one(
        "addWorksite",
        "AddWorksite",
        AddWorksite {
            key: worksite(),
            label: Some("Main".into()),
        },
    );

    out.one(
        "renameWorksite",
        "RenameWorksite",
        RenameWorksite {
            worksite: worksite(),
            label: "Main".into(),
        },
    );
    let new = WorksiteKey::parse("/work/renamed").expect("a worksite");
    out.one(
        "lookAtFolder",
        "LookAtFolder",
        LookAtFolder {
            worksite: worksite(),
            folder: new.clone(),
        },
    );
    out.one(
        "changeFolder",
        "ChangeFolder",
        ChangeFolder {
            worksite: worksite(),
            folder: new,
            label: Some("shop".into()),
        },
    );
    out.one(
        "folderLook",
        "FolderLook",
        FolderLook {
            restarts: vec![Person::Foreman {
                agent_id: AgentId::mint(1),
                floor_id: FloorId::mint(1),
            }],
            new_checkout: true,
        },
    );
    out.one(
        "folder",
        "FolderResponse",
        FolderResponse { is_there: false },
    );
    out.one(
        "exportWorksite",
        "ExportWorksite",
        ExportWorksite {
            worksite: worksite(),
        },
    );
    out.one(
        "exportedFile",
        "Export",
        Export {
            id: "00000000000000a1".into(),
            size: 52_000,
            open_jobs: vec!["kestrel".into()],
        },
    );
    out.one(
        "importedFile",
        "Import",
        Import {
            id: "00000000000000a2".into(),
            name: "repo".into(),
            folder: "/old/repo".into(),
            made_at: 1_800_000_000_000,
            channels: 2,
            tickets: 14,
            posts: 230,
            notes: 9,
            routines: 1,
            open_jobs: vec!["kestrel".into()],
            setup: Some("make ready".into()),
            had_copies_folder: true,
        },
    );
    out.one(
        "takeIn",
        "TakeIn",
        TakeIn {
            folder: worksite(),
            with_setup: true,
        },
    );

    let engines = EngineChoice {
        operator: Some("one".into()),
        ..EngineChoice::default()
    };
    let job_high = ModelChoice {
        model: Some("a-model".into()),
        effort: Some("high".into()),
    };
    let models = ModelsChoice {
        job_high,
        ..ModelsChoice::default()
    };
    let models = BTreeMap::from([("one".to_owned(), models)]);
    let copies = CopiesChoice {
        folder: Some("/big/copies".into()),
        only: Some(vec!["libs/shared".into()]),
    };
    out.one(
        "settings",
        "SettingsResponse",
        SettingsResponse {
            file: "/home/me/.config/hopper/settings.json".into(),
            version: "00".into(),
            problem: None,
            engines: engines.clone(),
            worksite_engines: BTreeMap::from([(worksite(), engines.clone())]),
            models: models.clone(),
            worksite_models: BTreeMap::from([(worksite(), models.clone())]),
            copies: BTreeMap::from([(worksite(), copies.clone())]),
            check_minutes: 60,
            leftover_days: 30,
            backups: 7,
            log_days: 7,
            port: 7430,
            hosts: vec!["job.example.net".into()],
            setup: BTreeMap::from([(worksite(), "make".into())]),
            waits_for_restart: vec!["port".into()],
            known_engines: vec!["one".into(), "two".into()],
        },
    );
    out.one(
        "editSettings",
        "EditSettings",
        EditSettings {
            version: "00".into(),
            engines: Some(engines.clone()),
            worksite_engines: Some(BTreeMap::from([(worksite(), engines)])),
            models: Some(models.clone()),
            worksite_models: Some(BTreeMap::from([(worksite(), models)])),
            copies: Some(BTreeMap::from([(worksite(), copies)])),
            setup: Some(BTreeMap::from([(worksite(), "make".into())])),
            check_minutes: Some(90),
            leftover_days: Some(0),
            backups: Some(3),
            log_days: None,
            hosts: Some(vec!["box.example.net".into()]),
        },
    );
    out.one(
        "engines",
        "EnginesResponse",
        EnginesResponse {
            engines: vec![
                EngineState {
                    name: "one".into(),
                    version: Some("1.2".into()),
                    problem: None,
                    offers: Some(ModelsOffered {
                        models: vec![OfferedModel {
                            name: "maker/a-model".into(),
                            label: "A model".into(),
                            group: Some("maker".into()),
                            efforts: vec!["low".into()],
                        }],
                        models_problem: Some("the list could not be read".into()),
                        efforts: vec!["low".into(), "high".into()],
                        subagent_model: true,
                        subagent_effort: false,
                    }),
                },
                EngineState {
                    name: "two".into(),
                    version: None,
                    problem: Some("two is not installed".into()),
                    offers: None,
                },
            ],
        },
    );

    out.one(
        "tickets",
        "TicketsResponse",
        TicketsResponse {
            tickets: vec![
                new_ticket(),
                Ticket {
                    state: TicketState::Ready,
                    rank: Some(1),
                    ..new_ticket()
                },
                claimed_ticket(),
                Ticket {
                    state: TicketState::Done,
                    done_by: Some(operator()),
                    ..new_ticket()
                },
                Ticket {
                    state: TicketState::Closed,
                    closed_as: Some(CloseReason::Completed),
                    ..new_ticket()
                },
            ],
            more: false,
        },
    );
    out.one(
        "ticketDetail",
        "TicketDetail",
        TicketDetail {
            ticket: claimed_ticket(),
            parent_ticket: Some(TicketRef {
                number: TicketNumber(4),
                title: "Show the queue".into(),
                state: TicketState::New,
                closed_as: None,
            }),
            child_tickets: vec![other_ticket()],
            waits_for: vec![other_ticket()],
            links: vec![Link {
                kind: LinkKind::Branch,
                value: "job/show-the-queue".into(),
                author: operator(),
                at: 1_800_000_060_000,
            }],
        },
    );
    out.one(
        "fileTicket",
        "FileTicket",
        FileTicket {
            worksite: worksite(),
            title: "Show the queue".into(),
            body: "On the board, in order.".into(),
            parent: None,
            waits_for: vec![TicketNumber(5)],
            labels: vec!["web".into()],
            key: Some("a-key-of-its-own".into()),
        },
    );
    let act = |action| ActOnTicket {
        action,
        text: "why".into(),
        branch: None,
        pull: None,
    };
    out.each(
        "actions",
        "ActOnTicket",
        "action",
        &[
            act(TicketAction::Promote { rank: None }),
            act(TicketAction::Promote { rank: Some(2) }),
            act(TicketAction::Rerank { rank: 1 }),
            act(TicketAction::Claim),
            act(TicketAction::Block),
            act(TicketAction::Finish),
            act(TicketAction::Release { rank: None }),
            act(TicketAction::Return { rank: Some(1) }),
            act(TicketAction::Close {
                reason: CloseReason::Merged,
            }),
        ],
    );
    out.one(
        "editTicket",
        "EditTicket",
        EditTicket {
            title: Some("Show the whole queue".into()),
            body: Some("In order.".into()),
            parent: Some(None),
            waits_for: Some(vec![]),
            labels: Some(vec!["web".into()]),
        },
    );
    out.one("editNothing", "EditTicket", EditTicket::default());
    out.each(
        "seenHolders",
        "SeenHolder",
        "kind",
        &[
            SeenHolder::Human,
            SeenHolder::Foreman {
                agent_id: AgentId::mint(1),
            },
            SeenHolder::Operator {
                job_id: JobId::mint(1),
            },
        ],
    );
    out.one(
        "assignTicket",
        "AssignTicket",
        AssignTicket {
            job_id: JobId::mint(1),
            text: Some("Start in list.rs.".into()),
            rules: vec![12],
            limits: vec!["Leave the API as it is.".into()],
            blueprint: Some(BlueprintChoice::Needed),
            seen_holder: Some(SeenHolder::Human),
            key: Some("a-key-of-its-own".into()),
        },
    );
    out.one(
        "assigned",
        "AssignResponse",
        AssignResponse {
            assigned: true,
            ticket: claimed_ticket(),
        },
    );
    out.one(
        "labels",
        "LabelsResponse",
        LabelsResponse {
            labels: vec![TicketLabel {
                name: "web".into(),
                colour: LabelColour::Cyan,
            }],
        },
    );

    let routine = Routine {
        id: 4,
        worksite: worksite(),
        name: "Morning look".into(),
        words: "Look at the open pull requests, the board and anything that got stuck.".into(),
        channel: "general".into(),
        channel_archived: false,
        days: vec![Weekday::Monday, Weekday::Friday]
            .try_into()
            .expect("days"),
        time: TimeOfDay::parse("08:00").expect("a time"),
        zone: "Europe/Berlin".into(),
        next_at: Some(1_800_000_000_000),
        last_run_at: Some(1_799_900_000_000),
    };
    let off = Routine {
        next_at: None,
        last_run_at: None,
        ..routine.clone()
    };
    out.one(
        "routines",
        "RoutinesResponse",
        RoutinesResponse {
            routines: vec![routine, off],
        },
    );
    out.one("editRoutine", "EditRoutine", EditRoutine { on: false });

    out.each("conversations", "Conversation", "kind", &conversations());
    out.one(
        "conversationList",
        "ConversationsResponse",
        ConversationsResponse {
            conversations: conversations(),
        },
    );
    let summary = out.one(
        "channelSummary",
        "ChannelSummary",
        ChannelSummary {
            text: "The next release is being put together.\n\nShall it wait for the banner?".into(),
            through: 20,
            as_of: 1_800_000_000_000,
            posts_since: 2,
        },
    );
    for (name, summary) in [
        ("summaryOfAChannel", Some(summary)),
        ("noSummaryOfAChannel", None),
    ] {
        out.one(
            name,
            "ChannelSummaryResponse",
            ChannelSummaryResponse { summary },
        );
    }
    out.one(
        "posts",
        "PostsResponse",
        PostsResponse {
            conversation: conversations().remove(1),
            posts: vec![
                Post {
                    id: 18,
                    number: 12,
                    author: Person::Human,
                    at: 1_800_000_000_000,
                    text: String::new(),
                    change: Some(UpdateKind::Filed),
                    receipts: vec![],
                    attachments: vec![],
                    comments: None,
                    text_comments: None,
                },
                Post {
                    id: 21,
                    number: 14,
                    author: operator(),
                    at: 1_800_000_010_000,
                    text: "Which order?".into(),
                    change: None,
                    receipts: [
                        Progress::Posted,
                        Progress::Taken {
                            at: 1_800_000_020_000,
                        },
                        Progress::Answered {
                            at: 1_800_000_020_000,
                            by: 15,
                        },
                    ]
                    .map(|progress| Receipt {
                        agent: foreman(),
                        progress,
                    })
                    .into(),
                    attachments: vec![attachment(None), attachment(Some(1_800_000_030_000))],
                    comments: None,
                    text_comments: None,
                },
                Post {
                    id: 22,
                    number: 15,
                    author: Person::Human,
                    at: 1_800_000_040_000,
                    text: "Comments 1 and 2 on W12.".into(),
                    change: None,
                    receipts: vec![],
                    attachments: vec![],
                    comments: Some(SentComments {
                        walkthrough: WalkthroughNumber(12),
                        comments: vec![1, 2],
                    }),
                    text_comments: None,
                },
                Post {
                    id: 23,
                    number: 16,
                    author: Person::Human,
                    at: 1_800_000_050_000,
                    text: "Comment 3 on O7.".into(),
                    change: None,
                    receipts: vec![],
                    attachments: vec![],
                    comments: None,
                    text_comments: Some(SentTextComments {
                        text: OutboxNumber(7),
                        comments: vec![3],
                    }),
                },
            ],
            older: false,
        },
    );
    out.one(
        "openChannel",
        "OpenChannel",
        OpenChannel {
            worksite: worksite(),
            name: "release".into(),
            description: "What ships, and when".into(),
        },
    );
    out.one(
        "editChannel",
        "EditChannel",
        EditChannel {
            archived: Some(true),
            name: Some("releases".into()),
            description: Some("What ships, and when".into()),
        },
    );
    out.one(
        "writePost",
        "WritePost",
        WritePost {
            text: "By rank.".into(),
            key: Some("a-key-of-its-own".into()),
            mentions: vec![AgentId::mint(2)],
            attachments: vec![AttachmentId::mint(1)],
        },
    );
    out.one("attachment", "Attachment", attachment(None));
    out.words(
        "attachmentTypes",
        "AttachmentType",
        "",
        words(&AttachmentType::ALL),
    );
    out.one("markRead", "MarkRead", MarkRead { through: 21 });

    out.each("agents", "Agent", "state", &agents());
    out.one(
        "waiting",
        "WaitingResponse",
        WaitingResponse {
            blueprints: held(),
            agents: vec![agents().remove(4)],
        },
    );
    let stopped = Stage::Stopped {
        why: "Not needed any more".into(),
    };
    let mut blueprints = held();
    blueprints.truncate(1);
    blueprints.extend(
        [
            Stage::Working,
            Stage::Checking { check: 3 },
            Stage::Finished,
            stopped,
        ]
        .map(blueprint),
    );
    out.each("blueprints", "Blueprint", "stage", &blueprints);
    out.one(
        "heldBlueprints",
        "BlueprintsResponse",
        BlueprintsResponse { blueprints: held() },
    );
    out.words("stepKinds", "StepKind", "", words(StepKind::ALL));
    out.words("judges", "Judge", "", words(Judge::ALL));
    let (hold, text) = (3, || "Leave it".to_owned());
    out.each(
        "blueprintActions",
        "ActOnBlueprint",
        "action",
        &[
            ActOnBlueprint::Continue { hold, text: text() },
            ActOnBlueprint::Approve { hold, text: text() },
            ActOnBlueprint::Refuse { hold, text: text() },
            ActOnBlueprint::Stop { text: text() },
        ],
    );
    out.words(
        "waitsFor",
        "WaitsFor",
        "",
        words(&[
            WaitsFor::Permission,
            WaitsFor::Question,
            WaitsFor::SignIn,
            WaitsFor::Unsaid,
        ]),
    );
    out.one(
        "agentList",
        "AgentsResponse",
        AgentsResponse { agents: agents() },
    );
    out.one(
        "startForeman",
        "StartForeman",
        StartForeman {
            worksite: worksite(),
        },
    );
    out.one(
        "openJob",
        "OpenJob",
        OpenJob {
            worksite: worksite(),
            name: "kestrel".into(),
            level: Some(JobLevel::Low),
        },
    );
    out.one(
        "agentTerminal",
        "AgentTerminal",
        AgentTerminal {
            agent: agents().remove(0),
            session: Some(SessionId::mint(1)),
            socket: "/run/core.sock".into(),
        },
    );
    out.one("screen", "Screen", Screen { text: "> _".into() });
    out.words("terminalKeys", "TerminalKey", "", words(TerminalKey::ALL));
    out.one(
        "pressKey",
        "PressKey",
        PressKey {
            key: TerminalKey::Escape,
        },
    );
    out.each("transcript", "TranscriptEntry", "kind", &transcript());
    out.one(
        "transcriptPage",
        "TranscriptResponse",
        TranscriptResponse {
            entries: transcript(),
            next: "1a2b.4096".into(),
            fresh: true,
        },
    );
    out.one("checkAccount", "CheckAccount", check_account());

    out.each("changes", "Change", "type", &changes());
    out.one("feedPosition", "FeedPosition", FeedPosition { cursor: 41 });

    let entry = Entry {
        id: 12,
        floor_id: FloorId::mint(1),
        text: "Merge only on a green check".into(),
        evidence: None,
        standing_rule: true,
        at: 1_800_000_000_000,
        struck_at: None,
        struck_reason: None,
    };
    out.one(
        "entries",
        "EntriesResponse",
        EntriesResponse {
            entries: vec![
                entry.clone(),
                Entry {
                    evidence: Some("\"always wait for green\"".into()),
                    struck_at: Some(1_800_000_090_000),
                    struck_reason: Some("CI does it now".into()),
                    ..entry
                },
            ],
            more: 0,
        },
    );
    out.words("changeKinds", "ChangeKind", "", words(ChangeKind::ALL));
    out.words("cuts", "Cut", "", words(Cut::ALL));
    out.words("sides", "Side", "", words(Side::ALL));
    out.words("draws", "Draw", "", words(Draw::ALL));
    out.words("fileTypes", "FileType", "", words(&FileType::ALL));
    out.each("things", "Thing", "kind", &things());
    let places: Vec<Place> = comments().into_iter().map(|one| one.place).collect();
    out.each("places", "Place", "on", &places);
    out.one(
        "walkthroughs",
        "WalkthroughsResponse",
        WalkthroughsResponse {
            walkthroughs: vec![walkthrough()],
            more: false,
            unread: 1,
        },
    );
    out.one("walkthrough", "WalkthroughDetail", walkthrough_detail());
    out.one(
        "diff",
        "DiffResponse",
        DiffResponse {
            files: vec![FileChange {
                path: "src/thumbs.py".into(),
                was: Some("src/pictures.py".into()),
                kind: ChangeKind::Changed,
                added: 1,
                removed: 1,
                cut: Some(Cut::Parts),
                parts: vec![Part {
                    now: 10,
                    before: 10,
                    lines: [
                        " def key(picture):",
                        "-    return name",
                        "+    return sha256(picture)",
                    ]
                    .map(String::from)
                    .into(),
                }],
            }],
        },
    );
    out.one(
        "comments",
        "CommentsResponse",
        CommentsResponse {
            comments: comments(),
        },
    );
    out.one(
        "keepComment",
        "KeepComment",
        KeepComment {
            place: Place::Stop { stop: 1 },
            text: "Why not before?".into(),
            key: Some("k-1".into()),
        },
    );
    out.one(
        "editComment",
        "EditComment",
        EditComment {
            text: "Why not before the first visit?".into(),
        },
    );
    out.one("readComments", "ReadComments", ReadComments { through: 4 });
    out.words("unsures", "Unsure", "", words(Unsure::ALL));
    out.each("outboxStages", "OutboxStage", "state", &outbox_stages());
    out.each(
        "toldBy",
        "Told",
        "by",
        &[
            Told::Person,
            Told::Command {
                said: "https://git.example/pulls/63".into(),
            },
        ],
    );
    let places: Vec<outbox::Place> = outbox_detail()
        .comments
        .into_iter()
        .map(|one| one.place)
        .collect();
    out.each("textPlaces", "TextPlace", "on", &places);
    out.one(
        "outbox",
        "OutboxResponse",
        OutboxResponse {
            texts: vec![outbox_text()],
            more: false,
            waiting: 1,
        },
    );
    out.one("outboxDetail", "OutboxDetail", outbox_detail());
    out.one(
        "keepTextComment",
        "KeepTextComment",
        KeepTextComment {
            version: 1,
            place: outbox::Place::Remark { number: 1 },
            text: "Shorter, please.".into(),
            key: Some("k-1".into()),
        },
    );
    out.each(
        "actsOnText",
        "ActOnText",
        "action",
        &[
            ActOnText::Approve {
                version: 2,
                approvals: 0,
            },
            ActOnText::Stop,
            ActOnText::SendBack,
            ActOnText::Refuse {
                why: "We do not answer there.".into(),
            },
            ActOnText::Settle {
                approvals: 1,
                was_sent: true,
            },
            ActOnText::Edit {
                on: 1,
                text: "Thank you.".into(),
                remarks: vec![RemarkWords {
                    number: 2,
                    text: String::new(),
                }],
            },
        ],
    );
    out.file()
}

#[test]
fn the_examples_for_the_web_app_are_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FILE);
    let wanted = examples();
    if std::env::var_os("HOPPER_WRITE_WIRE").is_some() {
        std::fs::write(&path, &wanted).expect("write the examples");
    }
    let found = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        found == wanted,
        "web/tests/wire/examples.ts is out of date: run `make wire`, then make web/src/wire.ts match"
    );
}
