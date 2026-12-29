//! Recorded conversations, replayed through different memories.
//!
//! A script has turned each conversation into numbers: which texts were stored
//! when, as embeddings and word numbers, and which stored details each message
//! needed. No text is involved. Every [`Version`] of memory sees the same steps
//! and reports which of the needed details it woke, and how much else.

mod choosing;
mod error;
mod graph;
mod keywords;
mod memories;
mod recording;
mod version;

pub use error::ReplayError;
pub use memories::{Reply, Waking, converse, play};
pub use recording::{BadRecording, Case, Piece, Recording, Step};
pub use version::{BadVersion, Kind, Version};
