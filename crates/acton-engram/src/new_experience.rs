use alloc::vec::Vec;
use core::fmt;

use crate::new_piece::NewPiece;
use crate::types::{ExperienceId, MemoryText, TokenCount};

/// Something worth remembering: a short gist, and the pieces that hold the
/// details.
///
/// Each piece must make sense beside the gist, because the others may be gone.
#[derive(Debug, Clone, PartialEq)]
pub struct NewExperience {
    gist: MemoryText,
    gist_tokens: TokenCount,
    pieces: Vec<NewPiece>,
    piece_count: u16,
    replaces: Option<ExperienceId>,
}

/// The error for an experience with no pieces, or too many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidExperience {
    /// There are no pieces.
    NoPieces,
    /// There are more pieces than can be numbered.
    TooManyPieces {
        /// How many there were.
        count: usize,
    },
}

impl fmt::Display for InvalidExperience {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPieces => f.write_str(
                "experience has no pieces, so it would be gone at once; give it at least one",
            ),
            Self::TooManyPieces { count } => write!(
                f,
                "experience has {count} pieces; it can have at most {}, so split it into several experiences",
                u16::MAX
            ),
        }
    }
}

impl core::error::Error for InvalidExperience {}

impl NewExperience {
    /// Describes an experience. `gist_tokens` is what the gist costs.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidExperience`] if there are no pieces, or more than
    /// 65,535.
    pub fn new(
        gist: MemoryText,
        gist_tokens: TokenCount,
        pieces: Vec<NewPiece>,
    ) -> Result<Self, InvalidExperience> {
        let count = pieces.len();
        if count == 0 {
            return Err(InvalidExperience::NoPieces);
        }
        let piece_count =
            u16::try_from(count).map_err(|_| InvalidExperience::TooManyPieces { count })?;
        Ok(Self {
            gist,
            gist_tokens,
            pieces,
            piece_count,
            replaces: None,
        })
    }

    /// Names an older experience that this one replaces. The older one is
    /// removed when this one forms.
    #[must_use]
    pub fn replacing(mut self, old: ExperienceId) -> Self {
        self.replaces = Some(old);
        self
    }

    /// Returns the gist.
    #[must_use]
    pub const fn gist(&self) -> &MemoryText {
        &self.gist
    }

    /// Returns what the gist costs.
    #[must_use]
    pub const fn gist_tokens(&self) -> TokenCount {
        self.gist_tokens
    }

    /// Returns the pieces, in order.
    #[must_use]
    pub const fn pieces(&self) -> &[NewPiece] {
        self.pieces.as_slice()
    }

    /// Returns how many pieces there are.
    #[must_use]
    pub const fn piece_count(&self) -> u16 {
        self.piece_count
    }

    /// Returns the older experience that this one replaces, if any.
    #[must_use]
    pub const fn replaces(&self) -> Option<&ExperienceId> {
        self.replaces.as_ref()
    }

    pub(crate) fn into_parts(self) -> (MemoryText, TokenCount, Vec<NewPiece>) {
        (self.gist, self.gist_tokens, self.pieces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Embedding, Viscosity};
    use alloc::boxed::Box;
    use alloc::vec;

    #[test]
    fn experience_needs_from_one_to_65535_pieces() -> Result<(), Box<dyn core::error::Error>> {
        let gist = MemoryText::new("Dinner with Ana")?;
        let piece = NewPiece::new(
            MemoryText::new("Ana is allergic to peanuts")?,
            Embedding::new(vec![1.0])?,
            TokenCount::new(6),
            Viscosity::NORMAL,
        );
        let make = |count| {
            NewExperience::new(gist.clone(), TokenCount::new(4), vec![piece.clone(); count])
        };

        assert_eq!(make(0), Err(InvalidExperience::NoPieces));
        assert_eq!(
            make(65_536),
            Err(InvalidExperience::TooManyPieces { count: 65_536 })
        );
        assert_eq!(make(65_535)?.piece_count(), u16::MAX);
        Ok(())
    }
}
