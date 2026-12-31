//! Engrams for AI agents.
//!
//! An engram is a remembered pattern of associations, dormant until something
//! triggers it back into existence. That pattern is what this crate is made of:
//!
//! - An **engram** is a gist and its details. Each of those is a **trace**: a
//!   short text, what it costs, and the cues that can trigger it. Those are what
//!   it says, and weighted situations in which it matters. Every trace in an
//!   engram is associated with every other.
//! - A [`Memory`] holds engrams that are **dormant**. Their text can't be read.
//! - [`Memory::wake`] takes a cue. The traces that match it wake, and waking
//!   **spreads** along associations to traces that don't sound like the cue at
//!   all. What fits the token budget comes back as [`Woken`].
//! - [`Memory::settle`] uses the [`Woken`] up. The traces that helped grow
//!   stronger and **learn** the cue, so that they wake more easily for anything
//!   like it. Traces that helped together become **associated**, also across
//!   engrams.
//! - Traces and associations **fade** with disuse, each by itself. A detail that
//!   fades falls **silent**: its words are gone for good, but its cues can still
//!   wake the rest of the engram.
//!
//! An old memory therefore costs fewer tokens before it disappears. The idea is
//! that a model can rebuild what matters from the gist and the details left.
//! This crate doesn't call a model. [What the tests with one
//! show](https://github.com/Govcraft/acton-engram#what-the-tests-show) is mixed:
//! the main point survives more often than in a memory that forgets whole
//! messages, and lost details often come back wrong.
//!
//! # What the compiler enforces
//!
//! - An engram has a gist and at least one detail, so there is always something
//!   to associate. A gist always has words.
//! - Only waking shows text, and a memory has no other way to read it.
//! - Only a trace that woke can earn credit, and what woke can be settled at
//!   most once, because [`Woken`] can't be made, copied or used again.
//! - A memory has one owner. It can move between threads but can't be copied,
//!   and nothing that it returns borrows from it.
//!
//! The crate checks the rest as it runs and returns errors that say what to do:
//! clocks that go back, embeddings of the wrong length, and settling in the
//! wrong memory. It can't tell whether a detail is true.
//!
//! # Nothing is hidden
//!
//! The crate has no clock, randomness, files or network, and it builds without
//! the standard library. Time, activity, random bytes, embeddings and token
//! counts are all passed in. The same calls always give the same memory, so a
//! simulation can play months in moments and repeat them exactly.
//!
//! # Saving
//!
//! [`Memory::save`] copies a whole memory into bytes, and [`Memory::load`] makes
//! it again. The caller decides where the bytes are kept. They hold the words of
//! every trace that has them, so read [`SavedMemory`] before you store them.
//! [`Memory::save_with`] and [`Memory::load_with`] do the same while something
//! is awake.
//!
//! # Two clocks
//!
//! Memories fade with [`Activity`], a running total that the caller keeps, so
//! an idle project doesn't lose them. IDs and end dates go by real [`Time`].
//! Every call takes both, as [`Now`].
//!
//! # Example
//!
//! Nothing about booking a table sounds like an allergy. The allergy still comes
//! back, because it was learned at a dinner.
//!
//! ```
//! use core::time::Duration;
//! use acton_engram::{
//!     Activity, CreditTotal, Curve, Embedding, EmbeddingLength, FadeSettings, Hops, Memory,
//!     MemoryId, MemoryText, NewEngram, NewTrace, Now, Probability, RandomBytes, Matching, Rivals, Rules, Strength,
//!     Time, TokenCount, Viscosity, WakeSettings,
//! };
//!
//! # fn main() -> Result<(), Box<dyn core::error::Error>> {
//! let traces = FadeSettings {
//!     fade_activity: Activity::new(30.0)?, // counted in messages here
//!     curve: Curve::EXPONENTIAL,
//!     formed: Strength::ONE,
//!     floor: Strength::new(0.05)?,
//!     boost: Strength::new(0.5)?,
//!     boost_halves_at: CreditTotal::new(5.0)?,
//!     ceiling: Strength::new(1.5)?,
//! };
//! let associations = FadeSettings {
//!     formed: Strength::new(0.5)?,
//!     ceiling: Strength::ONE,
//!     ..traces.clone()
//! };
//! let matching = Matching {
//!     slope: 12.0,
//!     middle: 0.7,
//!     rivals: Rivals::NONE,
//! };
//! let waking = WakeSettings {
//!     traces: matching,
//!     situations: matching,
//!     learned_from_use: Probability::new(0.5)?,
//!     hops: Hops::new(1)?,
//!     passed_on: Probability::new(1.0)?,
//!     ease: 0.0,
//!     thrift: 1.0,
//!     least_probability: Probability::new(0.1)?,
//!     missed_chance: Activity::NONE,
//!     embedding_length: EmbeddingLength::new(2)?,
//! };
//! let rules = Rules::new(traces, associations, waking)?;
//!
//! // The caller supplies the clocks, the random bytes and the embeddings.
//! let monday = Now::new(Time::from_unix_millis(1_798_761_600_000)?, Activity::NONE);
//! let id = MemoryId::new(monday.time, RandomBytes::new([1; 10]))?;
//! let mut memory = Memory::new(id, rules);
//!
//! let dinner = NewTrace::new(
//!     MemoryText::new("Dinner at the Thai place on 5th")?,
//!     Embedding::new(vec![1.0, 0.1])?, // near everything about restaurants
//!     TokenCount::new(9),
//!     Viscosity::new(4.0)?,
//! );
//! let allergy = NewTrace::new(
//!     MemoryText::new("Ana is allergic to peanuts")?,
//!     Embedding::new(vec![0.1, 1.0])?, // near everything about health
//!     TokenCount::new(6),
//!     Viscosity::new(16.0)?, // costly to forget, so it fades slowly
//! );
//! let weather = NewTrace::new(
//!     MemoryText::new("it rained all evening")?,
//!     Embedding::new(vec![0.7, 0.7])?,
//!     TokenCount::new(5),
//!     Viscosity::NORMAL,
//! );
//! let pattern = NewEngram::new(dinner, allergy).with(weather)?;
//! memory.form(monday, RandomBytes::new([7; 10]), pattern)?;
//!
//! // A month and 100 messages later, someone wants to book a table.
//! let month = Duration::from_secs(30 * 24 * 60 * 60);
//! let later = Now::new(monday.time.after(month), Activity::new(100.0)?);
//! let booking = Embedding::new(vec![1.0, 0.0])?;
//! let woken = memory.wake(later, &booking, TokenCount::new(100))?;
//! let [dinner] = woken.engrams() else {
//!     return Err("expected the dinner to wake".into());
//! };
//! let gist = dinner.gist.as_ref().ok_or("expected the gist to wake")?;
//! assert_eq!(gist.text().as_str(), "Dinner at the Thai place on 5th");
//! assert_eq!(dinner.details[0].text().as_str(), "Ana is allergic to peanuts");
//! assert_eq!(dinner.silent, 1); // the weather
//!
//! // Settling makes what woke last longer, each trace in proportion to how
//! // likely it was to be needed, unless a verdict says more.
//! let settled = memory.settle(later, woken)?;
//! assert_eq!(settled.used().count(), 2);
//! # Ok(())
//! # }
//! ```
#![no_std]

extern crate alloc;

mod associations;
mod change;
mod cues;
mod engram;
mod error;
mod fade_reason;
mod fading;
#[cfg(doctest)]
mod guarantees;
mod keyword;
mod matching;
mod memory;
mod new_detail;
mod new_engram;
mod new_trace;
mod now;
mod rules;
mod saving;
mod selection;
mod settled;
mod situations;
mod spreading;
mod store;
mod types;
mod unsettled;
mod verdict;
mod vitality;
mod vocabulary;
mod waking;
mod woken;

pub use change::Change;
pub use error::MemoryError;
pub use fade_reason::FadeReason;
pub use keyword::Keyword;
pub use memory::Memory;
pub use new_detail::NewDetail;
pub use new_engram::{NewEngram, TooManyDetails};
pub use new_trace::NewTrace;
pub use now::Now;
pub use rules::{
    FadeSettings, InvalidFading, InvalidMatching, InvalidRules, Matching, Rivals, Rules,
    WakeSettings,
};
pub use saving::{InvalidSave, SavedMemory};
pub use settled::Settled;
pub use types::{
    Activity, Credit, CreditTotal, Curve, Embedding, EmbeddingLength, EngramId, Hops,
    InvalidActivity, InvalidCredit, InvalidCreditTotal, InvalidCurve, InvalidEmbedding,
    InvalidEmbeddingLength, InvalidHops, InvalidId, InvalidMemoryText, InvalidMissedChance,
    InvalidProbability, InvalidStrength, InvalidTime, InvalidViscosity, MemoryId, MemoryText,
    MissedChance, Probability, RandomBytes, Strength, Time, TokenCount, TraceId, TraceNumber,
    Viscosity,
};
pub use unsettled::Unsettled;
pub use verdict::Verdict;
pub use vocabulary::{InvalidVocabulary, Vocabulary};
pub use woken::{Woken, WokenEngram, WokenTrace};
