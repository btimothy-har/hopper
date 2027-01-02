//! A worksite that goes from one store to another as a file, and one that goes to another folder.

mod common;

use common::*;
use hopper_domain::Caller::{self, Human};
use hopper_domain::asked::Wish;
use hopper_domain::attachments::AttachmentType;
use hopper_domain::blueprints::{
    Evidence, Finding, Holding, Judged, Outcome, Report, Seen, Stage, StepKind,
};
use hopper_domain::comeback::ProgramEnd;
use hopper_domain::leftovers::{Change, Thing, Touch};
use hopper_domain::outbox::{
    OutboxNumber, Outcome as Ran, Place as TextPlace, Stage as TextStage, Unsure,
};
use hopper_domain::routines::{Days, TimeOfDay, Weekday, Zones};
use hopper_domain::tickets::{CloseReason, HandIn, TicketNumber, TicketState};
use hopper_domain::walkthroughs::{Place, WalkthroughNumber};
use hopper_domain::{
    AgentId, AttachmentId, FloorId, JobId, Refusal, SessionId, TokenId, WorksiteKey,
};
use hopper_protocol::*;
use hopper_store::{
    AgentRecord, DueFold, NewFolder, NewToken, NewVersion, OutboxFilter, Run, SetRoutine, Store,
    StoreError, TicketFilter, Told, Unpacked, WalkthroughFilter, WriteEntry,
};
use rusqlite::Connection;
use rusqlite::types::Value;
use serde_json::{Value as Json, json};

/// How many texts `full` files.
const TEXTS: u32 = 3;

struct Utc;

impl Zones for Utc {
    fn own(&self) -> Option<String> {
        Some("Test/Here".into())
    }

    fn find(&self, name: &str) -> Option<String> {
        (name == "Test/Here").then(|| name.to_owned())
    }

    fn offset(&self, _: &str, _: i64) -> Option<i64> {
        Some(0)
    }
}

fn number(n: u32) -> TicketNumber {
    TicketNumber(n)
}

fn say(store: &Store, by: &Caller, conversation: i64, text: &str, files: &[AttachmentId]) -> Post {
    let post = WritePost {
        text: text.into(),
        key: None,
        mentions: vec![],
        attachments: files.to_vec(),
    };
    store
        .write_post(by, conversation, &post, 40)
        .expect("a post")
}

fn note(store: &Store, floor: u64, by: &Caller, text: &str, standing_rule: bool) -> i64 {
    let entry = WriteEntry {
        text: text.into(),
        evidence: Some("the owner said so".into()),
        standing_rule,
        key: Some(format!("key-of-{}", text.replace(' ', "-"))),
    };
    let written = store.write_entry(by, &FloorId::mint(floor), &entry, 40);
    written.expect("a note").id
}

fn runs(store: &Store, n: u64, agent: &AgentId) -> SessionId {
    let session = SessionId::mint(n);
    let secret = format!("secret of {n}");
    let token = NewToken {
        id: TokenId::mint(n),
        secret: &secret,
    };
    store
        .start_session(&session, agent, "one", &token, 40)
        .expect("a session");
    store
        .open_session(&session, &format!("transcript-{n}"), 40)
        .expect("opens");
    session
}

const BYTES: &[u8] = b"\x89PNG\r\n\x1a\nand more";

fn send(store: &Store, n: u64) -> AttachmentId {
    let file = Attachment {
        id: AttachmentId::mint(n),
        name: format!("{n}.png"),
        kind: AttachmentType::Png,
        size: BYTES.len() as u64,
        removed_at: None,
    };
    store.add_attachment(&Human, &file, 30).expect("a file");
    file.id
}

fn routine(store: &Store, worksite: &WorksiteKey, name: &str) {
    let wanted = SetRoutine {
        name: name.into(),
        words: "Look at the board.".into(),
        channel: "general".into(),
        days: Days::try_from(vec![Weekday::ALL[0]]).expect("days"),
        time: TimeOfDay::parse("08:00").expect("a time"),
        zone: None,
        on: None,
    };
    store
        .set_routine(&Human, worksite, &wanted, &Utc, 40)
        .expect("a routine");
}

/// Everything that a worksite can have. Floor 1 works in it with Jobs 1 and 2, floor 2 with Jobs 3 and 4. The Foreman
/// of the other worksite has filed and written here too.
fn full(store: &Store) {
    crew(store);
    // Written by turns with the other worksite, so that no number here is an id.
    let theirs = store.channel(&Human, &other(), "general").expect("general");
    let general = store.channel(&Human, &repo(), "general").expect("general");
    let foreman_runs = runs(store, 1, &floor_agent(1));
    for text in ["one", "two", "three"] {
        say(store, &Human, theirs, text, &[]);
        say(store, &Human, general, text, &[]);
    }
    // It reads what the person wrote until now, and answers.
    let posts = store
        .posts(&Human, general, None, None)
        .expect("posts")
        .posts;
    let ids: Vec<i64> = posts.iter().map(|post| post.id).collect();
    store.read_in_place(&foreman_runs, &ids, 40).expect("reads");
    let answer = say(store, &foreman(1), general, "all three", &[]);
    say(store, &Human, theirs, "four", &[]);
    let files = [send(store, 1), send(store, 2)];
    say(store, &Human, general, "with files", &files);
    store
        .mark_read(&Human, general, answer.id, 41)
        .expect("read");

    let ideas = OpenChannel {
        worksite: repo(),
        name: "ideas".into(),
        description: String::new(),
    };
    let ideas = store.open_channel(&Human, &ideas, 40).expect("ideas").id;
    let described = EditChannel {
        archived: None,
        name: None,
        description: Some("What may come".into()),
    };
    store
        .edit_channel(&Human, ideas, &described, 40)
        .expect("described");
    say(store, &foreman(1), ideas, "an idea", &[]);
    store
        .archive_channel(&Human, ideas, true, 42)
        .expect("archived");

    let of_other = FileTicket {
        worksite: other(),
        ..wanted("not here")
    };
    store.file_ticket(&Human, &of_other, 0, 10).expect("filed");
    file(store, "parent");
    let child = FileTicket {
        parent: Some(number(1)),
        waits_for: vec![number(1)],
        labels: vec!["bug".into(), "v1".into()],
        key: Some("key-of-a-ticket".into()),
        ..wanted("child")
    };
    store
        .file_ticket(&foreman(3), &child, 7, 11)
        .expect("filed by a Foreman of another worksite");
    let of_first = ready(store, "first in the queue");
    let held = ready(store, "held");
    let mut claim = act(TicketAction::Claim, "mine");
    claim.branch = Some("job/1".into());
    claim.pull = Some("https://example.com/pull/1".into());
    store
        .act_on_ticket(&operator(1), &repo(), held, &claim, 20)
        .expect("claimed");
    let assigned = ready(store, "assigned");
    let to = AssignTicket {
        job_id: JobId::mint(3),
        text: Some("yours".into()),
        rules: vec![],
        limits: vec![],
        blueprint: None,
        seen_holder: None,
        key: None,
    };
    store
        .assign_ticket(&Human, &repo(), assigned, &to, HandIn::Commit, 21)
        .expect("assigned");
    let dropped = file(store, "dropped");
    let reason = CloseReason::Dropped;
    moved(store, &Human, dropped, TicketAction::Close { reason });
    let by_stranger = ready(store, "held by a Foreman of another worksite");
    moved(store, &foreman(3), by_stranger, TicketAction::Claim);
    let line = store
        .ticket(&Human, &repo(), of_first)
        .expect("a ticket")
        .ticket
        .conversation_id;
    say(store, &foreman(3), line, "from next door", &[]);

    // A blueprint in which a check found something.
    file_blueprint(store, 1, &[held], &[StepKind::Build], 40).expect("a blueprint");
    let ended = store
        .end_blueprint_step(&operator(1), (1, "did it"), "tree", 40)
        .expect("ends")
        .blueprint;
    let Stage::Checking { check } = ended.blueprint.stage else {
        panic!("not being checked");
    };
    let holds = vec![Judged {
        number: 1,
        holding: Holding::Holds,
        how: "ran it".into(),
    }];
    let found = Report {
        criteria: holds.clone(),
        goals: holds,
        breaks: vec![Finding {
            wrong: "it breaks".into(),
            evidence: Evidence {
                seen: Seen::Reproduced,
                how: "run it".into(),
            },
        }],
        ..Report::default()
    };
    store
        .blueprint_checked(
            ended.id,
            check,
            (&Outcome::Reported(found), &[], None),
            "tree",
            Told::ByPost,
            50,
        )
        .expect("checked");

    note(store, 3, &foreman(3), "theirs", false);
    note(store, 1, &foreman(1), "a rule", true);
    let wrong = note(store, 1, &foreman(1), "wrong", false);
    store
        .strike_entry(&foreman(1), &FloorId::mint(1), wrong, "it was wrong", 41)
        .expect("struck");
    routine(store, &other(), "Theirs");
    routine(store, &repo(), "Morning look");

    let posts = store
        .posts(&Human, general, None, None)
        .expect("posts")
        .posts;
    let fold = DueFold {
        conversation: general,
        worksite: repo(),
        channel: "general".into(),
        summary: None,
        posts: posts[..2].to_vec(),
    };
    store
        .fold(&fold, "What was said until then.", 43)
        .expect("folded");

    // Comments that were sent, one that waits, one that was taken back, and one by the Foreman next door.
    walk(store, &foreman(3), {
        let theirs = TicketFilter {
            worksite: Some(other()),
            ..Default::default()
        };
        store.tickets(&Human, &theirs).expect("lists").tickets[0].number
    });
    walk(store, &operator(1), held);
    let w = walk(store, &operator(1), held);
    let comment = |by: &Caller, place: Place, text: &str| {
        let kept = store.write_comment(by, &repo(), w, &about(place, text), 50);
        kept.expect("a comment").number
    };
    let on_a_line = Place::File {
        path: "src/thumbs.py".into(),
        stop: Some(1),
        at: None,
    };
    let first = comment(&Human, on_a_line, "Why sha256?");
    comment(&Human, Place::Stop { stop: 2 }, "Good.");
    store.send_comments(&Human, &repo(), w, 51).expect("sent");
    let under = Place::Comment { number: first };
    comment(&foreman(3), under.clone(), "It is short.");
    store
        .mark_comments_read(&Human, &repo(), w, 2, 51)
        .expect("read");
    let gone = comment(&Human, Place::Stop { stop: 1 }, "no");
    store
        .take_back_comment(&Human, &repo(), (w, gone), 52)
        .expect("gone");
    comment(&Human, under, "I see.");
    texts(store, held);
}

/// Texts in several states, with versions of all who can write one, and comments that were sent and that wait.
fn texts(store: &Store, ticket: TicketNumber) {
    let on_line_1 = TextPlace::Text { first: 1, last: 1 };
    let comment = |text, version, place, words: &str| {
        let wanted = KeepTextComment {
            version,
            place,
            text: words.into(),
            key: Some(format!("key-of-{text}-{}", words.len())),
        };
        let kept = store.write_text_comment(&Human, &repo(), text, &wanted, 50);
        kept.expect("a comment").number
    };
    let file = |words: &str| put_out(store, &operator(1), ticket, words);
    let sent = file("The first.");
    let yes = ActOnText::Approve {
        version: 1,
        approvals: 0,
    };
    decided(store, sent, &yes, 100).expect("approved");
    let due = store.due_texts().expect("due").remove(0);
    store
        .start_sending(due.text, due.approval, due.at)
        .expect("starts");
    let outcome = Ran::Ended {
        code: 0,
        said: "done".into(),
    };
    store
        .end_sending(due.text, due.approval, outcome, 6000)
        .expect("ends");

    let back = file("The second.");
    comment(back, 1, on_line_1, "Shorter.");
    decided(store, back, &ActOnText::SendBack, 51).expect("sent back");
    let content = content("Second.");
    let next = NewVersion {
        on: 1,
        content: &content,
        key: Some("key-of-a-version"),
    };
    store
        .file_next_version(&foreman(3), &repo(), back, &next, 52)
        .expect("filed by a Foreman of another worksite");
    let edit = ActOnText::Edit {
        on: 2,
        text: "2.".into(),
        remarks: vec![],
    };
    decided(store, back, &edit, 53).expect("edited");
    comment(back, 3, TextPlace::Remark { number: 2 }, "And this?");
    let gone = comment(back, 3, on_line_1, "no");
    store
        .take_back_text_comment(&Human, &repo(), (back, gone), 54)
        .expect("gone");

    let no = ActOnText::Refuse {
        why: "Not now.".into(),
    };
    let third = file("The third.");
    comment(third, 1, on_line_1, "Why?");
    decided(store, third, &no, 55).expect("refused");
}

/// Every text of a worksite, whole.
fn outbox(store: &Store, at: &WorksiteKey) -> Json {
    let wanted = OutboxFilter {
        worksite: Some(at.clone()),
        ..Default::default()
    };
    let all = store.outbox(&Human, &wanted, 60).expect("lists").texts;
    all.iter()
        .map(|one| plain(store.outbox_text(&Human, at, one.number, 60).expect("one")))
        .collect()
}

/// Every walkthrough of a worksite with the bytes of its files and its diff.
fn walkthroughs(store: &Store, at: &WorksiteKey) -> Json {
    let wanted = WalkthroughFilter {
        worksite: Some(at.clone()),
        ..Default::default()
    };
    let all = store.walkthroughs(&Human, &wanted);
    let all = all.expect("lists").walkthroughs.into_iter().map(|one| {
        let detail = store.walkthrough(&Human, at, one.number).expect("one");
        let files: Vec<_> = detail
            .files
            .iter()
            .map(|file| store.walkthrough_file(&Human, at, one.number, &file.name))
            .collect::<Result<_, _>>()
            .expect("files");
        let diff = store
            .walkthrough_diff(&Human, at, one.number, None)
            .expect("a diff");
        json!([one.read_through, plain(detail), files, diff])
    });
    all.collect()
}

/// Ends everything, so that nothing is left to change when it moves.
fn close_all(store: &Store) {
    for agent in (1..=4)
        .map(AgentId::mint)
        .chain([floor_agent(1), floor_agent(2)])
    {
        store
            .close_agent(&Human, &agent, Some("done"), 60)
            .expect("closed");
    }
    let released = TicketAction::Release { rank: None };
    moved(store, &foreman(3), number(7), released);
}

/// A store that has another worksite, with more in it than the first store has.
fn second(store: &Store) {
    let here = key("/there/first");
    let add = AddWorksite {
        key: here.clone(),
        label: None,
    };
    store.add_worksite(&Human, &add, 1).expect("a worksite");
    let (floor, agent) = (FloorId::mint(100), AgentId::mint(100));
    store
        .record_floor(&floor, &here, &agent, 1)
        .expect("a floor");
    let general = store.channel(&Human, &here, "general").expect("general");
    for n in 0..30 {
        say(store, &Human, general, &format!("post {n}"), &[]);
        let ticket = FileTicket {
            worksite: here.clone(),
            ..wanted("theirs")
        };
        store.file_ticket(&Human, &ticket, 0, 10).expect("filed");
    }
    say(store, &Human, general, "a file", &[send(store, 100)]);
    let by = Caller::Foreman {
        agent,
        floor: floor.clone(),
    };
    note(store, 100, &by, "of the first", false);
    routine(store, &here, "Morning look");
}

fn export(store: &Store, worksite: &WorksiteKey) -> Vec<u8> {
    let mut out = Vec::new();
    store
        .export(
            &Human,
            worksite,
            ("1.2.3", json!({"copies": {"setup": "make"}})),
            |_| Some(BYTES.to_vec()),
            &mut out,
            70,
        )
        .expect("written");
    out
}

fn unpack(file: &[u8]) -> Result<(Folder, Unpacked), StoreError> {
    let folder = Folder::new();
    let unpacked = Store::unpack(file, &folder.0, 80)?;
    Ok((folder, unpacked))
}

fn take_in(store: &Store, file: &[u8], at: &WorksiteKey) -> Result<Worksite, StoreError> {
    let (_folder, unpacked) = unpack(file)?;
    store.take_in(&Human, &unpacked, at, || Ok(()), 90)
}

/// The rows after the head and before the sum.
fn body(file: &[u8]) -> String {
    let text = String::from_utf8_lossy(file).into_owned();
    let lines: Vec<&str> = text.lines().collect();
    lines[2..lines.len() - 1].join("\n")
}

/// The same answer without what only one store knows: its own ids, and the folder.
fn plain(answer: impl serde::Serialize) -> Json {
    fn strip(json: &mut Json) {
        match json {
            Json::Object(fields) => {
                for only_here in ["conversation_id", "worksite", "read_through", "key"] {
                    fields.remove(only_here);
                }
                if fields.get("id").is_some_and(Json::is_number) {
                    fields.remove("id");
                }
                fields.values_mut().for_each(strip);
            }
            Json::Array(all) => all.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut json = serde_json::to_value(answer).expect("json");
    strip(&mut json);
    json
}

/// Everything that a person or an agent reads of a worksite. Notes keep their number, which is called `id` there.
fn read_all(store: &Store, at: &WorksiteKey) -> Json {
    let filter = hopper_store::TicketFilter {
        worksite: Some(at.clone()),
        states: TicketState::ALL.to_vec(),
        ..Default::default()
    };
    let tickets = store.tickets(&Human, &filter).expect("tickets").tickets;
    let details: Vec<Json> = tickets
        .iter()
        .map(|t| plain(store.ticket(&Human, at, t.number).expect("a ticket")))
        .collect();
    let mut talks = Vec::new();
    let mut summaries = Vec::new();
    for archived in [false, true] {
        for talk in store
            .conversations(&Human, Some(at), archived)
            .expect("lists")
        {
            let posts = store.posts(&Human, talk.id, None, None).expect("posts");
            talks.push(json!([plain(&talk), plain(posts)]));
            let read = store.read_channel(&Human, talk.id).expect("reads");
            summaries.push(read.summary.map(|it| json!([it.text, it.through_number])));
        }
    }
    let floor = FloorId::mint(1);
    let notes = store.all_entries(&Human, &floor).expect("notes");
    json!({
        "board": plain(tickets),
        "details": details,
        "talks": talks,
        "notes": serde_json::to_value(notes).expect("json"),
        "labels": plain(store.labels(&Human, at).expect("labels")),
        "routines": plain(store.routines(&Human, at).expect("routines")),
        "agents": store.agents(Some(at), true).expect("agents").len(),
        "walkthroughs": walkthroughs(store, at),
        "outbox": outbox(store, at),
        "blueprints": plain(store.blueprints(Some(at), None, true).expect("blueprints")),
        "summaries": summaries,
    })
}

/// Where each reference leads that is only an id in the store, said in numbers that both stores have.
fn references(db: &Connection, at: &WorksiteKey) -> Vec<Vec<Value>> {
    let newest = |id: &str| {
        format!(
            "(SELECT COALESCE(MAX(p.number), 0) FROM posts p JOIN conversations q ON q.id = p.conversation_id
              WHERE q.worksite = ?1 AND p.id <= {id})"
        )
    };
    let all = [
        format!(
            "SELECT c.channel, t.number, c.agent_id, {} FROM conversations c LEFT JOIN tickets t ON t.id = c.ticket_id
             WHERE c.worksite = ?1 ORDER BY c.id",
            newest("c.read_through")
        ),
        format!(
            "SELECT s.number, d.agent_id, d.taken_by, a.number, iif(d.taken_after IS NULL, NULL, {})
             FROM deliveries d JOIN posts s ON s.id = d.post_id JOIN conversations c ON c.id = s.conversation_id
             LEFT JOIN posts a ON a.id = d.answer WHERE c.worksite = ?1 ORDER BY s.number, d.agent_id",
            newest("d.taken_after")
        ),
    ];
    all.iter()
        .flat_map(|sql| table(db, sql, Some(at)))
        .collect()
}

fn table(db: &Connection, sql: &str, at: Option<&WorksiteKey>) -> Vec<Vec<Value>> {
    let mut query = db.prepare(sql).expect("query");
    let width = query.column_count();
    let row = |r: &rusqlite::Row<'_>| (0..width).map(|i| r.get(i)).collect();
    let rows = match at {
        Some(at) => query.query_map([at.as_str()], row),
        None => query.query_map([], row),
    };
    rows.and_then(Iterator::collect).expect("rows")
}

/// Every row of every table.
fn dump(folder: &Folder) -> Vec<(String, Vec<Vec<Value>>)> {
    let db = folder.raw();
    let names = "SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name";
    let names: Vec<String> = db
        .prepare(names)
        .and_then(|mut q| q.query_map([], |r| r.get(0))?.collect())
        .expect("tables");
    let rows = |name: String| {
        let rows = table(&db, &format!("SELECT * FROM {name}"), None);
        (name, rows)
    };
    names.into_iter().map(rows).collect()
}

#[test]
fn a_worksite_reads_the_same_in_another_store_at_another_folder() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    full(&old);
    close_all(&old);
    let summary = "INSERT INTO channel_summaries (conversation_id, text, through, as_of)
        SELECT c.id, 'Lately.', MAX(s.id), 44 FROM conversations c JOIN posts s ON s.conversation_id = c.id
        WHERE c.worksite = '/work/repo' AND c.channel = 'general'";
    from.raw().execute(summary, []).expect("a summary");
    second(&new);
    let (source, before) = (dump(&from), dump(&to));

    let file = export(&old, &repo());
    assert_eq!(dump(&from), source, "an export only reads");
    let at = key("/there/second");
    let added = take_in(&new, &file, &at).expect("taken in");
    assert_eq!(
        (added.key.as_str(), added.label.as_str()),
        ("/there/second", "repo")
    );

    // There is something of everything, so that nothing is the same because it is empty.
    let read = read_all(&old, &repo());
    assert_eq!(read["details"].as_array().map(Vec::len), Some(7));
    for (part, what) in read.as_object().expect("parts") {
        assert!(
            what.as_array().is_none_or(|all| !all.is_empty()),
            "no {part}"
        );
    }
    let mut there = read_all(&new, &at);
    // One closed Foreman more: the one that stands for those of other worksites.
    assert_eq!(there["agents"], json!(7));
    there["agents"] = json!(6);
    let stranger = floor_agent(3).to_string();
    let stand_in = new
        .agents(Some(&at), true)
        .expect("agents")
        .into_iter()
        .find(|agent| format!("{:?}", agent.run).contains("stands for"))
        .expect("a stand-in");
    let line = there["talks"].as_array_mut().expect("talks");
    line.retain(|talk| !talk[0].to_string().contains(stand_in.id.as_str()));
    let Person::Foreman { floor_id, .. } = &stand_in.person else {
        panic!("not a Foreman");
    };
    let there = there
        .to_string()
        .replace(stand_in.id.as_str(), &stranger)
        .replace(floor_id.as_str(), FloorId::mint(3).as_str());
    let there: Json = serde_json::from_str(&there).expect("json");
    for (part, what) in read.as_object().expect("parts") {
        assert_eq!(&there[part], what, "{part}");
    }

    let mut led = references(&to.raw(), &at);
    led.retain(|row| !row.contains(&Value::Text(stand_in.id.to_string())));
    assert_eq!(led, references(&from.raw(), &repo()));
    let sum = |db: &Connection, at: &WorksiteKey| {
        table(
            db,
            "SELECT m.text, s.number, m.as_of FROM channel_summaries m JOIN posts s ON s.id = m.through
             JOIN conversations c ON c.id = s.conversation_id WHERE c.worksite = ?1",
            Some(at),
        )
    };
    assert_eq!(sum(&to.raw(), &at).len(), 1);
    assert_eq!(sum(&to.raw(), &at), sum(&from.raw(), &repo()));

    // Every row that was there still is, as it was.
    for ((name, was), (_, is)) in before.iter().zip(dump(&to)) {
        if name != "sqlite_sequence" {
            assert!(was.iter().all(|row| is.contains(row)), "{name} changed");
        }
    }

    let again = export(&new, &at);
    assert_eq!(body(&again), body(&file));
}

#[test]
fn a_foreman_goes_on_with_the_numbers_after_the_last() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    full(&old);
    second(&new);
    let at = key("/there/second");
    let numbers = |store: &Store, at: &WorksiteKey, folder: &Folder| {
        let general = store.channel(&Human, at, "general").expect("general");
        let id = AgentId::mint(200);
        let floor = FloorId::mint(200);
        let opened = store.open_floor(&Human, at, (&floor, &id), 95);
        opened.expect("a Foreman");
        let by = Caller::Foreman {
            agent: id.clone(),
            floor: floor.clone(),
        };
        let wanted = FileTicket {
            worksite: at.clone(),
            ..wanted("next")
        };
        let ticket = store
            .file_ticket(&by, &wanted, 0, 96)
            .expect("filed")
            .number;
        let post = say(store, &by, general, "next", &[]).number;
        let waits = "SELECT s.number FROM deliveries d JOIN posts s ON s.id = d.post_id
            WHERE d.agent_id = ?1 AND d.taken_at IS NULL ORDER BY s.number";
        let waits: Vec<i64> = folder
            .raw()
            .prepare(waits)
            .and_then(|mut q| q.query_map([id.as_str()], |r| r.get(0))?.collect())
            .expect("what waits");
        (ticket, post, note(store, 200, &by, "next", false), waits)
    };
    take_in(&new, &export(&old, &repo()), &at).expect("taken in");
    let (ticket, post, entry, waits) = numbers(&new, &at, &to);
    assert_eq!((ticket, entry), (number(8), 3));
    let highest = "SELECT MAX(number) FROM posts s JOIN conversations c ON c.id = s.conversation_id
        WHERE c.worksite = '/there/second'";
    let highest: i64 = to
        .raw()
        .query_row(highest, [], |r| r.get(0))
        .expect("a number");
    assert_eq!(post, highest);
    // What the person wrote and no Foreman had read: the post with files.
    let text = |n: &i64| new.post(&Human, &at, *n).expect("a post").text;
    assert!(waits.iter().any(|n| text(n) == "with files"), "{waits:?}");
    assert!(waits.iter().all(|n| text(n) != "one"), "{waits:?}");
}

#[test]
fn whatever_was_open_is_closed_and_its_tickets_are_in_the_queue() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    full(&old);
    let before = queue(&old);
    let source = dump(&from);
    let file = export(&old, &repo());
    let (_folder, unpacked) = unpack(&file).expect("reads");
    let open = ["job-1", "job-2", "job-3", "job-4"];
    assert_eq!(unpacked.contents.open_jobs, open);
    assert_eq!((unpacked.contents.tickets, unpacked.contents.notes), (7, 2));
    assert_eq!(
        (unpacked.contents.channels, unpacked.contents.routines),
        (2, 1)
    );
    new.take_in(&Human, &unpacked, &repo(), || Ok(()), 90)
        .expect("taken in");

    let db = to.raw();
    let count = |sql: &str| -> i64 { db.query_row(sql, [], |r| r.get(0)).expect("a count") };
    assert!(count("SELECT COUNT(*) FROM sessions") > 0);
    assert_eq!(
        count("SELECT COUNT(*) FROM sessions WHERE ended_at IS NULL OR reference IS NOT NULL"),
        0
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM floors WHERE ended_at IS NULL"),
        0
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM jobs WHERE closed_at IS NULL OR copy_path IS NOT NULL"),
        0
    );
    assert!(new.agents(Some(&repo()), false).expect("agents").is_empty());
    // Held by a Job, assigned to one, and held by a Foreman of another worksite.
    let in_queue: Vec<u32> = queue(&new).iter().map(|(n, _)| *n).collect();
    assert_eq!(before, [(3, 1), (5, 2)]);
    for n in [3, 4, 5, 7] {
        let ticket = new.ticket(&Human, &repo(), number(n)).expect("it").ticket;
        assert!(in_queue.contains(&n), "{n} is not in {in_queue:?}");
        assert_eq!((ticket.holder, ticket.assigned_to), (None, None));
    }
    let blueprints = new.blueprints(Some(&repo()), None, true).expect("reads");
    assert!(matches!(
        blueprints[0].blueprint.stage,
        Stage::Stopped { .. }
    ));
    assert_eq!(dump(&from), source, "nothing changes where it came from");
}

#[test]
fn nothing_that_lets_somebody_in_is_in_the_file() {
    let folder = Folder::new();
    let store = folder.open();
    full(&store);
    let link = NewToken {
        id: TokenId::mint(500),
        secret: "a link",
    };
    store.add_link(&link, 40).expect("a link");
    let db = folder.raw();
    db.execute(
        "INSERT INTO sign_in_code (only, link_id, hash) VALUES (1, ?1, 'hash of the code')",
        [TokenId::mint(500).as_str()],
    )
    .expect("a code");
    let file = String::from_utf8_lossy(&export(&store, &repo())).into_owned();
    let mut looked = 0;
    for query in [
        "SELECT id FROM tokens",
        "SELECT hash FROM tokens",
        "SELECT hash FROM sign_in_code",
        "SELECT reference FROM sessions",
    ] {
        for row in table(&db, query, None) {
            let [Value::Text(held)] = &row[..] else {
                panic!("{query} gave something else than a text");
            };
            assert!(!file.contains(held.as_str()), "{query} is in the file");
            looked += 1;
        }
    }
    assert!(looked >= 5, "only {looked}");
    for word in ["tokens", "sign_in_code", "reference", "secret of", "key-of"] {
        assert!(!file.contains(word), "{word}");
    }
    assert!(!file.contains("not here") && !file.contains("theirs"));
}

fn refusal<T>(result: Result<T, StoreError>) -> Refusal {
    match result {
        Err(StoreError::Refused(refusal)) => refusal,
        Err(other) => panic!("broken and not refused: {other}"),
        Ok(_) => panic!("this should be refused"),
    }
}

#[test]
fn a_folder_with_something_in_it_and_a_worksite_that_is_there_are_refused() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    full(&old);
    second(&new);
    let file = export(&old, &repo());
    let (_folder, unpacked) = unpack(&file).expect("reads");
    let free = key("/there/free");
    let used = key("/there/used");
    type Use = fn(&Store, &WorksiteKey);
    let changes: [(&str, Use); 4] = [
        ("a post", |s, at| {
            let general = s.channel(&Human, at, "general").expect("general");
            say(s, &Human, general, "hello", &[]);
        }),
        ("a channel", |s, at| {
            let wanted = OpenChannel {
                worksite: at.clone(),
                name: "mine".into(),
                description: String::new(),
            };
            s.open_channel(&Human, &wanted, 1).expect("a channel");
        }),
        ("a ticket", |s, at| {
            let ticket = FileTicket {
                worksite: at.clone(),
                ..wanted("one")
            };
            s.file_ticket(&Human, &ticket, 0, 1).expect("a ticket");
        }),
        ("a Foreman", |s, at| {
            let floor = (&FloorId::mint(300), &AgentId::mint(300));
            s.open_floor(&Human, at, floor, 1).expect("a Foreman");
        }),
    ];
    for (n, (what, change)) in changes.into_iter().enumerate() {
        let at = key(&format!("{used}{n}"));
        let add = AddWorksite {
            key: at.clone(),
            label: None,
        };
        new.add_worksite(&Human, &add, 1).expect("a worksite");
        assert_eq!(
            new.check_can_take_in(&unpacked, &at),
            Ok(()),
            "before {what}"
        );
        change(&new, &at);
        let before = dump(&to);
        let refused = refusal(take_in(&new, &file, &at));
        assert!(
            refused
                .message
                .contains("choose the folder of another clone"),
            "{refused}"
        );
        assert_eq!(refusal(new.check_can_take_in(&unpacked, &at)), refused);
        assert_eq!(dump(&to), before, "{what}");
    }

    // One that nobody has used is taken over, and is not there twice.
    let add = AddWorksite {
        key: free.clone(),
        label: Some("empty".into()),
    };
    new.add_worksite(&Human, &add, 1).expect("a worksite");
    let added = take_in(&new, &file, &free).expect("taken in");
    assert_eq!(added.label, "repo");

    let before = dump(&to);
    let refused = refusal(take_in(&new, &file, &key("/there/twice")));
    assert!(refused.message.contains("/there/free"), "{refused}");
    assert_eq!(dump(&to), before);
}

/// Nothing but its identity says that it is the same one.
#[test]
fn a_worksite_without_agents_and_files_is_known_again_too() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    second(&new);
    for store in [&old, &new] {
        let add = AddWorksite {
            key: key("/work/small"),
            label: None,
        };
        store.add_worksite(&Human, &add, 1).expect("a worksite");
    }
    let ticket = FileTicket {
        worksite: key("/work/small"),
        ..wanted("one")
    };
    old.file_ticket(&Human, &ticket, 0, 1).expect("a ticket");
    let file = export(&old, &key("/work/small"));
    take_in(&new, &file, &key("/there/small")).expect("taken in");
    for (store, folder, at) in [(&new, &to, "/there/small"), (&old, &from, "/work/small")] {
        let before = dump(folder);
        let refused = refusal(take_in(store, &file, &key("/there/twice")));
        assert!(refused.message.contains(at), "{refused}");
        assert_eq!(dump(folder), before);
    }
}

/// The file with its lines changed, and a sum that is right for them.
fn forged(file: &[u8], change: impl Fn(&str) -> Option<String>) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    let mut out = Vec::new();
    for line in file.split_inclusive(|b| *b == b'\n') {
        match std::str::from_utf8(line) {
            Ok(text) if text.starts_with(r#"{"end""#) => {}
            Ok(text) => {
                if let Some(text) = change(text) {
                    out.extend(text.as_bytes());
                }
            }
            Err(_) => out.extend(line),
        }
    }
    let sum: String = Sha256::digest(&out)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    out.extend(format!("{{\"end\":\"{sum}\"}}\n").as_bytes());
    out
}

#[test]
fn a_file_that_is_not_whole_or_not_ours_is_refused() {
    let from = Folder::new();
    let old = from.open();
    full(&old);
    let file = export(&old, &repo());
    unpack(&forged(&file, |line| Some(line.into()))).expect("a forger that changes nothing");

    for other in [&b""[..], b"PK\x03\x04 a zip", b"hopper"] {
        let refused = refusal(unpack(other));
        assert!(refused.message.contains("choose the file"), "{refused}");
    }
    // Cut off at the end of every line, in the middle of one, and in a file.
    let mut ends: Vec<usize> = (0..file.len())
        .filter(|i| file[*i] == b'\n')
        .map(|i| i + 1)
        .collect();
    ends.pop();
    let middles: Vec<usize> = ends.iter().map(|end| end + 5).collect();
    for end in ends.into_iter().chain(middles).step_by(7) {
        let refused = refusal(unpack(&file[..end]));
        assert!(refused.message.contains("again"), "at {end}: {refused}");
    }
    let mut changed = file.clone();
    let at = changed.len() / 2;
    changed[at] = if changed[at] == b'a' { b'b' } else { b'a' };
    refusal(unpack(&changed));
    let longer = [&file[..], b"more"].concat();
    assert!(
        refusal(unpack(&longer))
            .message
            .contains("cut off or was damaged")
    );
}

/// Version 27 had walkthroughs, and nothing of which change they show.
#[test]
fn a_file_from_before_walkthroughs_named_their_change_is_taken_in() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    full(&old);
    let file = export(&old, &repo());
    let shows = format!(
        ",\"shows\":{}",
        json!(serde_json::to_string(&shows()).expect("JSON"))
    );
    let version = format!("\"store\":{}", version_of(&file));
    let changed = std::cell::Cell::new(0);
    let before = forged(&file, |line| {
        let then = line.replace(&shows, "").replace(&version, "\"store\":27");
        changed.set(changed.get() + u32::from(then != line));
        before_texts(&then)
    });
    let all = walkthroughs(&old, &repo());
    let count = all.as_array().expect("a list").len();
    assert_eq!(
        changed.get() as usize,
        count + 1,
        "each of them, and the head"
    );
    take_in(&new, &before, &repo()).expect("taken in");
    for n in (1..).take(count) {
        let one = new.walkthrough(&Human, &repo(), WalkthroughNumber(n));
        assert_eq!(one.expect("there").shows, None);
    }
}

/// A line of a file as 0.7.0 wrote it, which knew of no texts.
fn before_texts(line: &str) -> Option<String> {
    let count = format!(",\"last_text\":{TEXTS}");
    (!line.contains(r#""table":"outbox_"#)).then(|| line.replace(&count, ""))
}

#[test]
fn a_file_of_0_7_0_is_taken_in_and_its_first_text_has_the_first_number() {
    let (from, to, now) = (Folder::new(), Folder::new(), Folder::new());
    let (old, new, whole) = (from.open(), to.open(), now.open());
    full(&old);
    let file = export(&old, &repo());
    take_in(&whole, &file, &repo()).expect("taken in");
    let version = format!("\"store\":{}", version_of(&file));
    let then = forged(&file, |line| {
        before_texts(&line.replace(&version, "\"store\":28"))
    });
    assert!(!String::from_utf8_lossy(&then).contains("last_text"));
    take_in(&new, &then, &repo()).expect("taken in");
    assert_eq!(outbox(&new, &repo()), json!([]));
    assert!(walkthroughs(&new, &repo()) == walkthroughs(&whole, &repo()));
    let counted = table(&to.raw(), "SELECT last_text FROM worksites", None);
    assert_eq!(counted, [[Value::Integer(0)]]);
}

fn stands(store: &Store, at: &WorksiteKey, text: OutboxNumber) -> TextStage {
    let one = store.outbox_text(&Human, at, text, 95).expect("reads");
    one.text.standing.stage
}

#[test]
fn what_was_being_sent_when_it_left_is_not_sent_again_over_there() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    crew(&old);
    let ticket = ready(&old, "a ticket");
    let [sending, approved] = ["one", "two"].map(|words| {
        let text = put_out(&old, &operator(1), ticket, words);
        let yes = ActOnText::Approve {
            version: 1,
            approvals: 0,
        };
        decided(&old, text, &yes, 40).expect("approved");
        text
    });
    let due = old.due_texts().expect("due").remove(0);
    old.start_sending(due.text, due.approval, due.at)
        .expect("starts");
    let before = dump(&from);

    let at = key("/there/second");
    take_in(&new, &export(&old, &repo()), &at).expect("taken in");
    let unknown = TextStage::Unknown {
        at: 80,
        because: Unsure::Moved,
        said: String::new(),
    };
    assert_eq!(stands(&new, &at, sending), unknown);
    assert_eq!(stands(&new, &at, approved), TextStage::Waiting);
    assert_eq!(new.due_texts(), Ok(vec![]));
    let told = "SELECT 1 FROM posts WHERE text LIKE 'Nobody knows whether O1 was sent.%'";
    assert_eq!(table(&to.raw(), told, None).len(), 1);

    assert_eq!(dump(&from), before);
    assert_eq!(
        stands(&old, &repo(), sending),
        TextStage::Sending { at: due.at }
    );
}

#[test]
fn a_sending_ends_although_its_worksite_got_another_folder() {
    let folder = Folder::new();
    let store = folder.open();
    full(&store);
    settle(&store, &repo());
    let text = put_out(&store, &operator(1), number(1), "one");
    let yes = ActOnText::Approve {
        version: 1,
        approvals: 0,
    };
    decided(&store, text, &yes, 100).expect("approved");
    let due = store.due_texts().expect("due").remove(0);
    store
        .start_sending(due.text, due.approval, due.at)
        .expect("starts");
    let new = key("/work/renamed");
    let open = noted(&store, &repo());
    change(&store, &Human, (&repo(), &new), &open).expect("changed");
    let outcome = Ran::Ended {
        code: 0,
        said: String::new(),
    };
    store
        .end_sending(due.text, due.approval, outcome, 6000)
        .expect("ends");
    assert!(matches!(stands(&store, &new, text), TextStage::Sent { .. }));
}

/// The version of the store that wrote a file.
fn version_of(file: &[u8]) -> u64 {
    let text = String::from_utf8_lossy(file);
    let (_, rest) = text.split_once("\"store\":").expect("the head says it");
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().expect("a number")
}

#[test]
fn a_file_with_rows_that_hopper_would_not_write_is_refused() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    full(&old);
    second(&new);
    let file = export(&old, &repo());
    let before = dump(&to);
    // Each is a line that has the first text, in which the third is put for the second.
    let forgeries = [
        (
            r#""table":"worksites""#,
            r#""identity":""#,
            r#""identity":"x"#,
        ),
        // A table and columns that no file has.
        (r#""table":"floors""#, "floors", "tokens"),
        (r#""table":"floors""#, "floors", "nothing"),
        (r#""table":"floors""#, r#""ended_at""#, r#""worksite""#),
        (r#""table":"jobs""#, r#""level""#, r#""copy_path""#),
        (r#""table":"jobs""#, r#""level""#, r#""name) --""#),
        // The store's own rules.
        (
            r#""table":"jobs""#,
            r#""level":"default""#,
            r#""level":"much""#,
        ),
        (
            r#""table":"tickets""#,
            r#""state":"ready""#,
            r#""state":"done""#,
        ),
        (
            r#""table":"posts""#,
            r#""conversation_id":1"#,
            r#""conversation_id":999"#,
        ),
        (r#""table":"posts""#, r#""text":"one""#, r#""text":true"#),
        (r#""table":"posts""#, r#""text":"one""#, r#""text":["one"]"#),
        (r#""table":"blueprints""#, r#"\"stage\":"#, r#"\"age\":"#),
        // Names that the rules would not have let through.
        (r#""channel":"ideas""#, r#""ideas""#, r#""Not A Channel""#),
        (r#""table":"jobs""#, "job-1", "Foreman"),
        (r#""table":"jobs""#, "job-1", r"job\n1"),
        (r#""table":"labels""#, r#""bug""#, r#""BUG""#),
        (r#""table":"attachments""#, "1.png", "../../1.png"),
        (
            r#""table":"attachments""#,
            r#""id":"at_"#,
            r#""id":"../at_"#,
        ),
        (
            r#""table":"worksites""#,
            r#""label":"repo""#,
            r#""label":"""#,
        ),
        // Numbers that would be given out twice, or that nothing can count on from.
        (
            r#""table":"worksites""#,
            r#""last_ticket":7"#,
            r#""last_ticket":3"#,
        ),
        (
            r#""table":"worksites""#,
            r#""last_ticket":7"#,
            r#""last_ticket":9007199254740993"#,
        ),
        (r#""table":"posts""#, r#""id":1,"#, r#""id":-1,"#),
        (
            r#""table":"worksites""#,
            r#""last_walkthrough":2"#,
            r#""last_walkthrough":1"#,
        ),
        // A walkthrough that the rules would not have made, and comments on no place of it.
        (
            r#""table":"walkthroughs""#,
            "https://example.com/",
            "javascript:alert(1)",
        ),
        (
            r#""table":"walkthroughs""#,
            r#"\"kind\":\"link\""#,
            r#"\"kind\":\"frame\""#,
        ),
        // What it shows: no commit of git's, an address that is none, and a word that nobody knows.
        (r#""table":"walkthroughs""#, "7777777", "--7777x"),
        (
            r#""table":"walkthroughs""#,
            "https://git.example/pulls",
            "javascript:alert(1)",
        ),
        (
            r#""table":"walkthroughs""#,
            r#"\"kind\":\"commits\""#,
            r#"\"kind\":\"branch\""#,
        ),
        (
            r#""table":"walkthrough_files""#,
            r#""image/png""#,
            r#""text/html""#,
        ),
        (r#""table":"walkthrough_files""#, "one.png", "../one.png"),
        (
            r#""table":"walkthrough_changes""#,
            r#"\"+Read me\""#,
            r#"\"Read me\""#,
        ),
        (
            r#""table":"walkthrough_changes""#,
            r#"\"now\":1"#,
            r#"\"now\":4294967295"#,
        ),
        (
            r#""table":"walkthrough_comments""#,
            r#"\"stop\":1"#,
            r#"\"stop\":9"#,
        ),
        (
            r#""table":"walkthrough_comments""#,
            "src/thumbs.py",
            "src/other.py",
        ),
        (
            r#""table":"walkthrough_comments""#,
            r#""post_id":"#,
            r#""post_id":1,"at":"#,
        ),
        // A text: a version that the rules would not have made, one that is not there, and how it stands.
        (r#""table":"outbox_versions""#, "set -eu", r"set -eu\u202e"),
        (r#""table":"outbox_versions""#, r#"+    return"#, "return"),
        (
            r#""table":"outbox_versions""#,
            r#""author_kind":"agent""#,
            r#""author_kind":"human""#,
        ),
        (
            r#""table":"outbox_versions""#,
            r#""number":2"#,
            r#""number":7"#,
        ),
        // The person's version, which can have other words and nothing else.
        (r#"\"text\":\"2.\""#, "set -eu", "set -ex"),
        (r#"\"text\":\"2.\""#, "pull request 63", "pull request 64"),
        // Another agent filed it than its first version says.
        (
            r#""table":"outbox_texts""#,
            r#""author_agent":"ag_0000000000000001""#,
            r#""author_agent":"ag_0000000000000002""#,
        ),
        (
            r#""table":"outbox_texts""#,
            r#"\"version\":3"#,
            r#"\"version\":2"#,
        ),
        (
            r#""table":"outbox_texts""#,
            r#"\"version\":3"#,
            r#"\"version\":4"#,
        ),
        (
            r#""table":"outbox_texts""#,
            r#"\"approvals\":1"#,
            r#"\"approvals\":0"#,
        ),
        (
            r#""table":"outbox_texts""#,
            r#"\"state\":\"waiting\""#,
            r#"\"state\":\"ready\""#,
        ),
        // Its comments, and the counts.
        (
            r#""table":"outbox_comments""#,
            r#"\"last\":1"#,
            r#"\"last\":9"#,
        ),
        (
            r#""table":"outbox_comments""#,
            r#""version":3"#,
            r#""version":5"#,
        ),
        (r#""table":"outbox_comments""#, r#""Shorter.""#, r#""  ""#),
        (
            r#""table":"outbox_comments""#,
            r#""post_id":"#,
            r#""post_id":1,"at":"#,
        ),
        (
            r#""table":"outbox_texts""#,
            r#""last_comment":3"#,
            r#""last_comment":1"#,
        ),
        (
            r#""table":"worksites""#,
            r#""last_text":3"#,
            r#""last_text":2"#,
        ),
        // Ids of files and agents that are not ids.
        (r#""table":"floors""#, "fl_", "xx_"),
        (r#"{"file":"#, r#""size":16"#, r#""size":15"#),
    ];
    for (line, what, instead) in forgeries {
        let done = std::cell::Cell::new(false);
        let forged = forged(&file, |text| {
            let hit = !done.get() && text.contains(line) && text.contains(what);
            done.set(done.get() || hit);
            Some(if hit {
                text.replacen(what, instead, 1)
            } else {
                text.to_owned()
            })
        });
        assert!(done.get(), "no line has {line} and {what}");
        let result = unpack(&forged);
        assert!(result.is_err(), "{line}: {instead} was taken");
        let refused = refusal(result);
        assert!(refused.message.contains("again"), "{instead}: {refused}");
        assert!(!refused.message.contains(instead), "{refused}");
    }
    // A row that is there twice, and a file without the worksite itself.
    let twice = |line: &str| {
        Some(if line.contains(r#""table":"floors""#) {
            line.repeat(2)
        } else {
            line.into()
        })
    };
    refusal(unpack(&forged(&file, twice)));
    let without = |line: &str| (!line.contains(r#""table":"worksites""#)).then(|| line.to_owned());
    refusal(unpack(&forged(&file, without)));
    assert_eq!(dump(&to), before);
}

#[test]
fn a_post_that_brings_comments_on_two_texts_is_refused() {
    let folder = Folder::new();
    let store = folder.open();
    full(&store);
    let file = export(&store, &repo());
    // The file numbers its posts anew.
    let post_of = |line: &str| {
        let of_a_comment = line.contains(r#""table":"outbox_comments""#);
        let (_, rest) = line.split_once("\"post_id\":").filter(|_| of_a_comment)?;
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        (!digits.is_empty()).then(|| format!("\"post_id\":{digits}"))
    };
    let first = std::cell::OnceCell::new();
    let hits = std::cell::Cell::new(0);
    let file = forged(&file, |line| {
        let Some(post) = post_of(line) else {
            return Some(line.to_owned());
        };
        let first = first.get_or_init(|| post.clone());
        hits.set(hits.get() + u32::from(*first != post));
        Some(line.replace(&post, first))
    });
    assert_eq!(hits.get(), 1);
    refusal(unpack(&file));
}

/// Each breaks a rule of today in a way that the store itself lets through, as something old might.
#[test]
fn what_no_import_would_take_is_named_and_never_quoted() {
    let odd = "Odd\nwords of somebody";
    let rows = [
        (
            "UPDATE tickets SET title = ?1 WHERE worksite = '/work/repo' AND number = 2",
            "the title of ticket 2 ",
        ),
        (
            "UPDATE tickets SET body = '  ' || ?1 WHERE worksite = '/work/repo' AND number = 3",
            "the text of ticket 3 ",
        ),
        (
            "UPDATE ticket_links SET value = ?1 WHERE kind = 'pull'",
            "a link of ticket 4 ",
        ),
        (
            "UPDATE scratchpad_entries SET text = '  ' || ?1 WHERE worksite = '/work/repo' AND number = 2",
            "note 2 ",
        ),
        (
            "UPDATE conversations SET channel = ?1 WHERE channel = 'ideas'",
            "the name of a channel ",
        ),
        (
            "UPDATE conversations SET description = ?1 WHERE channel = 'ideas'",
            "the description of a channel ",
        ),
        (
            "UPDATE worksites SET label = ?1 WHERE key = '/work/repo'",
            "the name of the worksite ",
        ),
        (
            "UPDATE jobs SET name = ?1 WHERE name = 'job-1'",
            "the name of a Job ",
        ),
        (
            "UPDATE routines SET name = ?1 WHERE worksite = '/work/repo'",
            "the name of a routine ",
        ),
        (
            "UPDATE deliveries SET news = ?1, mark = NULL WHERE agent_id IN (SELECT id FROM agents WHERE kind = 'operator')",
            "a receipt of post ",
        ),
        (
            "UPDATE worksites SET last_ticket = 3 WHERE key = '/work/repo' AND ?1 <> ''",
            "the count of tickets ",
        ),
        // The numbers in a file have a ceiling that the store does not have.
        (
            "UPDATE posts SET at = 9007199254740993 WHERE text = 'with files' AND ?1 <> ''",
            "post ",
        ),
    ];
    for (change, named) in rows {
        let folder = Folder::new();
        let store = folder.open();
        full(&store);
        let changed = folder
            .raw()
            .execute(change, [odd])
            .expect("changed by hand");
        assert!(changed > 0, "{named}: nothing to change");
        let result = unpack(&export(&store, &repo()));
        assert!(result.is_err(), "{named}: it was taken");
        let refused = refusal(result);
        assert!(refused.message.starts_with(named), "{named}: {refused}");
        assert!(!refused.message.contains("Odd"), "{refused}");
        assert!(refused.message.contains("put that right"), "{refused}");
    }

    // The name of a file, by the number of its post, which is not its id here.
    let folder = Folder::new();
    let store = folder.open();
    full(&store);
    let db = folder.raw();
    db.execute(
        "UPDATE attachments SET name = '../' || name WHERE name = '1.png'",
        [],
    )
    .expect("changed by hand");
    let post = "SELECT s.number, s.id FROM attachments f JOIN posts s ON s.id = f.post_id LIMIT 1";
    let (number, id): (i64, i64) = db
        .query_row(post, [], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("its post");
    assert_ne!(number, id);
    let refused = refusal(unpack(&export(&store, &repo())));
    let named = format!("the name of a file of post {number} ");
    assert!(refused.message.starts_with(&named), "{refused}");
}

#[test]
fn a_file_without_its_bytes_counts_as_cleared_away() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    full(&old);
    let first = AttachmentId::mint(1);
    let mut out = Vec::new();
    let bytes = |file: &Attachment| (file.id == first).then(|| BYTES.to_vec());
    old.export(&Human, &repo(), ("1.2.3", Json::Null), bytes, &mut out, 70)
        .expect("written");
    let (folder, unpacked) = unpack(&out).expect("reads");
    let files = unpacked.files().expect("files");
    assert_eq!(files.len(), 1);
    assert_eq!(
        (&files[0].0.id, &files[0].1),
        (&first, &folder.0.join("files").join(first.as_str()))
    );
    assert_eq!(std::fs::read(&files[0].1).expect("bytes"), BYTES);
    new.take_in(&Human, &unpacked, &repo(), || Ok(()), 90)
        .expect("taken in");
    let removed = "SELECT id, removed_at FROM attachments ORDER BY id";
    let second = AttachmentId::mint(2);
    assert_eq!(
        table(&to.raw(), removed, None),
        [
            vec![Value::Text(first.to_string()), Value::Null],
            vec![Value::Text(second.to_string()), Value::Integer(80)],
        ]
    );
}

/// It is made to fail at every table that it writes, and by what is done last.
#[test]
fn an_import_that_fails_anywhere_leaves_the_store_as_it_was() {
    let (from, to) = (Folder::new(), Folder::new());
    let (old, new) = (from.open(), to.open());
    full(&old);
    second(&new);
    let at = key("/there/empty");
    let add = AddWorksite {
        key: at.clone(),
        label: None,
    };
    new.add_worksite(&Human, &add, 1).expect("a worksite");
    let (_folder, unpacked) = unpack(&export(&old, &repo())).expect("reads");
    let before = dump(&to);
    let raw = to.raw();
    let mut failed = 0;
    for (name, _) in before
        .iter()
        .filter(|(name, _)| !name.starts_with("sqlite_"))
    {
        raw.execute_batch(&format!(
            "CREATE TRIGGER fail AFTER INSERT ON {name} BEGIN SELECT RAISE(ABORT, 'planted'); END"
        ))
        .expect("plant");
        let mut ends = Err(StoreError::Broken("the end".into()));
        let result = new.take_in(
            &Human,
            &unpacked,
            &at,
            || std::mem::replace(&mut ends, Ok(())),
            90,
        );
        raw.execute_batch("DROP TRIGGER fail").expect("remove");
        let Err(StoreError::Broken(why)) = result else {
            panic!("{name}: {result:?}");
        };
        failed += usize::from(why.contains("planted"));
        assert_eq!(dump(&to), before, "{name}");
    }
    assert!(failed >= 15, "only {failed}");
    new.take_in(&Human, &unpacked, &at, || Ok(()), 90)
        .expect("taken in");
}

#[test]
fn only_the_person_moves_a_worksite() {
    let folder = Folder::new();
    let store = folder.open();
    full(&store);
    let file = export(&store, &repo());
    let (_folder, unpacked) = unpack(&file).expect("reads");
    for caller in [foreman(1), operator(1)] {
        let result = store.export(&caller, &repo(), ("1", Json::Null), |_| None, Vec::new(), 1);
        assert_eq!(refused(result), hopper_domain::RefusalKind::Forbidden);
        let result = store.take_in(&caller, &unpacked, &other(), || Ok(()), 1);
        assert_eq!(refused(result), hopper_domain::RefusalKind::Forbidden);
    }
}

/// Every row of a table in which a text stands somewhere.
fn rows_with(db: &Connection, text: &str) -> Vec<String> {
    let tables = "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name";
    let mut found = Vec::new();
    for name in table(db, tables, None).into_iter().flatten() {
        let Value::Text(name) = name else { continue };
        for row in table(db, &format!("SELECT * FROM {name}"), None) {
            if format!("{row:?}").contains(text) {
                found.push(format!("{name}: {row:?}"));
            }
        }
    }
    found
}

/// What the machine noted of each open agent of the worksite, where one runs.
fn noted(store: &Store, at: &WorksiteKey) -> Vec<(AgentId, Option<String>)> {
    let open = store.agents(Some(at), false).expect("agents");
    let runs = |agent: &AgentRecord| matches!(agent.run, Run::Running { .. });
    open.iter()
        .map(|agent| {
            (
                agent.id.clone(),
                runs(agent).then(|| "what runs".to_owned()),
            )
        })
        .collect()
}

/// Ends the starts that no machine ever carried out, as the server does.
fn settle(store: &Store, at: &WorksiteKey) {
    for agent in store.agents(Some(at), false).expect("agents") {
        if agent.run == Run::Preparing {
            store
                .agent_ended(&agent.id, "It was cut off", (ProgramEnd::Exited(0), 50), 50)
                .expect("ended");
        }
    }
}

fn change(
    store: &Store,
    by: &Caller,
    (from, to): (&WorksiteKey, &WorksiteKey),
    open: &[(AgentId, Option<String>)],
) -> Result<Worksite, StoreError> {
    let wanted = NewFolder {
        worksite: from,
        folder: to,
        label: None,
        open,
        repository: None,
        left_checkout: None,
    };
    store.change_folder(by, &wanted, || Ok(()), 70)
}

#[test]
fn a_worksite_has_everything_in_its_new_folder_and_the_restarts_are_noted_with_it() {
    let folder = Folder::new();
    let store = folder.open();
    full(&store);
    settle(&store, &repo());
    let new = key("/work/renamed");
    let open = noted(&store, &repo());
    let without_talks = |at: &WorksiteKey| {
        let mut all = read_all(&store, at);
        // Each open agent is told of it in its own line, which the lines below look at.
        all["talks"] = json!(null);
        all
    };
    let ids = "SELECT id, number, title, state, rank FROM tickets ORDER BY id";
    let (before, other_before) = (without_talks(&repo()), read_all(&store, &other()));
    let tickets = table(&folder.raw(), ids, None);
    let general = store.channel(&Human, &repo(), "general").expect("general");

    let changed = change(&store, &Human, (&repo(), &new), &open).expect("changed");
    assert_eq!((&changed.key, changed.label.as_str()), (&new, "repo"));
    assert_eq!(changed.former, [repo()]);
    assert_eq!(without_talks(&new), before);
    assert_eq!(read_all(&store, &other()), other_before);
    assert_eq!(table(&folder.raw(), ids, None), tickets);
    assert_eq!(store.channel(&Human, &new, "general"), Ok(general));
    let references = table(&folder.raw(), "PRAGMA foreign_key_check", None);
    assert!(references.is_empty(), "{references:?}");

    // Nothing names the old folder but what remembers it, and what the agents were told.
    let left = rows_with(&folder.raw(), "/work/repo");
    let may = |row: &String| row.starts_with("former_folders: ") || row.contains("was /work/repo:");
    assert!(left.iter().all(may), "{left:#?}");
    let told = left.iter().filter(|row| row.starts_with("posts: "));
    assert_eq!(told.count(), open.len());

    for agent in store.agents(Some(&new), false).expect("agents") {
        let runs = matches!(agent.run, Run::Running { .. });
        let asked = agent.asked.map(|asked| (asked.wish, asked.runs));
        let expected = runs.then(|| (Wish::Restart, Some("what runs".to_owned())));
        assert_eq!(asked, expected, "{:?}", agent.id);
    }
    assert!(open.iter().any(|(_, runs)| runs.is_some()));
    assert!(open.iter().any(|(_, runs)| runs.is_none()));
}

#[test]
fn a_folder_is_not_changed_by_an_agent_nor_to_another_worksite_nor_behind_an_agents_back() {
    let folder = Folder::new();
    let store = folder.open();
    full(&store);
    let new = key("/work/renamed");
    let refusal = |by: &Caller, to: &WorksiteKey, open: &[(AgentId, Option<String>)]| match change(
        &store,
        by,
        (&repo(), to),
        open,
    ) {
        Err(StoreError::Refused(refused)) => refused.message,
        other => panic!("not refused: {other:?}"),
    };
    // Some are still to be started.
    let starting = refusal(&Human, &new, &noted(&store, &repo()));
    assert!(starting.contains("try again shortly"), "{starting}");
    settle(&store, &repo());
    let open = noted(&store, &repo());
    for by in [foreman(1), operator(1), foreman(3)] {
        assert!(refusal(&by, &new, &open).contains("only the person"));
    }
    let taken = refusal(&Human, &other(), &open);
    assert!(taken.contains("the worksite other already"), "{taken}");
    assert!(refusal(&Human, &repo(), &open).contains("already"));
    // One that came since, or runs since.
    assert!(refusal(&Human, &new, &open[1..]).contains("try again shortly"));
    let none_runs: Vec<_> = open.iter().map(|(id, _)| (id.clone(), None)).collect();
    assert!(refusal(&Human, &new, &none_runs).contains("try again shortly"));

    // What the caller does last can still stop it.
    let wanted = NewFolder {
        worksite: &repo(),
        folder: &new,
        label: None,
        open: &open,
        repository: None,
        left_checkout: None,
    };
    let broken = || Err(StoreError::Broken("no settings".into()));
    assert!(store.change_folder(&Human, &wanted, broken, 70).is_err());
    assert_eq!(rows_with(&folder.raw(), "/work/renamed"), [""; 0]);
}

#[test]
fn a_former_folder_leads_to_its_worksite_until_it_is_one_itself() {
    let folder = Folder::new();
    let store = folder.open();
    let add = |at: &str| {
        let wanted = AddWorksite {
            key: key(at),
            label: None,
        };
        store.add_worksite(&Human, &wanted, 1).expect("added")
    };
    add("/work/a");
    let go = |from: &str, to: &str| {
        let worksite = change(&store, &Human, (&key(from), &key(to)), &[]).expect("changed");
        worksite.former
    };
    assert_eq!(go("/work/a", "/work/b"), [key("/work/a")]);
    assert_eq!(go("/work/b", "/work/c"), [key("/work/a"), key("/work/b")]);
    // Back to where it was.
    assert_eq!(go("/work/c", "/work/b"), [key("/work/a"), key("/work/c")]);
    // Another repository comes to a former folder.
    assert_eq!(add("/work/a").former, []);
    add("/work/d");
    assert_eq!(go("/work/d", "/work/c"), [key("/work/d")]);
    let all = store.worksites().expect("worksites");
    let b = all.iter().find(|one| one.key == key("/work/b"));
    assert_eq!(b.expect("there").former, []);

    assert_eq!(store.folders_with_settings(), Ok(vec![key("/work/d")]));
    store.settings_gone(&key("/work/d")).expect("noted");
    assert_eq!(store.folders_with_settings(), Ok(vec![]));
}

#[test]
fn what_agents_left_in_a_repository_is_known_under_its_new_place() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    settle(&store, &repo());
    let touch = |repository: &str, name: &str, at| Touch {
        repository: repository.into(),
        thing: Thing::Branch(name.into()),
        change: Change::Made,
        job: None,
        session: None,
        at,
    };
    let all = [
        touch("/work/repo", "one", 1),
        touch("/work/repo", "both", 1),
        touch("/work/renamed", "both", 2),
        touch("/work/other", "theirs", 1),
    ];
    store.touched(&all).expect("noted");
    let wanted = NewFolder {
        worksite: &repo(),
        folder: &key("/work/renamed"),
        label: None,
        open: &noted(&store, &repo()),
        repository: Some(("/work/renamed", &["/work/repo".to_owned()])),
        left_checkout: None,
    };
    store
        .change_folder(&Human, &wanted, || Ok(()), 70)
        .expect("changed");
    let left = store.leftovers().expect("leftovers");
    let left: Vec<_> = left
        .iter()
        .map(|one| (one.repository.as_str(), &one.thing, one.touched_at))
        .collect();
    let branch = |name: &str| Thing::Branch(name.into());
    assert_eq!(
        left,
        [
            ("/work/other", &branch("theirs"), 1),
            ("/work/renamed", &branch("both"), 2),
            ("/work/renamed", &branch("one"), 1),
        ]
    );
}

#[test]
fn only_the_person_gives_a_worksite_another_name() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let name = |by: &Caller, name: &str| store.rename_worksite(by, &repo(), name, 70);
    assert!(name(&foreman(1), "Mine").is_err());
    assert!(name(&Human, &"x".repeat(61)).is_err());
    assert_eq!(name(&Human, " Shop ").expect("named").label, "Shop");
    let said = name(&Human, "Shop").expect("the same");
    assert_eq!((said.key, said.label.as_str()), (repo(), "Shop"));
    assert_eq!(name(&Human, "").expect("its own").label, "repo");
    let feed = store.changes_after(Some(0)).expect("changes").changes;
    let told = feed
        .iter()
        .filter(|one| one.body == ChangeBody::WorksiteChanged);
    assert_eq!(told.count(), 2);
}

#[test]
fn a_name_changes_with_the_folder_or_not_at_all() {
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    settle(&store, &repo());
    let first = store.rename_worksite(&Human, &repo(), "Shop", 70);
    assert_eq!(first.expect("named").label, "Shop");
    let change = |from: &WorksiteKey, to: &str, label: Option<&str>, fails: bool| {
        let wanted = NewFolder {
            worksite: from,
            folder: &key(to),
            label,
            open: &noted(&store, from),
            repository: None,
            left_checkout: None,
        };
        let last = || match fails {
            true => Err(StoreError::Broken("no".into())),
            false => Ok(()),
        };
        store.change_folder(&Human, &wanted, last, 71)
    };
    assert!(change(&repo(), "/work/web", Some(""), true).is_err());
    assert!(change(&repo(), "/work/web", Some(&"x".repeat(61)), false).is_err());
    let all = store.worksites().expect("worksites");
    assert!(all.iter().any(|it| it.key == repo() && it.label == "Shop"));

    // A blank name is the one of the new folder.
    let blank = change(&repo(), "/work/web", Some(" "), false).expect("changed");
    assert_eq!((blank.key, blank.label.as_str()), (key("/work/web"), "web"));
}
