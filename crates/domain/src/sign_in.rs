//! The code that signs a browser in when a link cannot reach it. It is short enough to type, so what keeps it from being
//! guessed is that few tries end it.

use crate::Refusal;
use std::fmt;

/// How long a code works.
pub const CODE_LIFE: i64 = 5 * 60 * 1000;
/// The wrong try that ends a code, whoever made the ones before it.
const LAST_WRONG_TRY: u32 = 5;
const DIGITS: usize = 6;

/// Six digits that sign one browser in, once.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "String", into = "String")
)]
pub struct SignInCode(String);

impl SignInCode {
    /// Makes a code from 64 random bits that the caller drew. So many more bits than digits leave every code as likely
    /// as any other.
    pub fn mint(random: u64) -> Self {
        Self(format!("{:06}", random % 1_000_000))
    }

    /// Reads what somebody typed or pasted. Spaces and hyphens between the digits do not count.
    pub fn parse(typed: &str) -> Result<Self, Refusal> {
        let digits: String = typed
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect();
        if digits.len() == DIGITS && digits.bytes().all(|b| b.is_ascii_digit()) {
            Ok(Self(digits))
        } else {
            Err(Refusal::invalid(
                "a code is six digits: run `hopper code` on the machine for one",
            ))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Without the digits, so that no log or panic can show them.
impl fmt::Debug for SignInCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SignInCode(…)")
    }
}

impl TryFrom<String> for SignInCode {
    type Error = Refusal;

    fn try_from(raw: String) -> Result<Self, Refusal> {
        Self::parse(&raw)
    }
}

impl From<SignInCode> for String {
    fn from(code: SignInCode) -> String {
        code.0
    }
}

/// What a wrong try does to the open code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterWrongTry {
    /// It stays open, with this many wrong tries.
    Open(u32),
    Ended,
}

pub fn after_wrong_try(before: u32) -> AfterWrongTry {
    match before.saturating_add(1) {
        LAST_WRONG_TRY.. => AfterWrongTry::Ended,
        wrong => AfterWrongTry::Open(wrong),
    }
}

/// The one answer to every code that does not work, so that a try does not say whether a code is open.
pub fn code_does_not_work() -> Refusal {
    Refusal::forbidden(
        "that code is wrong, used or too old: run `hopper code` on the machine for a new one",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minted_code_has_six_digits_and_keeps_leading_zeroes() {
        for (random, code) in [
            (0, "000000"),
            (42, "000042"),
            (7_123_456, "123456"),
            (u64::MAX, "551615"),
        ] {
            assert_eq!(SignInCode::mint(random).as_str(), code);
        }
    }

    #[test]
    fn a_code_is_read_however_it_was_grouped() {
        for typed in ["012345", " 012345\n", "012 345", "012-345", "0 1 2 3 4 5"] {
            let code = SignInCode::parse(typed).expect(typed);
            assert_eq!(code.as_str(), "012345", "{typed:?}");
        }
    }

    #[test]
    fn anything_but_six_digits_is_refused_without_repeating_it() {
        let refusal = SignInCode::parse("").expect_err("nothing");
        assert!(refusal.message.contains("six digits"));
        for typed in ["01234", "0123456", "01234a", "+12345", "0123.5", "٠١٢٣٤٥"] {
            assert_eq!(SignInCode::parse(typed), Err(refusal.clone()), "{typed:?}");
        }
    }

    #[test]
    fn the_fifth_wrong_try_ends_a_code() {
        let after = [0, 1, 2, 3, 4, u32::MAX].map(after_wrong_try);
        use AfterWrongTry::{Ended, Open};
        assert_eq!(after, [Open(1), Open(2), Open(3), Open(4), Ended, Ended]);
    }

    #[test]
    fn a_code_is_not_shown_by_accident() {
        let shown = format!("{:?}", SignInCode::mint(123_456));
        assert!(!shown.contains(|c: char| c.is_ascii_digit()), "{shown}");
    }
}
