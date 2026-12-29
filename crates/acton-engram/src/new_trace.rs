use alloc::vec::Vec;

use crate::new_detail::NewDetail;
use crate::types::{Embedding, MemoryText, Probability, Time, TokenCount, Viscosity};

/// One phrase-sized part of a [`NewEngram`](crate::NewEngram): what it says,
/// and what can trigger it.
///
/// A trace fades as a whole. Keep an exact detail, such as a name, date or
/// dose, inside a single trace, so that it is either exact or missing.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTrace {
    text: MemoryText,
    cue: Embedding,
    situations: Vec<(Embedding, Probability)>,
    tokens: TokenCount,
    viscosity: Viscosity,
}

impl NewTrace {
    /// Describes a trace. `cue` is usually the embedding of the text itself.
    #[must_use]
    pub const fn new(
        text: MemoryText,
        cue: Embedding,
        tokens: TokenCount,
        viscosity: Viscosity,
    ) -> Self {
        Self {
            text,
            cue,
            situations: Vec::new(),
            tokens,
            viscosity,
        }
    }

    /// Associates the trace with a situation in which it matters.
    ///
    /// Use it for a situation that doesn't sound like the trace, such as
    /// "booking a restaurant" for a peanut allergy. `weight` is the chance that
    /// the trace is needed when that situation comes up. The same situation
    /// again changes its weight, and a weight of 0 removes it.
    ///
    /// [`Memory::weigh_situation`](crate::Memory::weigh_situation) does this later, once the
    /// trace is in a memory.
    #[must_use]
    pub fn also_woken_by(mut self, situation: Embedding, weight: Probability) -> Self {
        self.situations.retain(|(known, _)| *known != situation);
        if weight > Probability::ZERO {
            self.situations.push((situation, weight));
        }
        self
    }

    /// Turns the trace into a detail that stops being true at `ends_at`, in
    /// real time. It falls silent at that moment, however strong it is, and
    /// credit can't extend it.
    ///
    /// The result is a [`NewDetail`], so a gist can't have an end date.
    #[must_use]
    pub const fn until(self, ends_at: Time) -> NewDetail {
        NewDetail::ending(self, ends_at)
    }

    /// Returns the text.
    #[must_use]
    pub const fn text(&self) -> &MemoryText {
        &self.text
    }

    /// Returns the cue that stands for what the trace says.
    #[must_use]
    pub const fn cue(&self) -> &Embedding {
        &self.cue
    }

    /// Lists the situations in which the trace matters, and their weights.
    #[must_use]
    pub const fn situations(&self) -> &[(Embedding, Probability)] {
        self.situations.as_slice()
    }

    /// Returns what the text costs.
    #[must_use]
    pub const fn tokens(&self) -> TokenCount {
        self.tokens
    }

    /// Returns how slowly the trace fades.
    #[must_use]
    pub const fn viscosity(&self) -> Viscosity {
        self.viscosity
    }

    /// Returns the parts that a memory keeps with the trace. It keeps the
    /// situations by themselves.
    pub(crate) fn into_parts(self) -> (MemoryText, Embedding, TokenCount, Viscosity) {
        (self.text, self.cue, self.tokens, self.viscosity)
    }
}
