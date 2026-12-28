use super::InvalidRules;
use crate::types::{EmbeddingLength, Probability};

/// How similarity becomes the probability that a piece is needed.
///
/// The probability is `1 ÷ (1 + e^(−slope × (similarity − middle)))`, where
/// similarity runs from -1 to 1. Fit `slope` and `middle` to your embedding
/// model: a similarity that means "clearly related" for one model means little
/// for another.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchSettings {
    /// How sharply the probability rises around the middle. It must be finite
    /// and above 0.
    pub slope: f64,
    /// The similarity at which the probability is one half. It must be finite.
    pub middle: f64,
    /// Pieces less likely than this are never recalled, even with tokens to
    /// spare.
    pub least_probability: Probability,
    /// The length of every embedding.
    pub embedding_length: EmbeddingLength,
}

impl MatchSettings {
    pub(super) fn check(&self) -> Result<(), InvalidRules> {
        if !self.slope.is_finite() || self.slope <= 0.0 {
            return Err(InvalidRules::Slope { slope: self.slope });
        }
        if !self.middle.is_finite() {
            return Err(InvalidRules::Middle {
                middle: self.middle,
            });
        }
        Ok(())
    }
}
