//! The same random work on the real store and on the board in memory that the rules are tested with. After every step
//! both must say the same, so whatever the store gets wrong about a rule shows up here.

#[path = "../../domain/tests/board/mod.rs"]
mod board;
mod common;

use board::Board;
use common::{Folder, act, crew, foreman, operator, queue, repo, wanted};
use hopper_domain::Caller;
use hopper_domain::tickets::{CloseReason, HandIn, Seen, TicketNumber, TicketState};
use hopper_domain::{AgentId, JobId};
use hopper_protocol::{AssignTicket, FileTicket, Person, SeenHolder, TicketAction};
use hopper_store::{Store, TicketFilter};

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() % limit as u64).expect("below a usize")
    }

    fn rank(&mut self) -> Option<u32> {
        (self.below(2) == 0).then(|| u32::try_from(self.below(6)).expect("small") + 1)
    }
}

fn compare(store: &Store, board: &Board, step: &str) {
    let filter = TicketFilter {
        states: TicketState::ALL.to_vec(),
        ..TicketFilter::default()
    };
    let mut tickets = store
        .tickets(&Caller::Human, &filter)
        .expect("list")
        .tickets;
    tickets.sort_by_key(|t| t.number);
    let numbers: Vec<TicketNumber> = tickets.iter().map(|t| t.number).collect();
    assert_eq!(numbers, board.numbers(), "{step}");
    let expected: Vec<(u32, u32)> = board.queue().iter().map(|n| n.0).zip(1..).collect();
    assert_eq!(queue(store), expected, "{step}: the queue");
    for ticket in tickets {
        let number = ticket.number;
        assert_eq!(ticket.state, board.state(number), "{step}: {number}");
        let assigned = ticket.assigned_to.map(|b| b.id);
        assert_eq!(assigned, board.assigned_job(number), "{step}: {number}");
        let holder = board.standing(number).hold().map(|h| &h.holder);
        let same = match (&ticket.holder, holder) {
            (None, None) | (Some(Person::Human), Some(hopper_domain::Holder::Human)) => true,
            (
                Some(Person::Foreman { agent_id, .. } | Person::Operator { agent_id, .. }),
                Some(
                    hopper_domain::Holder::Foreman { agent, .. }
                    | hopper_domain::Holder::Operator { agent, .. },
                ),
            ) => agent_id == agent,
            _ => false,
        };
        assert!(same, "{step}: {number} is held by {:?}", ticket.holder);
        assert_eq!(
            ticket.held_since,
            board.hold_since(number),
            "{step}: {number}"
        );
        let page = store
            .posts(&Caller::Human, ticket.conversation_id, None, Some(200))
            .expect("posts");
        let kinds: Vec<_> = page.posts.iter().filter_map(|p| p.change).collect();
        assert_eq!(kinds, board.kinds(number), "{step}: {number}");
    }
}

fn run(seed: u64, worked: &mut [u32; 11]) {
    let callers: Vec<Caller> = [Caller::Human, foreman(1), foreman(2)]
        .into_iter()
        .chain((1..=4).map(operator))
        .collect();
    let mut random = Random(seed);
    let folder = Folder::new();
    let store = folder.open();
    crew(&store);
    let mut board = Board::new();
    for step in 0..100 {
        let label = format!("seed {seed} step {step}");
        let numbers = board.numbers();
        let kind = match random.below(11) {
            _ if numbers.len() < 3 => 0,
            // Closing is for good, so do it less often, or the board soon holds nothing to work on.
            8 if random.below(3) > 0 => 3,
            kind => kind,
        };
        let caller = &callers[random.below(callers.len())];
        // The board counts one for each of these, and the time a hold began is compared too.
        let now = board.next_time();
        let ok = if kind == 0 {
            let parent = numbers
                .first()
                .copied()
                .filter(|first| random.below(3) == 0 && board.state(*first) != TicketState::Closed);
            let new = FileTicket {
                parent,
                ..wanted("ticket")
            };
            store
                .file_ticket(&Caller::Human, &new, 0, now)
                .expect("file");
            match parent {
                Some(parent) => board.file_under("ticket", parent),
                None => board.file("ticket"),
            };
            true
        } else if kind == 10 {
            let n = random.below(4) as u64 + 1;
            let released = store.release_held_by(&AgentId::mint(n), now).expect("end");
            let expected = board.end_session(&JobId::mint(n));
            let released: Vec<_> = released.into_iter().map(|(_, number)| number).collect();
            assert_eq!(released, expected, "{label}");
            !released.is_empty()
        } else {
            let number = numbers[random.below(numbers.len())];
            let holder = board.standing(number).hold().map(|h| h.holder.clone());
            let caller = callers
                .iter()
                .find(|c| holder.as_ref().is_some_and(|h| h.is(c)) && random.below(2) == 0)
                .unwrap_or(caller);
            let action = match kind {
                1 => Some(TicketAction::Promote {
                    rank: random.rank(),
                }),
                2 => Some(TicketAction::Rerank {
                    rank: random.rank().unwrap_or(1),
                }),
                3 => Some(TicketAction::Claim),
                4 => Some(TicketAction::Block),
                5 => Some(TicketAction::Finish),
                6 => Some(TicketAction::Release {
                    rank: random.rank(),
                }),
                7 => Some(TicketAction::Return {
                    rank: random.rank(),
                }),
                8 => Some(TicketAction::Close {
                    reason: CloseReason::Dropped,
                }),
                _ => None,
            };
            let (real, expected) = match action {
                Some(action) => (
                    store
                        .act_on_ticket(caller, &repo(), number, &act(action, "why"), now)
                        .map(drop),
                    board.act(caller, number, action.into(), "why"),
                ),
                None if random.below(3) == 0 => (
                    store
                        .withdraw_assignment(caller, &repo(), number, now)
                        .map(drop),
                    board.withdraw(caller, number),
                ),
                None => {
                    let job = holder.and_then(|h| h.job().cloned());
                    let target = random.below(4) as u64 + 1;
                    let to = AssignTicket {
                        job_id: JobId::mint(target),
                        text: None,
                        rules: vec![],
                        limits: vec![],
                        blueprint: None,
                        seen_holder: job.clone().map(|job_id| SeenHolder::Operator { job_id }),
                        key: None,
                    };
                    let seen = job.map(Seen::Operator);
                    (
                        store
                            .assign_ticket(caller, &repo(), number, &to, HandIn::Commit, now)
                            .map(drop),
                        board
                            .assign(caller, number, target, seen.as_ref())
                            .map(drop),
                    )
                }
            };
            let expected = expected.map_err(hopper_store::StoreError::Refused);
            assert_eq!(real, expected, "{label}: {action:?} on {number}");
            expected.is_ok()
        };
        worked[kind] += u32::from(ok);
        compare(&store, &board, &label);
    }
}

#[test]
fn random_work_leaves_the_store_and_the_rules_agreeing() {
    let mut worked = [0_u32; 11];
    for seed in 1..=60 {
        run(seed, &mut worked);
    }
    assert!(
        worked.iter().all(|n| *n > 0),
        "some kind never worked: {worked:?}"
    );
}
