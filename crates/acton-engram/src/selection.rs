//! Which matching pieces fit the token budget, as a pure function.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::types::{ExperienceId, PieceNumber, Probability, TokenCount};

/// A living piece that is likely enough to be worth recalling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate<'memory> {
    pub experience: &'memory ExperienceId,
    pub number: PieceNumber,
    pub probability: Probability,
    pub tokens: TokenCount,
    pub gist_tokens: TokenCount,
}

impl Candidate<'_> {
    /// The probability that each token spent on this piece buys.
    fn value(&self) -> f64 {
        self.probability.as_f64() / f64::from(self.tokens.as_u32().max(1))
    }

    /// Best value first. Equal values go by ID, so the oldest comes first.
    fn best_first(&self, other: &Self) -> Ordering {
        other
            .value()
            .total_cmp(&self.value())
            .then_with(|| self.experience.cmp(other.experience))
            .then_with(|| self.number.cmp(&other.number))
    }
}

/// The pieces chosen from one experience, in order, and what they cost with
/// the gist.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chosen<'memory> {
    pub pieces: Vec<Candidate<'memory>>,
    pub tokens: TokenCount,
}

/// Chooses pieces by the probability each token buys, until no more fit.
///
/// The first piece chosen from an experience also pays for its gist. A piece
/// that doesn't fit is passed over, so a smaller one can still use what is
/// left.
pub fn within_budget(
    mut candidates: Vec<Candidate<'_>>,
    budget: TokenCount,
) -> BTreeMap<&ExperienceId, Chosen<'_>> {
    candidates.sort_unstable_by(Candidate::best_first);
    let mut left = budget;
    let mut chosen = BTreeMap::<_, Chosen<'_>>::new();
    for candidate in candidates {
        let gist = if chosen.contains_key(candidate.experience) {
            TokenCount::ZERO
        } else {
            candidate.gist_tokens
        };
        let Some((cost, rest)) = candidate
            .tokens
            .checked_add(gist)
            .and_then(|cost| Some((cost, left.checked_sub(cost)?)))
        else {
            continue;
        };
        left = rest;
        let entry = chosen.entry(candidate.experience).or_default();
        entry.tokens = entry.tokens.saturating_add(cost);
        entry.pieces.push(candidate);
    }
    for entry in chosen.values_mut() {
        entry.pieces.sort_unstable_by_key(|piece| piece.number);
    }
    chosen
}
