//! How well a cue matches a trace, as pure functions.

use alloc::vec::Vec;

use crate::cues::Cues;
use crate::rules::{Rivals, WakeSettings};
use crate::types::{Embedding, Probability};

/// Returns how similar a trace is to a cue. The closest of the trace's own cues
/// counts.
pub fn closest(cue: &Embedding, trace: &Cues) -> f64 {
    trace
        .iter()
        .map(|own| similarity(cue, own))
        .fold(-1.0, f64::max)
}

/// Returns how likely each trace is to be needed, going by the cue alone, from
/// how similar each of them is.
pub fn probabilities(similarities: &[f64], rules: &WakeSettings) -> Vec<Probability> {
    let (mean, spread) = field(similarities, &rules.rivals);
    similarities
        .iter()
        .map(|similarity| (similarity - mean) / spread)
        .map(|standing| Probability::logistic(rules.slope * (standing - rules.middle)))
        .collect()
}

/// Returns the mean and the spread that matches are judged by.
fn field(similarities: &[f64], rivals: &Rivals) -> (f64, f64) {
    let most = usize::from(rivals.most);
    let mut best = similarities.to_vec();
    if most < best.len() {
        best.sort_unstable_by(|a, b| b.total_cmp(a));
        best.truncate(most);
    }
    if best.is_empty() {
        return (rivals.usual, rivals.usual_spread);
    }
    // At most `most`, which came from a u16.
    let count = u16::try_from(best.len()).unwrap_or(rivals.most);
    let average = |sum: f64| sum / f64::from(count);
    let mean = average(best.iter().sum());
    let spread = libm::sqrt(average(
        best.iter().map(|one| (one - mean) * (one - mean)).sum(),
    ));
    let share = f64::from(count) / f64::from(rivals.most);
    let lean = |own: f64, usual: f64| share * own + (1.0 - share) * usual;
    (
        lean(mean, rivals.usual),
        lean(spread, rivals.usual_spread).max(rivals.usual_spread / 10.0),
    )
}

/// Returns the cosine similarity: 1 for the same direction, 0 for unrelated,
/// -1 for opposite. Both embeddings must have the same length.
fn similarity(a: &Embedding, b: &Embedding) -> f64 {
    // Embeddings are never all zero, so neither length is 0.
    dot(a, b) / libm::sqrt(dot(a, a) * dot(b, b))
}

fn dot(a: &Embedding, b: &Embedding) -> f64 {
    a.as_slice()
        .iter()
        .zip(b.as_slice())
        .map(|(a, b)| f64::from(*a) * f64::from(*b))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::waking;
    use alloc::boxed::Box;
    use alloc::string::ToString;
    use alloc::vec::Vec;
    use core::error::Error;
    use proptest::prelude::*;

    fn near(actual: f64, expected: f64) -> bool {
        (actual - expected).abs() < 1e-6
    }

    #[test]
    fn similarity_depends_on_direction_and_not_on_length() -> Result<(), Box<dyn Error>> {
        let along = Embedding::new([3.0, 0.0].to_vec())?;
        let cases = [
            ([0.1, 0.0], 1.0),
            ([5.0, 5.0], core::f64::consts::FRAC_1_SQRT_2),
            ([0.0, 9.0], 0.0),
            ([-2.0, 0.0], -1.0),
        ];
        for (other, expected) in cases {
            let actual = similarity(&along, &Embedding::new(other.to_vec())?);
            assert!(near(actual, expected), "{other:?} gave {actual}");
        }
        Ok(())
    }

    #[test]
    fn standing_at_the_middle_is_an_even_chance() -> Result<(), Box<dyn Error>> {
        let rules = WakeSettings {
            middle: 1.0,
            ..waking()?
        };
        let same = Embedding::new([1.0, 0.0].to_vec())?;
        let similarity = closest(&same, &Cues::new(same.clone()));
        let found = probabilities(&[similarity], &rules);
        assert!(matches!(found[..], [one] if near(one.as_f64(), 0.5)));
        Ok(())
    }

    #[test]
    fn closest_cue_of_a_trace_counts() -> Result<(), Box<dyn Error>> {
        let (cue, other) = (
            Embedding::new([1.0, 0.0].to_vec())?,
            Embedding::new([0.0, 1.0].to_vec())?,
        );
        let mut trace = Cues::new(other.clone());
        assert!(near(closest(&cue, &trace), 0.0));
        trace.add(cue.clone());
        trace.add(other);
        assert!(near(closest(&cue, &trace), 1.0));
        Ok(())
    }

    const FOUR: Rivals = Rivals {
        most: 4,
        usual: 0.5,
        usual_spread: 0.2,
    };

    #[test]
    fn matches_are_judged_against_the_best_ones() {
        // The mean of the best four is 0.6 and their spread is 0.1. Those below
        // don't count, however many there are.
        let (mean, spread) = field(&[0.1, 0.5, 0.7, 0.0, 0.5, 0.7, 0.2], &FOUR);
        assert!(near(mean, 0.6) && near(spread, 0.1), "{mean} and {spread}");
    }

    #[test]
    fn small_memory_leans_on_what_is_usual() {
        for (similarities, expected) in [
            (&[][..], (0.5, 0.2)),
            // One of four rivals is there, and one has no spread.
            (&[0.9][..], (0.6, 0.15)),
            (&[0.8, 0.6][..], (0.6, 0.15)),
        ] {
            let (mean, spread) = field(similarities, &FOUR);
            assert!(
                near(mean, expected.0) && near(spread, expected.1),
                "{similarities:?} gave {mean} and {spread}"
            );
        }
    }

    #[test]
    fn equal_matches_do_not_make_a_tiny_difference_large() {
        let (_, spread) = field(&[0.7; 9], &FOUR);
        assert!(near(spread, 0.02), "{spread}");
    }

    #[test]
    fn same_similarity_means_less_where_all_are_similar() -> Result<(), Box<dyn Error>> {
        let rules = WakeSettings {
            slope: 1.0,
            middle: 1.0,
            rivals: FOUR,
            ..waking()?
        };
        let alone = probabilities(&[0.7, 0.4, 0.3, 0.4, 0.3], &rules);
        let crowded = probabilities(&[0.7, 0.7, 0.8, 0.7, 0.8], &rules);
        assert!(alone.first() > crowded.first());
        assert!(crowded.first().is_some_and(|one| one.as_f64() < 0.5));
        Ok(())
    }

    proptest! {
        #[test]
        fn closer_is_never_less_likely_and_every_probability_is_valid(
            similarities in prop::collection::vec(-1.0_f64..=1.0, 0..12),
            slope in 0.001_f64..1e300,
            most in 0_u16..15,
            usual_spread in 1e-6_f64..10.0,
        ) {
            let base = waking().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let rivals = Rivals { most, usual_spread, ..FOUR };
            let rules = WakeSettings { slope, rivals, ..base };
            let found = probabilities(&similarities, &rules);
            prop_assert_eq!(found.len(), similarities.len());
            let mut pairs: Vec<_> = similarities.iter().zip(&found).collect();
            pairs.sort_by(|a, b| a.0.total_cmp(b.0));
            prop_assert!(pairs.is_sorted_by(|a, b| a.1 <= b.1));
            prop_assert!(found.iter().all(|one| (0.0..=1.0).contains(&one.as_f64())));
        }
    }
}
