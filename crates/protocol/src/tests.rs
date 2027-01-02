use crate::{
    ActOnTicket, AssignTicket, Change, ChangeBody, Conversation, ConversationKind, EditTicket,
    Person, TicketAction, WritePost,
};
use hopper_domain::tickets::{CloseReason, TicketNumber, TicketState};
use hopper_domain::{AgentId, FloorId, JobId, WorksiteKey};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn read<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}

#[test]
fn an_action_is_named_beside_its_text() {
    let act: ActOnTicket = read(json!({"action": "close", "reason": "merged"})).expect("reads");
    assert_eq!(
        act.action,
        TicketAction::Close {
            reason: CloseReason::Merged
        }
    );
    assert_eq!(act.text, "");

    let act: ActOnTicket =
        read(json!({"action": "release", "rank": 2, "text": "not me"})).expect("reads");
    assert_eq!(act.action, TicketAction::Release { rank: Some(2) });

    assert!(
        read::<ActOnTicket>(json!({"action": "close"})).is_err(),
        "no reason"
    );
    assert!(read::<ActOnTicket>(json!({"action": "note", "text": "hi"})).is_err());
    assert!(read::<ActOnTicket>(json!({"state": "claimed", "text": "hi"})).is_err());
}

#[test]
fn a_null_parent_differs_from_no_parent_field() {
    let edit = |value| read::<EditTicket>(value).expect("reads").parent;
    assert_eq!(edit(json!({})), None);
    assert_eq!(edit(json!({"parent": null})), Some(None));
    assert_eq!(edit(json!({"parent": 3})), Some(Some(TicketNumber(3))));
    assert!(read::<EditTicket>(json!({"titel": "x"})).is_err());
}

#[test]
fn ids_are_checked_while_reading() {
    let wrong = read::<AssignTicket>(json!({"job_id": "kestrel-42"})).expect_err("not an id");
    assert!(wrong.contains("not a Job id"), "{wrong}");
    assert!(!wrong.contains("kestrel"), "{wrong}");
    let job = JobId::mint(7);
    let right: AssignTicket = read(json!({"job_id": job.as_str()})).expect("an id");
    assert_eq!(right.job_id, job);
}

#[test]
fn people_and_changes_read_back_as_written() {
    let person = Person::Foreman {
        agent_id: AgentId::mint(1),
        floor_id: FloorId::mint(2),
    };
    let written = serde_json::to_value(&person).expect("writes");
    assert_eq!(written["kind"], "foreman");
    assert_eq!(read(written), Ok(person));

    let change = Change {
        id: 9,
        at: 1000,
        worksite: WorksiteKey::parse("/work/repo").expect("a worksite"),
        body: ChangeBody::TicketMoved {
            number: TicketNumber(4),
            state: TicketState::Ready,
        },
    };
    let written = serde_json::to_value(&change).expect("writes");
    assert_eq!(
        written,
        json!({"id": 9, "at": 1000, "worksite": "/work/repo", "type": "ticket_moved", "number": 4, "state": "ready"})
    );
    assert_eq!(read(written), Ok(change));
}

#[test]
fn a_conversation_says_what_it_is_about() {
    let conversation = Conversation {
        id: 3,
        worksite: WorksiteKey::parse("/work/repo").expect("a worksite"),
        about: ConversationKind::Channel {
            name: "general".into(),
            description: String::new(),
            archived_at: None,
        },
        unread: 2,
        unanswered: 1,
        read_through: 0,
    };
    let written = serde_json::to_value(&conversation).expect("writes");
    assert_eq!(
        (&written["kind"], &written["name"]),
        (&json!("channel"), &json!("general"))
    );
    assert_eq!(read(written), Ok(conversation));

    let post: WritePost = read(json!({"text": "hi"})).expect("a key is optional");
    assert_eq!(post.key, None);
    assert!(read::<WritePost>(json!({"text": "hi", "author": "human"})).is_err());
}
