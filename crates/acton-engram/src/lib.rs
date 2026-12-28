//! A memory for AI agents that forgets details piece by piece.
//!
//! An experience is stored as a short gist and several phrase-sized pieces.
//! Each piece fades by itself, so an old memory costs fewer tokens before it
//! disappears. The idea is that a model can rebuild what matters from the gist
//! and the pieces left. This crate holds the memory. It doesn't call a model,
//! and whether models rebuild well from pieces hasn't been measured yet.
//!
//! # Nothing is hidden
//!
//! The crate has no clock, randomness, files or network, and it builds without
//! the standard library. Time, random bytes, embeddings and token counts are
//! all passed in. The same calls always give the same memory, so a simulation
//! can play months in moments and repeat them exactly.
//!
//! # Example
//!
//! ```
//! use core::time::Duration;
//! use acton_engram::{
//!     Credit, Embedding, EmbeddingLength, Engram, FadeSettings, MatchSettings, MemoryText,
//!     NewExperience, NewPiece, Probability, RandomBytes, Rules, Strength, Time, TokenCount,
//!     Viscosity,
//! };
//!
//! # fn main() -> Result<(), Box<dyn core::error::Error>> {
//! let mut memory = Engram::new(Rules::new(
//!     FadeSettings {
//!         fade_time: Duration::from_secs(5 * 24 * 60 * 60),
//!         floor: Strength::new(0.05)?,
//!         boost: Strength::new(0.5)?,
//!         ceiling: Strength::new(1.5)?,
//!     },
//!     MatchSettings {
//!         slope: 12.0,
//!         middle: 0.7,
//!         least_probability: Probability::new(0.1)?,
//!         embedding_length: EmbeddingLength::new(2)?,
//!     },
//! )?);
//!
//! // The caller supplies the time, the random bytes and the embeddings.
//! let monday = Time::from_unix_millis(1_798_761_600_000)?;
//! let allergy = NewPiece::new(
//!     MemoryText::new("Ana is allergic to peanuts")?,
//!     Embedding::new(vec![0.9, 0.1])?,
//!     TokenCount::new(6),
//!     Viscosity::new(16.0)?, // costly to forget, so it fades slowly
//! );
//! let weather = NewPiece::new(
//!     MemoryText::new("it rained all evening")?,
//!     Embedding::new(vec![0.8, 0.2])?,
//!     TokenCount::new(5),
//!     Viscosity::NORMAL,
//! );
//! let gist = MemoryText::new("Dinner with Ana")?;
//! let dinner = NewExperience::new(gist, TokenCount::new(4), vec![allergy, weather])?;
//! memory.remember(monday, RandomBytes::new([7; 10]), dinner)?;
//!
//! // A month later the weather is gone, and the allergy isn't.
//! let later = monday.after(Duration::from_secs(30 * 24 * 60 * 60));
//! let cue = Embedding::new(vec![1.0, 0.0])?;
//! let found = memory.recall(later, &cue, TokenCount::new(100))?;
//! assert_eq!(found[0].pieces.len(), 1);
//! assert_eq!(found[0].pieces[0].text.as_str(), "Ana is allergic to peanuts");
//! assert_eq!((found[0].faded, found[0].tokens), (1, TokenCount::new(10)));
//!
//! // What helped lasts longer, in proportion to how likely it was to be needed.
//! let credit: Vec<_> = found
//!     .iter()
//!     .flat_map(|experience| &experience.pieces)
//!     .map(|piece| (piece.id.clone(), Credit::from(piece.probability)))
//!     .collect();
//! memory.reinforce(later, &credit)?;
//! # Ok(())
//! # }
//! ```
#![no_std]

extern crate alloc;

mod change;
mod engram;
mod error;
mod experience;
mod fade_reason;
mod fading;
mod matching;
mod new_experience;
mod new_piece;
mod piece;
mod recalled;
mod rules;
mod selection;
mod types;

pub use change::Change;
pub use engram::Engram;
pub use error::EngramError;
pub use fade_reason::FadeReason;
pub use new_experience::{InvalidExperience, NewExperience};
pub use new_piece::NewPiece;
pub use recalled::{Recalled, RecalledPiece};
pub use rules::{FadeSettings, InvalidRules, MatchSettings, Rules};
pub use types::{
    Credit, Embedding, EmbeddingLength, ExperienceId, InvalidCredit, InvalidEmbedding,
    InvalidEmbeddingLength, InvalidExperienceId, InvalidMemoryText, InvalidProbability,
    InvalidStrength, InvalidTime, InvalidViscosity, MemoryText, PieceId, PieceNumber, Probability,
    RandomBytes, Strength, Time, TokenCount, Viscosity,
};
