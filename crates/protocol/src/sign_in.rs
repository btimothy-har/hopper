use crate::Person;
use hopper_domain::sign_in::SignInCode;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Who the credential sent with a request belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Me {
    pub person: Person,
}

/// A link that signs one browser in, once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkResponse {
    /// Starts with `/`, so the caller puts the address it reaches the server at in front.
    pub path: String,
}

/// A code that signs one browser in, once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeResponse {
    pub code: SignInCode,
}

/// Signs the browser in that sends it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignIn {
    /// As it was typed. The server reads it, so that a slip is answered in words for a person.
    pub code: String,
}

/// Without what was typed, so that no log or panic can show it.
impl fmt::Debug for SignIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SignIn(…)")
    }
}

/// Signs the browser in that a link opened, with what the link carries.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignInByLink {
    pub token: String,
}

/// Without the token, for the same reason.
impl fmt::Debug for SignInByLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SignInByLink(…)")
    }
}
