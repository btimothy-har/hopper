//! The ticket rules as a board uses them, case by case.

mod board;

use board::{Board, foreman, human, operator};
use hopper_domain::Caller;
use hopper_domain::RefusalKind::{Conflict, Forbidden, Invalid};
use hopper_domain::tickets::{
    Action, AssignOutcome, CloseReason, Seen, Standing, TicketState, UpdateKind,
};

const PROMOTE: Action = Action::Promote { rank: None };
const RELEASE: Action = Action::Release { rank: None };
const RETURN: Action = Action::Return { rank: None };
const CLOSE: Action = Action::Close {
    reason: CloseReason::Completed,
};

#[test]
fn the_second_claim_of_a_ready_ticket_loses() {
    let mut board = Board::new();
    let ticket = board.ready("race");
    board
        .act(&operator(1), ticket, Action::Claim, "")
        .expect("first");
    let refusal = board.refused(&operator(2), ticket, Action::Claim, "");
    assert_eq!(refusal.kind, Conflict);
    assert_eq!(
        refusal.message,
        "ticket #1 is held by a Job: read_ticket says which. Ask it to release it, in a post on the \
         ticket"
    );
    assert_eq!(board.kinds(ticket).last(), Some(&UpdateKind::Claim));
}

#[test]
fn an_operator_neither_claims_nor_promotes_a_new_ticket() {
    let mut board = Board::new();
    let ticket = board.file("new only");
    assert_eq!(
        board.refused(&operator(1), ticket, Action::Claim, "").kind,
        Conflict
    );
    assert_eq!(
        board.refused(&operator(1), ticket, PROMOTE, "").kind,
        Forbidden
    );
}

#[test]
fn nobody_else_moves_a_held_ticket() {
    let mut board = Board::new();
    let ticket = board.held_by_job_one("held");
    let other_floor = foreman(2);
    let to_person = "ticket #1 is held by a Job: ask it to release it, assign the ticket to another Job, or close that \
                     Job, which releases all that it holds";
    let to_foreman = "ticket #1 is held by a Job: read_ticket says which. Ask it to release it, assign the ticket to \
                      another Job, or close that Job, which releases all that it holds";
    let to_operator = "ticket #1 is held by a Job: read_ticket says which. Ask it to release it, in a post on the \
                       ticket";
    let to_other_floor = "ticket #1 is held by another Foreman or one of its Jobs: ask for it in a post on the ticket";
    let new_only = "ticket #1 is claimed: only a new ticket can be promoted";
    let ready_only = "ticket #1 is claimed: only a ready ticket is in the queue";
    let done_only = "ticket #1 is claimed: only a done ticket can be returned";
    let no_close = "only a Foreman or the person may close a ticket";
    for (caller, action, kind, words) in [
        (&foreman(1), RELEASE, Conflict, to_foreman),
        (&operator(2), Action::Claim, Conflict, to_operator),
        (&operator(2), Action::Block, Conflict, to_operator),
        (&operator(2), Action::Finish, Conflict, to_operator),
        (&human(), RELEASE, Conflict, to_person),
        (&other_floor, CLOSE, Forbidden, to_other_floor),
        (&operator(1), CLOSE, Forbidden, no_close),
        (&foreman(1), PROMOTE, Conflict, new_only),
        (
            &foreman(1),
            Action::Rerank { rank: 1 },
            Conflict,
            ready_only,
        ),
        (&foreman(1), RETURN, Conflict, done_only),
    ] {
        let refusal = board.refused(caller, ticket, action, "why");
        assert_eq!(refusal.kind, kind, "{action:?} by {caller:?}");
        assert_eq!(refusal.message, words, "{action:?} by {caller:?}");
    }
}

#[test]
fn a_refusal_names_a_foreman_that_holds_a_ticket_and_no_id() {
    let mut board = Board::new();
    let ticket = board.ready("the foreman's");
    board
        .act(&foreman(1), ticket, Action::Claim, "")
        .expect("claim");
    let own = board.refused(&operator(1), ticket, Action::Claim, "");
    assert_eq!(
        own.message,
        "ticket #1 is held by the Foreman: ask the Foreman to release it, in a post on the ticket"
    );
    let persons = board.refused(&human(), ticket, RELEASE, "why");
    assert_eq!(
        persons.message,
        "ticket #1 is held by the Foreman: ask the Foreman to release it, or assign the ticket to a Job"
    );
}

#[test]
fn an_agent_is_told_to_ask_the_person_for_what_they_hold() {
    let mut board = Board::new();
    let ticket = board.ready("the person's");
    board
        .act(&human(), ticket, Action::Claim, "")
        .expect("claim");
    for (caller, action) in [(&foreman(1), CLOSE), (&operator(1), Action::Claim)] {
        let refusal = board.refused(caller, ticket, action, "why");
        assert_eq!(
            refusal.message,
            "ticket #1 is held by the person: ask them to release it, in a post on the ticket",
            "{action:?} by {caller:?}"
        );
    }
}

#[test]
fn a_late_action_is_refused_and_never_becomes_a_claim() {
    // If callers sent the state they believe a ticket is in, a foreman's note on a claimed ticket that was just
    // released would arrive as "claimed", and claim the ticket for the foreman.
    let mut board = Board::new();
    let ticket = board.held_by_job_one("moved on");
    board
        .act(&operator(1), ticket, RELEASE, "letting go")
        .expect("release");
    for action in [Action::Block, Action::Finish, RELEASE, RETURN] {
        assert_eq!(
            board.refused(&foreman(1), ticket, action, "late").kind,
            Conflict,
            "{action:?}"
        );
    }
    assert_eq!(board.state(ticket), TicketState::Ready);
}

#[test]
fn blocking_and_resuming_keep_the_time_of_the_claim() {
    let mut board = Board::new();
    let ticket = board.held_by_job_one("pause");
    let since = board.hold_since(ticket);
    board
        .act(&operator(1), ticket, Action::Block, "waiting for a key")
        .expect("block");
    assert_eq!(board.hold_since(ticket), since);
    board
        .act(&operator(1), ticket, Action::Block, "and now for a review")
        .expect("new reason");
    board
        .act(&operator(1), ticket, Action::Claim, "")
        .expect("resume");
    assert_eq!(board.hold_since(ticket), since);
    assert_eq!(board.state(ticket), TicketState::Claimed);
}

#[test]
fn a_done_ticket_goes_back_only_by_return_or_assignment() {
    let mut board = Board::new();
    let ticket = board.held_by_job_one("finish");
    board
        .act(&operator(1), ticket, Action::Finish, "shipped")
        .expect("done");
    for action in [Action::Claim, Action::Block, Action::Finish, RELEASE] {
        assert_eq!(
            board.refused(&operator(1), ticket, action, "again").kind,
            Conflict
        );
    }
    assert_eq!(
        board.refused(&operator(1), ticket, RETURN, "").kind,
        Forbidden
    );

    let sent_back = board.assign(&foreman(1), ticket, 1, None).expect("assign");
    assert!(matches!(sent_back, AssignOutcome::Assigned(_)));
    assert_eq!(
        board.refused(&operator(2), ticket, Action::Claim, "").kind,
        Conflict
    );
    board
        .act(&operator(1), ticket, Action::Claim, "")
        .expect("rework");
    assert!(
        board.assigned_job(ticket).is_none(),
        "claiming uses the assignment up"
    );

    board
        .act(&operator(1), ticket, Action::Finish, "again")
        .expect("done");
    board
        .act(&human(), ticket, RETURN, "")
        .expect("the person may return it");
    assert_eq!(board.state(ticket), TicketState::Ready);
}

#[test]
fn a_takeover_needs_an_assignment() {
    let mut board = Board::new();
    let ticket = board.held_by_job_one("hand over");
    let seen = Seen::Operator(board::job(1));
    board
        .assign(&foreman(1), ticket, 2, Some(&seen))
        .expect("assign");
    board
        .act(&operator(2), ticket, Action::Claim, "")
        .expect("take over");
    assert_eq!(board.kinds(ticket).last(), Some(&UpdateKind::Takeover));

    board
        .act(&operator(2), ticket, Action::Block, "waiting")
        .expect("block");
    let seen = Seen::Operator(board::job(2));
    board
        .assign(&foreman(1), ticket, 1, Some(&seen))
        .expect("assign back");
    board
        .act(&operator(1), ticket, Action::Claim, "")
        .expect("take over a blocked one");
    assert_eq!(board.state(ticket), TicketState::Claimed);
}

#[test]
fn who_may_close_a_held_ticket() {
    let mut board = Board::new();
    let ticket = board.held_by_job_one("own job");
    board
        .act(&foreman(1), ticket, CLOSE, "")
        .expect("over its own job");

    let ticket = board.held_by_job_one("person closes");
    board
        .act(&human(), ticket, CLOSE, "")
        .expect("over any job");

    let ticket = board.ready("foreman holds");
    board
        .act(&foreman(1), ticket, Action::Claim, "")
        .expect("claim");
    board.act(&foreman(1), ticket, CLOSE, "").expect("its own");

    let ticket = board.ready("person holds");
    board
        .act(&human(), ticket, Action::Claim, "")
        .expect("claim");
    assert_eq!(board.refused(&foreman(1), ticket, CLOSE, "").kind, Conflict);
    board.act(&human(), ticket, CLOSE, "").expect("their own");
    assert_eq!(
        board.refused(&human(), ticket, CLOSE, "").message,
        "ticket #4 is closed"
    );
}

#[test]
fn a_ticket_with_open_children_stays_open() {
    let mut board = Board::new();
    let parent = board.file("parent");
    let child = board.file_under("child", parent);
    let refusal = board.refused(&foreman(1), parent, CLOSE, "");
    assert_eq!(refusal.message, "ticket #1 has open tickets under it: #2");
    board
        .act(&foreman(1), child, CLOSE, "")
        .expect("child first");
    board
        .act(&foreman(1), parent, CLOSE, "")
        .expect("then parent");
}

#[test]
fn which_updates_need_words() {
    let mut board = Board::new();
    let ticket = board.held_by_job_one("words");
    for action in [Action::Block, Action::Finish, RELEASE] {
        assert_eq!(
            board.refused(&operator(1), ticket, action, " ").kind,
            Invalid,
            "{action:?}"
        );
    }
    // Claiming what you hold is a no-op without words, and with words it belongs in the conversation.
    let before = board.kinds(ticket).len();
    board
        .act(&operator(1), ticket, Action::Claim, "  ")
        .expect("no-op");
    assert_eq!(board.kinds(ticket).len(), before);
    assert_eq!(
        board
            .refused(&operator(1), ticket, Action::Claim, "halfway")
            .message,
        "you hold ticket #1 already: post in its conversation instead. To link a branch or a pull \
         request, claim it again without a text"
    );
}

#[test]
fn ranks_start_at_one() {
    let mut board = Board::new();
    let fresh = board.file("fresh");
    let zero = Some(0);
    let refused = board.refused(&human(), fresh, Action::Promote { rank: zero }, "");
    assert_eq!(refused.kind, Invalid);
    let ready = board.ready("ready");
    assert_eq!(
        board
            .refused(&human(), ready, Action::Rerank { rank: 0 }, "")
            .kind,
        Invalid
    );
    let held = board.held_by_job_one("held");
    let refused = board.refused(&operator(1), held, Action::Release { rank: zero }, "bye");
    assert_eq!(refused.kind, Invalid);
}

#[test]
fn promoted_tickets_go_on_top_and_released_ones_go_back_to_their_place() {
    let mut board = Board::new();
    let (a, b, c) = (board.ready("a"), board.ready("b"), board.ready("c"));
    assert_eq!(board.queue(), [c, b, a]);

    // b must not get its old rank 2 back beside whichever ticket holds rank 2 by then.
    board
        .act(&operator(1), b, Action::Claim, "")
        .expect("claim");
    assert_eq!(board.queue(), [c, a]);
    board
        .act(&operator(1), b, RELEASE, "not me")
        .expect("release");
    assert_eq!(board.queue(), [c, b, a]);

    board
        .act(&operator(1), a, Action::Claim, "")
        .expect("claim");
    board
        .act(&operator(1), a, Action::Release { rank: Some(1) }, "urgent")
        .expect("release");
    assert_eq!(board.queue(), [a, c, b]);
    board
        .act(&human(), a, Action::Rerank { rank: 9 }, "")
        .expect("rerank");
    assert_eq!(board.queue(), [c, b, a]);
}

#[test]
fn assignment_refuses_when_the_holder_is_not_who_the_caller_saw() {
    let mut board = Board::new();
    let ctrl = foreman(1);
    let job_held = board.held_by_job_one("job holds");
    let floor_held = board.ready("foreman holds");
    board
        .act(&ctrl, floor_held, Action::Claim, "")
        .expect("claim");
    let person_held = board.ready("person holds");
    board
        .act(&human(), person_held, Action::Claim, "")
        .expect("claim");

    let job = Seen::Operator(board::job(1));
    let other_job = Seen::Operator(board::job(2));
    let floor = Seen::Foreman(board::foreman_agent(1));
    let person = Seen::Human;
    for (ticket, seen, recorded) in [
        (job_held, None, false),
        (job_held, Some(&other_job), false),
        (job_held, Some(&floor), false),
        (job_held, Some(&job), true),
        (floor_held, None, false),
        (floor_held, Some(&job), false),
        (floor_held, Some(&floor), true),
        (person_held, None, false),
        (person_held, Some(&floor), false),
        (person_held, Some(&person), true),
    ] {
        let outcome = board.assign(&ctrl, ticket, 2, seen).expect("allowed");
        assert_eq!(
            outcome != AssignOutcome::HolderChanged,
            recorded,
            "{ticket} seen {seen:?}"
        );
    }
    // The holder itself may be named again without saying who holds it.
    let outcome = board.assign(&ctrl, job_held, 1, None).expect("allowed");
    assert_ne!(outcome, AssignOutcome::HolderChanged);
}

#[test]
fn who_may_be_assigned_what() {
    let mut board = Board::new();
    let fresh = board.file("fresh");
    let ready = board.ready("ready");
    let refused = |board: &mut Board, caller: Caller, ticket, job| {
        board
            .assign(&caller, ticket, job, None)
            .expect_err("refused")
            .kind
    };
    assert_eq!(refused(&mut board, operator(1), ready, 1), Forbidden);
    assert_eq!(refused(&mut board, foreman(1), fresh, 1), Conflict);
    assert_eq!(
        refused(&mut board, foreman(1), ready, 3),
        Forbidden,
        "another floor's job"
    );
    board.close_job(2);
    assert_eq!(
        refused(&mut board, foreman(1), ready, 2),
        Conflict,
        "a closed job"
    );
    board
        .assign(&human(), ready, 3, None)
        .expect("the person may pick any open job");
}

#[test]
fn a_withdrawn_job_waits_until_it_is_assigned_again() {
    let mut board = Board::new();
    let ticket = board.ready("withdrawn");
    board.assign(&foreman(1), ticket, 1, None).expect("assign");
    board.withdraw(&foreman(1), ticket).expect("withdraw");
    let refusal = board.refused(&operator(1), ticket, Action::Claim, "");
    assert_eq!(
        (refusal.kind, refusal.message.as_str()),
        (Forbidden, "ticket #1 was withdrawn from your Job")
    );
    board
        .assign(&foreman(1), ticket, 1, None)
        .expect("assign again");
    board
        .act(&operator(1), ticket, Action::Claim, "")
        .expect("claim");

    // Withdrawing never stops a job that already holds the ticket from picking it up again.
    board
        .assign(&foreman(1), ticket, 1, None)
        .expect("assign the holder");
    board.withdraw(&foreman(1), ticket).expect("withdraw");
    board
        .act(&operator(1), ticket, Action::Block, "waiting")
        .expect("block");
    board
        .act(&operator(1), ticket, Action::Claim, "")
        .expect("resume");
}

#[test]
fn an_undelivered_assignment_is_undone_whatever_happened_to_other_tickets() {
    let mut board = Board::new();
    let ticket = board.ready("meant for job two");
    board.assign(&foreman(1), ticket, 1, None).expect("first");
    let AssignOutcome::Assigned(second) =
        board.assign(&foreman(1), ticket, 2, None).expect("second")
    else {
        panic!("nobody holds it");
    };
    // This promotion moves the ticket down a rank, which must not stop the undo below.
    board.ready("something else");
    assert!(board.undo(ticket, &second.undo));
    assert_eq!(board.assigned_job(ticket), Some(board::job(1)));

    // A later assignment, even to the same job, is not undone.
    let AssignOutcome::Assigned(third) = board.assign(&foreman(1), ticket, 2, None).expect("third")
    else {
        panic!("nobody holds it");
    };
    board.assign(&foreman(1), ticket, 2, None).expect("fourth");
    assert!(!board.undo(ticket, &third.undo));
    assert_eq!(board.assigned_job(ticket), Some(board::job(2)));

    // Nor is one that the job has already acted on.
    let AssignOutcome::Assigned(fifth) = board.assign(&foreman(1), ticket, 2, None).expect("fifth")
    else {
        panic!("nobody holds it");
    };
    board
        .act(&operator(2), ticket, Action::Claim, "")
        .expect("claim");
    assert!(!board.undo(ticket, &fifth.undo));
    assert_eq!(board.state(ticket), TicketState::Claimed);
}

#[test]
fn a_session_end_frees_its_tickets_and_keeps_another_jobs_assignment() {
    let mut board = Board::new();
    let own = board.held_by_job_one("assigned to itself");
    board.assign(&foreman(1), own, 1, None).expect("assign");
    let handed_over = board.held_by_job_one("assigned to job two");
    let seen = Seen::Operator(board::job(1));
    board
        .assign(&foreman(1), handed_over, 2, Some(&seen))
        .expect("assign");
    let done = board.held_by_job_one("done");
    board
        .act(&operator(1), done, Action::Finish, "shipped")
        .expect("done");

    assert_eq!(board.end_session(&board::job(1)), [own, handed_over]);
    assert_eq!(board.assigned_job(own), None);
    assert_eq!(board.assigned_job(handed_over), Some(board::job(2)));
    assert_eq!(
        board.kinds(own).last(),
        Some(&UpdateKind::ReleaseSessionEnd)
    );
    assert!(matches!(board.standing(done), Standing::Done));
}

#[test]
fn any_job_in_the_worksite_may_claim_a_ticket_assigned_to_another() {
    // An open question: an assignment is guidance, and a claim by someone else uses it up. This test is here so that
    // a change of mind is a visible change.
    let mut board = Board::new();
    let ticket = board.ready("meant for job one");
    board.assign(&foreman(1), ticket, 1, None).expect("assign");
    board
        .act(&operator(2), ticket, Action::Claim, "")
        .expect("claim");
    assert_eq!(board.assigned_job(ticket), None);
}
