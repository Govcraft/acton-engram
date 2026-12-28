//! A memory for AI agents that forgets details piece by piece.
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
