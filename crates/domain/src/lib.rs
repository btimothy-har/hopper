//! Hopper's rules, and nothing else.
//!
//! Everything here is a pure function of what it is given. The caller reads the clock, mints the random bits, loads
//! the facts and writes the result. That is what lets the same rule serve SQLite today and a remote store later, and
//! what lets every rule be tested without a server.

pub mod asked;
pub mod attachments;
pub mod blueprints;
pub mod channel_summaries;
pub mod comeback;
pub mod conversations;
pub mod deliveries;
pub mod fleet;
pub mod hiding;
mod id;
pub mod leftovers;
pub mod outbox;
mod people;
pub mod recap;
mod refusal;
pub mod reminders;
pub mod routines;
pub mod scratchpad;
pub mod sign_in;
pub mod summaries;
mod text;
pub mod tickets;
pub mod walkthroughs;
pub mod worksite;

pub use id::{AgentId, AttachmentId, FloorId, JobId, SessionId, TokenId};
pub use people::{Actor, Caller, Holder};
pub use refusal::{Refusal, RefusalKind};
pub use text::{last_words, printable_line};
pub use worksite::{WorksiteKey, check_active};
