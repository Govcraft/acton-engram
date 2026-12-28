use core::fmt;

use super::{ExperienceId, PieceNumber};

/// Names one piece: its experience, and its place in that experience.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PieceId {
    experience: ExperienceId,
    number: PieceNumber,
}

impl PieceId {
    /// Names the piece at `number` in `experience`.
    #[must_use]
    pub const fn new(experience: ExperienceId, number: PieceNumber) -> Self {
        Self { experience, number }
    }

    /// Returns the experience that the piece belongs to.
    #[must_use]
    pub const fn experience(&self) -> &ExperienceId {
        &self.experience
    }

    /// Returns the piece's place in its experience.
    #[must_use]
    pub const fn number(&self) -> PieceNumber {
        self.number
    }
}

impl fmt::Display for PieceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.experience, self.number)
    }
}
