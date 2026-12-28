use crate::types::{Embedding, MemoryText, Time, TokenCount, Viscosity};

/// One phrase-sized detail of a [`NewExperience`](crate::NewExperience).
///
/// A piece fades as a whole. Keep an exact detail, such as a name, date or
/// dose, inside a single piece, so that it is either exact or missing.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPiece {
    text: MemoryText,
    embedding: Embedding,
    tokens: TokenCount,
    viscosity: Viscosity,
    ends_at: Option<Time>,
}

impl NewPiece {
    /// Describes a piece that fades only when its strength runs out.
    #[must_use]
    pub const fn new(
        text: MemoryText,
        embedding: Embedding,
        tokens: TokenCount,
        viscosity: Viscosity,
    ) -> Self {
        Self {
            text,
            embedding,
            tokens,
            viscosity,
            ends_at: None,
        }
    }

    /// Sets when the piece stops being true, in real time. It is gone from
    /// that moment, however strong it is, and credit can't extend it.
    #[must_use]
    pub const fn ending_at(mut self, ends_at: Time) -> Self {
        self.ends_at = Some(ends_at);
        self
    }

    /// Returns the text.
    #[must_use]
    pub const fn text(&self) -> &MemoryText {
        &self.text
    }

    /// Returns what the text means.
    #[must_use]
    pub const fn embedding(&self) -> &Embedding {
        &self.embedding
    }

    /// Returns what the text costs.
    #[must_use]
    pub const fn tokens(&self) -> TokenCount {
        self.tokens
    }

    /// Returns how slowly the piece fades.
    #[must_use]
    pub const fn viscosity(&self) -> Viscosity {
        self.viscosity
    }

    /// Returns when the piece stops being true, if that is known.
    #[must_use]
    pub const fn ends_at(&self) -> Option<Time> {
        self.ends_at
    }
}
