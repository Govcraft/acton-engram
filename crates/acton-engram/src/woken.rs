use alloc::vec::Vec;

use crate::types::{
    EngramId, MemoryId, MemoryText, Probability, Strength, Time, TokenCount, TraceId,
};
use crate::verdict::Verdict;

/// The part of a memory that a cue triggered back into existence.
///
/// This is the only way to see what a memory holds. It is also the only way to
/// strengthen a trace: judge the traces here, then pass the whole value to
/// [`Memory::settle`](crate::Memory::settle). It can't be copied and settling
/// uses it up, so nothing is credited twice.
///
/// Dropping it instead leaves the memory as it was.
#[derive(Debug, PartialEq)]
#[must_use = "settle this in its memory, or what helped won't last longer"]
pub struct Woken {
    memory: MemoryId,
    engrams: Vec<WokenEngram>,
    tokens: TokenCount,
}

impl Woken {
    pub(crate) fn new(memory: MemoryId, engrams: Vec<WokenEngram>) -> Self {
        let tokens = engrams.iter().fold(TokenCount::ZERO, |total, engram| {
            total.saturating_add(engram.tokens)
        });
        Self {
            memory,
            engrams,
            tokens,
        }
    }

    /// Returns the engrams that woke, oldest first.
    #[must_use]
    pub const fn engrams(&self) -> &[WokenEngram] {
        self.engrams.as_slice()
    }

    /// Returns what all the woken text costs together.
    #[must_use]
    pub const fn tokens(&self) -> TokenCount {
        self.tokens
    }

    /// Lists every woken trace. Each engram's gist comes before its details.
    pub fn traces(&self) -> impl Iterator<Item = &WokenTrace> {
        self.engrams.iter().flat_map(WokenEngram::traces)
    }

    /// Lists every woken trace, to be [judged](WokenTrace::judge).
    pub fn traces_mut(&mut self) -> impl Iterator<Item = &mut WokenTrace> {
        self.engrams
            .iter_mut()
            .flat_map(|engram| core::iter::once(&mut engram.gist).chain(&mut engram.details))
    }

    pub(crate) const fn memory(&self) -> &MemoryId {
        &self.memory
    }
}

/// What woke of one engram, as far as the budget allowed.
///
/// Show the model the gist, the details, how long ago the engram formed and how
/// many details are silent. Tell it that a missing detail is an answer in
/// itself, and never save what it rebuilds as the memory.
#[derive(Debug, PartialEq)]
#[non_exhaustive]
pub struct WokenEngram {
    /// The engram.
    pub id: EngramId,
    /// When it formed.
    pub formed_at: Time,
    /// What it was about.
    pub gist: WokenTrace,
    /// The details that woke, in their original order. There can be none.
    pub details: Vec<WokenTrace>,
    /// How many of its details have lost their words for good.
    pub silent: u16,
    /// How many of its details still have words but didn't wake, because they
    /// were unlikely to be needed or didn't fit the budget.
    pub left_out: u16,
    /// What the gist and the woken details cost together.
    pub tokens: TokenCount,
}

impl WokenEngram {
    /// Lists the gist and then the details.
    pub fn traces(&self) -> impl Iterator<Item = &WokenTrace> {
        core::iter::once(&self.gist).chain(&self.details)
    }
}

/// One woken trace.
#[derive(Debug, PartialEq)]
pub struct WokenTrace {
    id: TraceId,
    text: MemoryText,
    probability: Probability,
    strength: Strength,
    verdict: Verdict,
}

impl WokenTrace {
    pub(crate) const fn new(
        id: TraceId,
        text: MemoryText,
        probability: Probability,
        strength: Strength,
    ) -> Self {
        Self {
            id,
            text,
            probability,
            strength,
            verdict: Verdict::Unchecked,
        }
    }

    /// Returns which trace this is.
    #[must_use]
    pub const fn id(&self) -> &TraceId {
        &self.id
    }

    /// Returns what it says.
    #[must_use]
    pub const fn text(&self) -> &MemoryText {
        &self.text
    }

    /// Returns how likely it was to be needed when it woke.
    #[must_use]
    pub const fn probability(&self) -> Probability {
        self.probability
    }

    /// Returns how strong it was when it woke.
    #[must_use]
    pub const fn strength(&self) -> Strength {
        self.strength
    }

    /// Returns what it turned out to be worth, as far as anyone has said.
    #[must_use]
    pub const fn verdict(&self) -> Verdict {
        self.verdict
    }

    /// Says what the trace turned out to be worth. A later verdict replaces an
    /// earlier one.
    pub const fn judge(&mut self, verdict: Verdict) {
        self.verdict = verdict;
    }
}
