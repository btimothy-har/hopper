//! What Hopper does on the machine where the agents run: git working copies and the processes behind them.
//!
//! The server links this crate and calls it. It never opens the database and never depends on the store, so whatever
//! touches the machine stays behind one small boundary.

mod below;
pub mod git;
mod handover;
pub mod hold;
mod private;
mod random;
pub mod run;
pub mod service;
pub mod shell;
pub mod terminals;
#[cfg(test)]
mod test_folder;
pub mod unpack;
mod zones;

pub use private::PrivateFolder;
pub use random::{Random, SystemRandom};
pub use zones::SystemZones;
