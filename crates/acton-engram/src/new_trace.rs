use crate::cues::Cues;
use crate::new_detail::NewDetail;
use crate::types::{Embedding, MemoryText, Time, TokenCount, Viscosity};

/// One phrase-sized part of a [`NewEngram`](crate::NewEngram): what it says,
/// and what can trigger it.
///
/// A trace fades as a whole. Keep an exact detail, such as a name, date or
/// dose, inside a single trace, so that it is either exact or missing.
#[derive(Debug, Clone, PartialEq)]
pub struct NewTrace {
    text: MemoryText,
    cues: Cues,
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
            cues: Cues::new(cue),
            tokens,
            viscosity,
        }
    }

    /// Adds another cue that can trigger the trace.
    ///
    /// Use it for a situation in which the trace will matter but that doesn't
    /// sound like it, such as "booking a restaurant" for a peanut allergy.
    #[must_use]
    pub fn also_woken_by(mut self, cue: Embedding) -> Self {
        self.cues.add(cue);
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

    /// Lists the cues that can trigger the trace. There is at least one.
    pub fn cues(&self) -> impl Iterator<Item = &Embedding> {
        self.cues.iter()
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

    pub(crate) fn into_parts(self) -> (MemoryText, Cues, TokenCount, Viscosity) {
        (self.text, self.cues, self.tokens, self.viscosity)
    }
}
