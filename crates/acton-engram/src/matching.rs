//! How well a cue matches a trace, as pure functions.

use crate::cues::Cues;
use crate::rules::WakeSettings;
use crate::types::{Embedding, Probability};

/// Returns how likely a trace is to be needed, going by the cue alone. The
/// closest of the trace's own cues counts.
pub fn probability(cue: &Embedding, trace: &Cues, rules: &WakeSettings) -> Probability {
    let closest = trace
        .iter()
        .map(|own| similarity(cue, own))
        .fold(-1.0, f64::max);
    Probability::logistic(rules.slope * (closest - rules.middle))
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
    fn similarity_at_the_middle_is_an_even_chance() -> Result<(), Box<dyn Error>> {
        let rules = WakeSettings {
            middle: 1.0,
            ..waking()?
        };
        let same = Embedding::new([1.0, 0.0].to_vec())?;
        let trace = Cues::new(same.clone());
        assert!(near(probability(&same, &trace, &rules).as_f64(), 0.5));
        Ok(())
    }

    #[test]
    fn closest_cue_of_a_trace_counts() -> Result<(), Box<dyn Error>> {
        let rules = waking()?;
        let (cue, other) = (
            Embedding::new([1.0, 0.0].to_vec())?,
            Embedding::new([0.0, 1.0].to_vec())?,
        );
        let mut trace = Cues::new(other.clone());
        let before = probability(&cue, &trace, &rules);
        trace.add(cue.clone());
        trace.add(other);
        assert!(before < probability(&cue, &trace, &rules));
        assert_eq!(
            probability(&cue, &trace, &rules),
            probability(&cue, &Cues::new(cue.clone()), &rules)
        );
        Ok(())
    }

    fn values() -> impl Strategy<Value = Vec<f32>> {
        prop::collection::vec(any::<f32>(), 2).prop_filter("must have a direction", |values| {
            Embedding::new(values.clone()).is_ok()
        })
    }

    proptest! {
        #[test]
        fn probability_is_valid_for_any_embeddings(
            a in values(),
            b in values(),
            slope in 0.001_f64..1e300,
        ) {
            let base = waking().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let rules = WakeSettings { slope, ..base };
            let probability = probability(&Embedding::new(a)?, &Cues::new(Embedding::new(b)?), &rules);
            prop_assert!((0.0..=1.0).contains(&probability.as_f64()), "{}", probability);
        }
    }
}
