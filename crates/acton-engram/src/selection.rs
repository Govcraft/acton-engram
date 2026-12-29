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
    pub gist_tokens: TokenCount,
}

impl Candidate<'_> {
    /// The probability, less what `thrift` takes off for the tokens.
    fn value(&self, thrift: f64) -> f64 {
        let tokens = f64::from(self.tokens.as_u32().max(1));
        self.probability.as_f64() / libm::pow(tokens, thrift)
    }

    /// Best value first. Equal values go by ID, so the oldest comes first.
    fn best_first(&self, other: &Self, thrift: f64) -> Ordering {
        other
            .value(thrift)
            .total_cmp(&self.value(thrift))
            .then_with(|| self.engram.cmp(other.engram))
            .then_with(|| self.number.cmp(&other.number))
    }

    /// What it costs to add this to what is already chosen from its engram. The
    /// first detail also pays for the gist, because no detail is shown without
    /// it.
    fn cost(&self, chosen: Option<&BTreeSet<TraceNumber>>) -> Option<TokenCount> {
        match chosen {
            Some(chosen) if chosen.contains(&self.number) => Some(TokenCount::ZERO),
            Some(_) => Some(self.tokens),
            None if self.number == TraceNumber::GIST => Some(self.gist_tokens),
            None => self.tokens.checked_add(self.gist_tokens),
        }
    }
}

/// Chooses the most valuable traces for this `thrift`, until no more fit.
///
/// Every engram in the result has its gist chosen. A trace that doesn't fit is
/// passed over, so a smaller one can still use what is left.
pub fn within_budget(
    mut candidates: Vec<Candidate<'_>>,
    budget: TokenCount,
    thrift: f64,
) -> BTreeMap<&EngramId, BTreeSet<TraceNumber>> {
    candidates.sort_unstable_by(|a, b| a.best_first(b, thrift));
    let mut left = budget;
    let mut chosen = BTreeMap::<_, BTreeSet<_>>::new();
    for candidate in candidates {
        let rest = candidate
            .cost(chosen.get(candidate.engram))
            .and_then(|cost| left.checked_sub(cost));
        if let Some(rest) = rest {
            left = rest;
            chosen
                .entry(candidate.engram)
                .or_default()
                .extend([TraceNumber::GIST, candidate.number]);
        }
    }
    chosen
}
