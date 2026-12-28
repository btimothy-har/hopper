//! Random callers doing random things, checked after every step.

mod board;

use board::{Board, foreman, human, job, operator};
use hopper_domain::Caller;
use hopper_domain::tickets::{Action, CloseReason, Seen, Standing, TicketState};
use std::collections::BTreeSet;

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

fn check(board: &Board, step: &str) {
    let numbers = board.numbers();
    let ready: BTreeSet<_> = numbers
        .iter()
        .copied()
        .filter(|n| board.state(*n) == TicketState::Ready)
        .collect();
    let queued: BTreeSet<_> = board.queue().iter().copied().collect();
    assert_eq!(
        queued.len(),
        board.queue().len(),
        "{step}: a ticket is queued twice"
    );
    assert_eq!(
        queued, ready,
        "{step}: the queue is exactly the ready tickets"
    );
    for number in numbers {
        if let Standing::Done | Standing::Closed(_) | Standing::New = board.standing(number)
            && board.state(number) != TicketState::Done
        {
            assert_eq!(
                board.assigned_job(number),
                None,
                "{step}: {number} is assigned"
            );
        }
        if board.state(number) == TicketState::Closed {
            assert!(
                !board.has_open_children(number),
                "{step}: open child under {number}"
            );
        }
    }
}

#[test]
fn random_work_never_breaks_the_board() {
    let callers: Vec<Caller> = [human(), foreman(1), foreman(2)]
        .into_iter()
        .chain((1..=4).map(operator))
        .collect();
    let mut worked = [0_u32; 11];

    for seed in 1..=200 {
        let mut random = Random(seed);
        let mut board = Board::new();
        for step in 0..120 {
            let caller = &callers[random.below(callers.len())];
            let kind = if board.numbers().len() < 3 {
                0
            } else {
                random.below(11)
            };
            let numbers = board.numbers();
            let ok = if kind == 0 {
                match numbers.first() {
                    Some(first)
                        if random.below(3) == 0 && board.state(*first) != TicketState::Closed =>
                    {
                        board.file_under("child", *first)
                    }
                    _ => board.file("ticket"),
                };
                true
            } else if kind == 10 {
                let n = random.below(4) as u64 + 1;
                !board.end_session(&job(n)).is_empty()
            } else {
                let number = numbers[random.below(numbers.len())];
                let action = match kind {
                    1 => Some(Action::Promote {
                        rank: random.rank(),
                    }),
                    2 => Some(Action::Rerank {
                        rank: random.rank().unwrap_or(1),
                    }),
                    3 => Some(Action::Claim),
                    4 => Some(Action::Block),
                    5 => Some(Action::Finish),
                    6 => Some(Action::Release {
                        rank: random.rank(),
                    }),
                    7 => Some(Action::Return {
                        rank: random.rank(),
                    }),
                    8 => Some(Action::Close {
                        reason: CloseReason::Dropped,
                    }),
                    _ => None,
                };
                // A holder acts on its own ticket more often than chance would have it.
                let holder = board
                    .standing(number)
                    .hold()
                    .map(|hold| hold.holder.clone());
                let caller = callers
                    .iter()
                    .find(|c| holder.as_ref().is_some_and(|h| h.is(c)) && random.below(2) == 0)
                    .unwrap_or(caller);
                match action {
                    Some(action) => board.act(caller, number, action, "why").is_ok(),
                    None if random.below(3) == 0 => board.withdraw(caller, number).is_ok(),
                    None => {
                        let seen = holder.and_then(|h| h.job().cloned()).map(Seen::Operator);
                        let target = random.below(4) as u64 + 1;
                        board.assign(caller, number, target, seen.as_ref()).is_ok()
                    }
                }
            };
            worked[kind] += u32::from(ok);
            check(&board, &format!("seed {seed} step {step} kind {kind}"));
        }
    }
    assert!(
        worked.iter().all(|n| *n > 0),
        "some kind never worked: {worked:?}"
    );
}
