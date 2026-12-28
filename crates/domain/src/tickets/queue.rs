use super::TicketNumber;

/// How a change affects its worksite's queue of ready tickets. The first in the queue has rank 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueMove {
    /// The queue does not change.
    Stay,
    /// The ticket leaves. The store remembers the rank it had.
    Leave,
    /// The ticket stands at this rank, or last if the queue is shorter.
    EnterAt(u32),
    /// The ticket returns to the rank it had when it left, or last if it never had one.
    GoBack,
}

/// The queue after `moved` makes its move. `queue` is the ready tickets in order, with or without `moved`, and
/// `remembered` is the rank `moved` last had.
///
/// The answer is always the whole queue, and a ticket's rank is its position in it. A released ticket that kept its
/// old number would share it with whichever ticket holds that number by then, and two ready tickets could both be
/// first.
pub fn arrange(
    queue: &[TicketNumber],
    moved: TicketNumber,
    remembered: Option<u32>,
    step: QueueMove,
) -> Vec<TicketNumber> {
    if step == QueueMove::Stay {
        return queue.to_vec();
    }
    let mut order: Vec<TicketNumber> = queue.iter().copied().filter(|n| *n != moved).collect();
    let rank = match step {
        QueueMove::Stay | QueueMove::Leave => None,
        QueueMove::EnterAt(rank) => Some(rank),
        QueueMove::GoBack => Some(remembered.unwrap_or(u32::MAX)),
    };
    if let Some(rank) = rank {
        let position = (rank.max(1) - 1) as usize;
        order.insert(position.min(order.len()), moved);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(raw: &[u32]) -> Vec<TicketNumber> {
        raw.iter().copied().map(TicketNumber).collect()
    }

    #[test]
    fn moves_place_the_ticket_and_keep_everyone_else_in_order() {
        let queue = numbers(&[1, 2, 3]);
        let four = TicketNumber(4);
        for (label, moved, remembered, step, expected) in [
            (
                "stay",
                TicketNumber(2),
                None,
                QueueMove::Stay,
                &[1, 2, 3][..],
            ),
            ("leave", TicketNumber(2), None, QueueMove::Leave, &[1, 3]),
            (
                "enter first",
                four,
                None,
                QueueMove::EnterAt(1),
                &[4, 1, 2, 3],
            ),
            (
                "enter middle",
                four,
                None,
                QueueMove::EnterAt(3),
                &[1, 2, 4, 3],
            ),
            (
                "enter past the end",
                four,
                None,
                QueueMove::EnterAt(99),
                &[1, 2, 3, 4],
            ),
            (
                "move down",
                TicketNumber(1),
                None,
                QueueMove::EnterAt(3),
                &[2, 3, 1],
            ),
            (
                "move up",
                TicketNumber(3),
                None,
                QueueMove::EnterAt(1),
                &[3, 1, 2],
            ),
            ("go back", four, Some(2), QueueMove::GoBack, &[1, 4, 2, 3]),
            (
                "go back, never ranked",
                four,
                None,
                QueueMove::GoBack,
                &[1, 2, 3, 4],
            ),
        ] {
            assert_eq!(
                arrange(&queue, moved, remembered, step),
                numbers(expected),
                "{label}"
            );
        }
    }
}
