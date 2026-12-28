//! An actor that owns one [`acton_engram::Memory`].
//!
//! mods below
mod actor;
mod command;
mod digest;
mod error;
mod home;
mod journal;
mod keeper;
mod messages;
mod replies;
mod senses;
mod state;
mod tickets;
mod types;

use std::path::Path;

use acton_engram::Memory;

pub use actor::MemoryActor;
pub use error::{JournalError, Refused};
pub use home::{Home, Settings};
pub use messages::{Advance, AlreadyAlongside, Forget, Form, Settle, Wake};
pub use replies::{Awake, AwakeEngram, AwakeTrace, Changes, Formed, Settlement};
pub use senses::{ComputerClock, ComputerRandomness, NoRandomness, Randomness, WallClock};
pub use types::{InvalidTicket, Ticket};

/// Rebuilds a memory from a journal, by calling `acton-engram` directly with
/// everything that was recorded.
///
/// It only reads, so it also works on a copy, or while an actor has the journal
/// open.
///
/// # Errors
///
/// Returns [`JournalError`] if the file can't be read, or if the results aren't
/// the ones that were recorded.
pub fn replay(path: impl AsRef<Path>) -> Result<Memory, JournalError> {
    journal::rebuild(path.as_ref()).map(|rebuilt| rebuilt.state.into_memory())
}
