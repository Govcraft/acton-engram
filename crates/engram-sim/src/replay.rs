//! Real histories, replayed through the memory.
//!
//! The other simulations make their conversations up. Here a script has turned
//! real ones into [`History`] values: what was typed when, as embeddings, and
//! which earlier details each message typed again. No text is involved.

mod history;
mod play;

pub use history::{BadHistory, DIMENSIONS, Detail, History, Message, read};
pub use play::{Outcome, Setting, play};
