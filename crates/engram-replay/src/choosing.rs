//! Which details fit a budget, for the memories that don't use the crate.

use std::cmp::Ordering;
use std::collections::BTreeSet;

/// A detail that could be shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// Which stored trace it is.
    pub trace: usize,
    /// What decides the order. The highest goes first.
    pub value: f64,
    pub tokens: u32,
    /// The gist that has to be shown with it, and what that costs.
    pub gist: Option<(usize, u32)>,
}

/// Takes the best candidates that fit, and passes over those that don't.
/// Returns the traces, with their gists, and what they cost.
pub fn fill(mut candidates: Vec<Candidate>, budget: u32) -> (BTreeSet<usize>, u32) {
    candidates.sort_unstable_by(best_first);
    let mut chosen = BTreeSet::new();
    let mut spent = 0;
    for candidate in candidates {
        if chosen.contains(&candidate.trace) {
            continue;
        }
        let gist = candidate.gist.filter(|(gist, _)| !chosen.contains(gist));
        // A gist can be a candidate itself, and then it's paid for once.
        let own = gist.is_none_or(|(gist, _)| gist != candidate.trace);
        let cost = gist.map_or(0, |(_, tokens)| tokens) + if own { candidate.tokens } else { 0 };
        if spent + cost <= budget {
            spent += cost;
            chosen.insert(candidate.trace);
            chosen.extend(gist.map(|(gist, _)| gist));
        }
    }
    (chosen, spent)
}

fn best_first(a: &Candidate, b: &Candidate) -> Ordering {
    b.value
        .total_cmp(&a.value)
        .then_with(|| a.trace.cmp(&b.trace))
}

#[cfg(test)]
mod tests {
    use super::{Candidate, fill};

    const fn candidate(trace: usize, value: f64, tokens: u32) -> Candidate {
        Candidate {
            trace,
            value,
            tokens,
            gist: None,
        }
    }

    #[test]
    fn best_goes_first_and_a_smaller_one_uses_what_is_left() {
        let candidates = vec![
            candidate(0, 0.1, 4),
            candidate(1, 0.9, 6),
            candidate(2, 0.5, 5),
        ];
        let (chosen, spent) = fill(candidates, 10);
        assert_eq!(chosen.into_iter().collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(spent, 10);
    }

    #[test]
    fn gist_is_paid_for_once() {
        let gist = Some((0, 3));
        let with_gist = |trace, value| Candidate {
            gist,
            ..candidate(trace, value, 4)
        };
        let gist_itself = Candidate {
            gist,
            ..candidate(0, 0.1, 3)
        };
        let all = vec![with_gist(1, 0.9), with_gist(2, 0.8), gist_itself];
        assert_eq!(fill(all.clone(), 11).1, 11);
        assert_eq!(fill(all.clone(), 10).1, 7);
        assert_eq!(fill(all, 6).1, 3, "only the gist fits");
    }
}
