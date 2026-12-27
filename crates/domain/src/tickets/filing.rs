use super::TicketNumber;
use crate::{Caller, Refusal, WorksiteKey, text as length};
use std::collections::BTreeSet;

pub const MAX_TITLE: usize = 120;
pub const MAX_BODY: usize = 8000;

/// How many tickets one list answers with, unless it asks for fewer or more.
pub const DEFAULT_LIST: usize = 500;
pub const MAX_LIST: usize = 1000;

pub fn list_limit(limit: Option<usize>) -> Result<usize, Refusal> {
    match limit.unwrap_or(DEFAULT_LIST) {
        limit @ 1..=MAX_LIST => Ok(limit),
        _ => Err(Refusal::invalid(format!("a limit is 1 to {MAX_LIST}"))),
    }
}

/// Everybody may read, file and act on tickets in the worksites they may act in.
pub fn check_worksite(caller: &Caller, worksite: &WorksiteKey) -> Result<(), Refusal> {
    if caller.may_act_in(worksite) {
        Ok(())
    } else {
        Err(Refusal::forbidden(
            "an Operator reaches only the tickets of its own worksite",
        ))
    }
}

pub fn title(raw: &str) -> Result<String, Refusal> {
    length::one_line(raw, MAX_TITLE, || {
        format!("a ticket needs a title of one line, 1 to {MAX_TITLE} characters")
    })
}

pub fn body(raw: &str) -> Result<String, Refusal> {
    length::filled(raw, MAX_BODY, || {
        format!("a ticket needs a text of 1 to {MAX_BODY} characters")
    })
}

/// A ticket's own words, checked and ready to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTicket {
    pub title: String,
    pub body: String,
    pub labels: Vec<String>,
}

impl NewTicket {
    pub fn new<S: AsRef<str>>(title: &str, body: &str, labels: &[S]) -> Result<Self, Refusal> {
        Ok(Self {
            title: self::title(title)?,
            body: self::body(body)?,
            labels: super::labels(labels)?,
        })
    }
}

/// Where a ticket stands among others. Tickets nest one level deep: a ticket with a parent has no children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Family {
    pub number: TicketNumber,
    pub parent: Option<TicketNumber>,
    pub has_children: bool,
    pub closed: bool,
}

/// Refuses an edit of a ticket's title, text, parent, waits or labels. An operator may change only labels.
pub fn may_edit(caller: &Caller, worksite: &WorksiteKey, only_labels: bool) -> Result<(), Refusal> {
    check_worksite(caller, worksite)?;
    if !only_labels && !caller.runs_the_board() {
        return Err(Refusal::forbidden(
            "an Operator may change a ticket's labels only",
        ));
    }
    Ok(())
}

/// The parent a new ticket gets when it is filed under `named`. Under a ticket that has a parent itself it is placed
/// beside that ticket, so `grandparent` is the ticket `named.parent` points at.
pub fn parent_for_new(
    named: &Family,
    grandparent: Option<&Family>,
) -> Result<TicketNumber, Refusal> {
    let parent = match (named.parent, grandparent) {
        (None, _) => named,
        (Some(number), Some(above)) if above.number == number => above,
        (Some(_), _) => unreachable!("the store loads the parent that a ticket names"),
    };
    open_parent(parent)
}

/// Checks a move of `ticket` under `parent`.
pub fn check_new_parent(ticket: &Family, parent: &Family) -> Result<(), Refusal> {
    let (number, under) = (ticket.number, parent.number);
    if number == under {
        return Err(Refusal::invalid(format!(
            "ticket {number} cannot be under itself"
        )));
    }
    if let Some(above) = parent.parent {
        return Err(Refusal::invalid(format!(
            "ticket {under} is under {above}: a ticket under a parent has none under itself"
        )));
    }
    if ticket.has_children {
        return Err(Refusal::invalid(format!(
            "ticket {number} has tickets under it"
        )));
    }
    if !ticket.closed {
        open_parent(parent)?;
    }
    Ok(())
}

fn open_parent(parent: &Family) -> Result<TicketNumber, Refusal> {
    if parent.closed {
        return Err(Refusal::invalid(format!(
            "ticket {} is closed",
            parent.number
        )));
    }
    Ok(parent.number)
}

/// The whole set of tickets that `own` waits for, sorted and without repeats. Waiting is a note to the reader: no state
/// change depends on it, so a cycle does no harm.
pub fn waits_for(
    own: Option<TicketNumber>,
    wanted: &[TicketNumber],
    exists: impl Fn(TicketNumber) -> bool,
) -> Result<Vec<TicketNumber>, Refusal> {
    let numbers: BTreeSet<TicketNumber> = wanted.iter().copied().collect();
    for number in &numbers {
        if Some(*number) == own {
            return Err(Refusal::invalid(format!(
                "ticket {number} cannot wait for itself"
            )));
        }
        if !exists(*number) {
            return Err(Refusal::invalid(format!("there is no ticket {number}")));
        }
    }
    Ok(numbers.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn family(number: u32) -> Family {
        Family {
            number: TicketNumber(number),
            parent: None,
            has_children: false,
            closed: false,
        }
    }

    #[test]
    fn titles_and_bodies_are_trimmed_and_bounded() {
        let ticket = NewTicket::new("  Fix the lock ", "\n why \n", &["bug"]).expect("valid");
        assert_eq!(
            (ticket.title.as_str(), ticket.body.as_str()),
            ("Fix the lock", "why")
        );
        assert!(title(&"é".repeat(120)).is_ok());
        for bad in [
            "",
            "  ",
            "two\nlines",
            "two\u{2028}lines",
            "bell\u{7}",
            &"a".repeat(121),
        ] {
            assert!(title(bad).is_err(), "title={bad:?}");
        }
        assert!(body(&"é".repeat(8000)).is_ok());
        assert!(body(&"a".repeat(8001)).is_err());
        assert!(body(" \n ").is_err());
        assert!(body("lines\nare fine").is_ok());
    }

    #[test]
    fn a_ticket_filed_under_a_child_lands_beside_it() {
        let top = family(1);
        let child = Family {
            parent: Some(top.number),
            ..family(2)
        };
        assert_eq!(parent_for_new(&top, None), Ok(top.number));
        assert_eq!(parent_for_new(&child, Some(&top)), Ok(top.number));

        let closed = Family {
            closed: true,
            ..top
        };
        let refused = Err(Refusal::invalid("ticket #1 is closed"));
        assert_eq!(parent_for_new(&closed, None), refused);
        assert_eq!(parent_for_new(&child, Some(&closed)), refused);
        // A closed child does not matter: the new ticket goes under the open parent.
        let closed_child = Family {
            closed: true,
            ..child
        };
        assert_eq!(parent_for_new(&closed_child, Some(&top)), Ok(top.number));
    }

    #[test]
    fn a_new_parent_keeps_nesting_to_one_level() {
        let (one, two) = (family(1), family(2));
        assert_eq!(check_new_parent(&one, &two), Ok(()));
        assert!(check_new_parent(&one, &one).is_err());

        let nested = Family {
            parent: Some(TicketNumber(9)),
            ..two
        };
        assert!(check_new_parent(&one, &nested).is_err());
        let has_children = Family {
            has_children: true,
            ..one
        };
        assert!(check_new_parent(&has_children, &two).is_err());

        let closed = |f: Family| Family { closed: true, ..f };
        assert!(check_new_parent(&one, &closed(two)).is_err());
        assert_eq!(check_new_parent(&closed(one), &closed(two)), Ok(()));
    }

    #[test]
    fn waits_are_a_set_of_other_tickets_that_exist() {
        let numbers = |raw: &[u32]| raw.iter().copied().map(TicketNumber).collect::<Vec<_>>();
        let exists = |n: TicketNumber| n.0 <= 5;
        let own = Some(TicketNumber(1));
        assert_eq!(
            waits_for(own, &numbers(&[3, 2, 3]), exists),
            Ok(numbers(&[2, 3]))
        );
        assert_eq!(waits_for(own, &[], exists), Ok(vec![]));
        assert_eq!(
            waits_for(own, &numbers(&[1]), exists),
            Err(Refusal::invalid("ticket #1 cannot wait for itself"))
        );
        assert_eq!(
            waits_for(None, &numbers(&[6]), exists),
            Err(Refusal::invalid("there is no ticket #6"))
        );
    }
}
