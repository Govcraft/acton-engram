//! A memory for AI agents that forgets details piece by piece.
#![no_std]

extern crate alloc;

mod types;

pub use types::{
    Credit, Embedding, EmbeddingLength, ExperienceId, InvalidCredit, InvalidEmbedding,
    InvalidEmbeddingLength, InvalidExperienceId, InvalidMemoryText, InvalidProbability,
    InvalidStrength, InvalidTime, InvalidViscosity, MemoryText, PieceId, PieceNumber, Probability,
    RandomBytes, Strength, Time, TokenCount, Viscosity,
};
