use alloc::vec::Vec;

use crate::types::{ExperienceId, MemoryText, PieceId, Probability, Strength, Time, TokenCount};

/// What a memory still holds about one experience, as far as the budget
/// allowed.
///
/// Show the model the gist, the pieces, how long ago the experience formed and
/// how many pieces have faded. Tell it that a missing detail is an answer in
/// itself, and never save what it rebuilds as the memory.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Recalled {
    /// The experience.
    pub id: ExperienceId,
    /// When it formed.
    pub formed_at: Time,
    /// What it was about.
    pub gist: MemoryText,
    /// The recalled details, in their original order. There is at least one.
    pub pieces: Vec<RecalledPiece>,
    /// How many of its pieces are gone for good.
    pub faded: u16,
    /// How many of its pieces are alive but weren't recalled, because they
    /// were unlikely to be needed or didn't fit the budget.
    pub left_out: u16,
    /// What the gist and the recalled pieces cost together.
    pub tokens: TokenCount,
}

/// One recalled detail.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RecalledPiece {
    /// The piece, to give credit to if it helps.
    pub id: PieceId,
    /// The detail.
    pub text: MemoryText,
    /// How likely the detail is to be needed.
    pub probability: Probability,
    /// How strong the piece is now. It didn't affect whether the piece was
    /// recalled.
    pub strength: Strength,
}
