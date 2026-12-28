//! How waking spreads along associations, as pure functions.

use alloc::vec::Vec;

use crate::types::{Hops, Probability, Strength};

/// An association between two traces, which are named by their places in the
/// list of activations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub ends: (usize, usize),
    pub weight: Strength,
}

/// Returns how awake each trace is once waking has crossed up to `hops`
/// associations.
///
/// Each trace takes its best route: its own match, or the match of another
/// trace multiplied by the weight of every association on the way. Taking the
/// best route, instead of adding routes up, matters. Two associated traces
/// would otherwise echo each other, and a large engram would wake itself from
/// nothing.
pub fn spread(matches: Vec<f64>, edges: &[Edge], hops: Hops) -> Vec<f64> {
    let mut awake = matches;
    for _ in 0..hops.as_u8() {
        let before = awake.clone();
        for edge in edges {
            let (a, b) = edge.ends;
            pass_on(&before, &mut awake, a, b, edge.weight);
            pass_on(&before, &mut awake, b, a, edge.weight);
        }
        if awake == before {
            break;
        }
    }
    awake
}

fn pass_on(before: &[f64], awake: &mut [f64], from: usize, to: usize, weight: Strength) {
    if let (Some(from), Some(to)) = (before.get(from), awake.get_mut(to)) {
        *to = to.max(from * weight.as_f64());
    }
}

/// Returns how likely a trace is to be needed, from how awake and how strong it
/// is.
///
/// The odds are multiplied by `strength^ease`, so at an ease of 0 strength
/// doesn't matter.
pub fn eased(awake: f64, strength: Strength, ease: f64) -> Probability {
    let factor = libm::pow(strength.as_f64(), ease).clamp(f64::MIN_POSITIVE, f64::MAX);
    let favorable = awake * factor;
    Probability::clamped(favorable / (favorable + (1.0 - awake)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::boxed::Box;
    use alloc::vec;
    use core::error::Error;
    use proptest::prelude::*;

    type TestResult = Result<(), Box<dyn Error>>;

    fn chain() -> Result<Vec<Edge>, Box<dyn Error>> {
        let weight = Strength::new(0.5)?;
        Ok(vec![
            Edge {
                ends: (0, 1),
                weight,
            },
            Edge {
                ends: (2, 1),
                weight,
            },
        ])
    }

    #[test]
    fn each_hop_crosses_one_association_in_either_direction() -> TestResult {
        for (hops, expected) in [
            (0, [0.8, 0.0, 0.0]),
            (1, [0.8, 0.4, 0.0]),
            (2, [0.8, 0.4, 0.2]),
            (8, [0.8, 0.4, 0.2]),
        ] {
            let awake = spread(vec![0.8, 0.0, 0.0], &chain()?, Hops::new(hops)?);
            assert_eq!(awake, expected, "after {hops}");
        }
        Ok(())
    }

    #[test]
    fn trace_keeps_its_own_match_when_that_is_the_better_route() -> TestResult {
        let awake = spread(vec![0.8, 0.7, 0.0], &chain()?, Hops::new(1)?);
        assert_eq!(awake, [0.8, 0.7, 0.35]);
        Ok(())
    }

    #[test]
    fn strength_moves_the_odds_and_not_certainty() -> TestResult {
        let double = Strength::new(2.0)?;
        // Even odds doubled are 2 to 1.
        assert!((eased(0.5, double, 1.0).as_f64() - 2.0 / 3.0).abs() < 1e-12);
        assert!((eased(0.5, double, 0.0).as_f64() - 0.5).abs() < 1e-12);
        for extreme in [f64::MIN_POSITIVE, f64::MAX] {
            let strength = Strength::new(extreme)?;
            assert!((eased(1.0, strength, 9.0).as_f64() - 1.0).abs() < 1e-12);
            assert!(eased(0.0, strength, 9.0).as_f64() < 1e-12);
        }
        Ok(())
    }

    proptest! {
        #[test]
        fn nothing_wakes_more_than_the_best_match(
            matches in prop::collection::vec(0.0_f64..=1.0, 1..12),
            links in prop::collection::vec((0_usize..12, 0_usize..12, 0.0_f64..=1.0), 0..40),
            hops in 0_u8..=8,
        ) {
            let mut edges = Vec::new();
            for (a, b, weight) in links {
                edges.push(Edge { ends: (a, b), weight: Strength::new(weight)? });
            }
            let best = matches.iter().copied().fold(0.0, f64::max);
            let awake = spread(matches.clone(), &edges, Hops::new(hops)?);
            for (after, before) in awake.iter().zip(&matches) {
                prop_assert!(before <= after && *after <= best);
            }
        }
    }
}
