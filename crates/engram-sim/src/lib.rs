//! Seeded simulations that check the `acton-engram` memory.
//!
//! A [`Script`] plays months of messages to a memory in moments. The clock is
//! simulated, activity is counted in tokens of made-up messages, and every
//! choice comes from a seeded generator, so a run can be repeated exactly from
//! its seed. [`check_seed`] plays one seed several ways and compares the results
//! with each other, and with [`shadow`], a second model of waking and fading
//! that shares no code with the memory.
//!
//! No model or embedding service is involved. The simulations check that the
//! memory follows its rules, not that it helps anyone answer questions.

mod check;
mod error;
mod failure;
mod fingerprint;
mod run;
mod script;
mod seen;
pub mod shadow;
mod tally;
mod world;

pub use check::check_seed;
pub use error::SimError;
pub use failure::Failure;
pub use fingerprint::Fingerprint;
pub use run::{Action, Judged, Run, Step, play};
pub use script::Script;
pub use seen::{Seen, SeenEngram, SeenTrace};
pub use tally::Tally;
