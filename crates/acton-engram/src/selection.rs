//! Which waking traces fit the token budget, as a pure function.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::types::{EngramId, Probability, TokenCount, TraceNumber};

/// A trace that is likely enough to be worth waking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate<'memory> {
    pub engram: &'memory EngramId,
    pub number: TraceNumber,
    pub probability: Probability,
    pub tokens: TokenCount,
    /// Whether it only gets what the others leave.
    pub waits: bool,
}

impl Candidate<'_> {
    /// The probability, less what `thrift` takes off for the tokens.
    fn value(&self, thrift: f64) -> f64 {
        let tokens = f64::from(self.tokens.as_u32().max(1));
        self.probability.as_f64() / libm::pow(tokens, thrift)
    }

    /// Those that wait come last, and otherwise the best value first. Equal values go by ID, so the oldest comes first.
    fn best_first(&self, other: &Self, thrift: f64) -> Ordering {
        self.waits
            .cmp(&other.waits)
            .then_with(|| other.value(thrift).total_cmp(&self.value(thrift)))
            .then_with(|| self.engram.cmp(other.engram))
            .then_with(|| self.number.cmp(&other.number))
    }
}

/// Chooses the most valuable traces for this `thrift`, until no more fit.
///
/// A trace that doesn't fit is passed over, so a smaller one can still use what
/// is left.
pub fn within_budget(
    mut candidates: Vec<Candidate<'_>>,
    budget: TokenCount,
    thrift: f64,
) -> BTreeMap<&EngramId, BTreeSet<TraceNumber>> {
    candidates.sort_unstable_by(|a, b| a.best_first(b, thrift));
    let mut left = budget;
    let mut chosen = BTreeMap::<_, BTreeSet<_>>::new();
    for candidate in candidates {
        if let Some(rest) = left.checked_sub(candidate.tokens) {
            left = rest;
            chosen
                .entry(candidate.engram)
                .or_default()
                .insert(candidate.number);
        }
    }
    chosen
}
