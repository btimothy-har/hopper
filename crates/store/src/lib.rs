//! Everything Hopper remembers, in one SQLite file. Only the bytes of the files that come with posts are beside it.
//!
//! Each public write is one transaction: load the facts, ask `hopper-domain`, write what it answers, and record the
//! change. A write that is refused or fails leaves nothing behind. The clock is an argument everywhere.

mod agents;
mod asked;
mod attachments;
mod backup;
mod blueprints;
mod changes;
mod channel_summaries;
mod comebacks;
mod conversations;
mod deliveries;
mod fleet;
mod history;
mod leftovers;
mod migrate;
mod moving;
mod news;
mod outbox;
mod people;
mod routines;
mod scratchpad;
mod sessions;
mod stored;
mod summaries;
mod tickets;
mod tokens;
mod walkthroughs;
mod worksites;

pub use agents::{AgentRecord, CopyRecord, Run};
pub use asked::Asked;
pub use backup::{Restored, restore};
pub use blueprints::{DueCheck, HandedIn, Told};
pub use changes::Changes;
pub use channel_summaries::{DueSummary, Summing};
pub use deliveries::{Ended, Handed, Next};
pub use history::{PastForeman, PastJob, Work, WorkedOn};
pub use leftovers::Leftover;
pub use moving::{Contents, Head, MAX_MOVED, Unpacked};
pub use outbox::{BroughtText, DueText, NewText, NewVersion, OutboxFilter, ToSend};
pub use routines::{DueRoutine, SetRoutine};
pub use scratchpad::{EntrySearch, WriteEntry};
pub use sessions::Talk;
pub use summaries::{DueFold, Reading, Summary};
pub use tickets::{Assigned, TicketFilter};
pub use tokens::{BROWSER_LIFE, Credential, LINK_LIFE, NewToken, TokenKind, call_key};
pub use walkthroughs::{Brought, NewWalkthrough, WalkthroughFilter};
pub use worksites::{NewFolder, taken_by};

use hopper_domain::Refusal;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// The rules said no. The message is for whoever asked.
    Refused(Refusal),
    /// The store itself failed. The message is for the log and never for a client.
    Broken(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.fmt(f),
            Self::Broken(message) => write!(f, "the store failed: {message}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<Refusal> for StoreError {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Broken(error.to_string())
    }
}

type Result<T> = std::result::Result<T, StoreError>;

/// Something in the file that this version could not have written.
fn unreadable(what: &str) -> StoreError {
    StoreError::Broken(format!("the store holds {what} this version cannot read"))
}

type Listener = Arc<dyn Fn() + Send + Sync>;

pub struct Store {
    path: PathBuf,
    connection: Mutex<Connection>,
    listener: Mutex<Option<Listener>>,
}

impl Store {
    /// Opens the store, makes it if there is none, and brings it up to this version. The file is readable only by its
    /// owner.
    pub fn open(path: &Path) -> Result<Self> {
        let mut connection = migrate::connect(path)?;
        migrate::migrate(&mut connection)?;
        Ok(Self::of(path.to_owned(), connection))
    }

    fn of(path: PathBuf, connection: Connection) -> Self {
        Self {
            path,
            connection: Mutex::new(connection),
            listener: Mutex::new(None),
        }
    }

    /// Calls `listener` after each write that changed something others may be showing.
    pub fn on_change(&self, listener: impl Fn() + Send + Sync + 'static) {
        *lock(&self.listener) = Some(Arc::new(listener));
    }

    fn read<T>(&self, work: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        work(&lock(&self.connection))
    }

    fn write<T>(&self, work: impl FnOnce(&Transaction<'_>) -> Result<T>) -> Result<T> {
        let (value, changed) = {
            let mut connection = lock(&self.connection);
            let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let newest = changes::newest(&tx)?;
            let value = work(&tx)?;
            let changed = changes::newest(&tx)? != newest;
            tx.commit()?;
            (value, changed)
        };
        // Outside the lock, so that a listener may read.
        if changed {
            let listener = lock(&self.listener).clone();
            if let Some(listener) = listener {
                listener();
            }
        }
        Ok(value)
    }
}

/// A panic while holding the lock rolled its transaction back, so what the next caller finds is whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
