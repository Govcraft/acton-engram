//! How waking spreads along associations, as pure functions.

use alloc::vec;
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
/// Every neighbor that is awake is one more reason to wake, and reasons add up
/// as independent chances do. So a trace stays asleep only if its own match and
/// all its neighbors leave it asleep, nothing is ever more than certain, and
/// nothing wakes from nothing.
///
/// A trace passes its waking on along each association in proportion to the
/// weight, but never more than `passed_on` of it in all. Otherwise a trace with
/// many associations would wake everything around it.
pub fn spread(matches: Vec<f64>, edges: &[Edge], hops: Hops, passed_on: Probability) -> Vec<f64> {
    if hops == Hops::NONE || edges.is_empty() {
        return matches;
    }
    let kept = kept(matches.len(), edges, passed_on);
    let mut awake = matches.clone();
    for _ in 0..hops.as_u8() {
        let mut asleep: Vec<f64> = matches.iter().map(|own| 1.0 - own).collect();
        for edge in edges {
            let (a, b) = edge.ends;
            for (from, to) in [(a, b), (b, a)] {
                if let (Some(awake), Some(kept), Some(asleep)) =
                    (awake.get(from), kept.get(from), asleep.get_mut(to))
                {
                    *asleep *= 1.0 - awake * edge.weight.as_f64() * kept;
                }
            }
        }
        for ((awake, asleep), own) in awake.iter_mut().zip(asleep).zip(&matches) {
            // Rounding must not take away from its own match.
            *awake = (1.0 - asleep).max(*own);
        }
    }
    awake
}

/// Returns, for each trace, how much of the weight of its associations counts,
/// so that it passes on at most `passed_on` of its waking.
fn kept(traces: usize, edges: &[Edge], passed_on: Probability) -> Vec<f64> {
    let mut weights = vec![0.0; traces];
    for edge in edges {
        for end in <[usize; 2]>::from(edge.ends) {
            if let Some(weight) = weights.get_mut(end) {
                *weight += edge.weight.as_f64();
            }
        }
    }
    let most = passed_on.as_f64();
    weights
        .into_iter()
        .map(|weight: f64| if weight > most { most / weight } else { 1.0 })
        .collect()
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

    fn near(actual: &[f64], expected: &[f64]) -> bool {
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(actual, expected)| (actual - expected).abs() < 1e-12)
    }

    #[test]
    fn each_hop_crosses_one_association_in_either_direction() -> TestResult {
        for (hops, expected) in [
            (0, [0.8, 0.0, 0.0]),
            (1, [0.8, 0.4, 0.0]),
            // The middle also gives a little back: 1 - 0.2 * (1 - 0.4 / 2).
            (2, [0.84, 0.4, 0.2]),
        ] {
            let all = Probability::new(1.0)?;
            let awake = spread(vec![0.8, 0.0, 0.0], &chain()?, Hops::new(hops)?, all);
            assert!(near(&awake, &expected), "after {hops}: {awake:?}");
        }
        Ok(())
    }

    #[test]
    fn reasons_to_wake_add_up() -> TestResult {
        let all = Probability::new(1.0)?;
        let awake = spread(vec![0.8, 0.5, 0.4], &chain()?, Hops::new(1)?, all);
        // It stays asleep only if its own match, 0.8 / 2 and 0.4 / 2 all fail.
        assert!(near(&awake[1..2], &[1.0 - 0.5 * 0.6 * 0.8]), "{awake:?}");
        Ok(())
    }

    #[test]
    fn trace_shares_what_it_passes_on_among_its_associations() -> TestResult {
        let half = Probability::new(0.5)?;
        // The middle has two associations of 0.5, so each passes on a quarter.
        // The ends have one each, which already fits.
        let awake = spread(vec![0.0, 0.8, 0.0], &chain()?, Hops::new(1)?, half);
        assert!(near(&awake, &[0.2, 0.8, 0.2]), "{awake:?}");
        let awake = spread(vec![0.8, 0.0, 0.0], &chain()?, Hops::new(1)?, half);
        assert!(near(&awake, &[0.8, 0.4, 0.0]), "{awake:?}");
        let none = Probability::new(0.0)?;
        let awake = spread(vec![0.8, 0.0, 0.0], &chain()?, Hops::new(1)?, none);
        assert!(near(&awake, &[0.8, 0.0, 0.0]), "{awake:?}");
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
        fn waking_stays_a_probability_and_never_comes_from_nothing(
            matches in prop::collection::vec(0.0_f64..=1.0, 1..12),
            links in prop::collection::vec((0_usize..12, 0_usize..12, 0.0_f64..=1e9), 0..40),
            hops in 0_u8..=8,
            passed_on in 0.0_f64..=1.0,
        ) {
            let mut edges = Vec::new();
            for (a, b, weight) in links {
                edges.push(Edge { ends: (a, b), weight: Strength::new(weight)? });
            }
            let (hops, passed_on) = (Hops::new(hops)?, Probability::new(passed_on)?);
            let awake = spread(matches.clone(), &edges, hops, passed_on);
            for (after, before) in awake.iter().zip(&matches) {
                prop_assert!(before <= after && *after <= 1.0);
            }
            let nothing = vec![0.0; matches.len()];
            prop_assert_eq!(spread(nothing.clone(), &edges, hops, passed_on), nothing);
        }
    }
}
