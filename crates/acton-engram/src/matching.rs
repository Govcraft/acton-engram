//! How likely a piece is to be needed, as pure functions.

use crate::rules::MatchSettings;
use crate::types::{Embedding, Probability};

/// Returns the probability that a piece is needed to answer `cue`.
pub fn probability(cue: &Embedding, piece: &Embedding, rules: &MatchSettings) -> Probability {
    let distance = similarity(cue, piece) - rules.middle;
    Probability::logistic(rules.slope * distance)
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
    use crate::rules::tests::matching;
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
        let rules = MatchSettings {
            middle: 1.0,
            ..matching()?
        };
        let same = Embedding::new([1.0, 0.0].to_vec())?;
        assert!(near(probability(&same, &same, &rules).as_f64(), 0.5));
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
            let base = matching().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let rules = MatchSettings { slope, ..base };
            let probability = probability(&Embedding::new(a)?, &Embedding::new(b)?, &rules);
            prop_assert!((0.0..=1.0).contains(&probability.as_f64()), "{}", probability);
        }
    }
}
