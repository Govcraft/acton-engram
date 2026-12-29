use alloc::vec::Vec;
use core::fmt;

use super::EmbeddingLength;

/// What a text means, as a list of numbers from an embedding model.
///
/// Texts with similar meanings have embeddings that point in similar
/// directions.
#[derive(Debug, Clone, PartialEq)]
pub struct Embedding {
    values: Vec<f32>,
    length: EmbeddingLength,
    /// The square of how long the arrow is. Comparing needs it each time, and a
    /// memory compares each cue with everything it holds.
    squared: f64,
}

/// The error for numbers that don't point in any direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidEmbedding {
    /// There are no numbers.
    Empty,
    /// One of the numbers is infinite or not a number.
    NotFinite {
        /// Where the first such number is.
        position: usize,
    },
    /// Every number is zero.
    AllZero,
}

impl fmt::Display for InvalidEmbedding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("embedding is empty; check the embedding model's reply"),
            Self::NotFinite { position } => write!(
                f,
                "embedding value at position {position} isn't a finite number; check the embedding model's reply"
            ),
            Self::AllZero => f.write_str(
                "embedding is all zeros, so it can't be compared; check that the text wasn't empty",
            ),
        }
    }
}

impl core::error::Error for InvalidEmbedding {}

impl Embedding {
    /// Wraps the numbers from an embedding model. They don't have to be
    /// normalized.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEmbedding`] if the list is empty, holds a value that
    /// isn't finite, or is all zeros.
    pub fn new(values: Vec<f32>) -> Result<Self, InvalidEmbedding> {
        let length = EmbeddingLength::new(values.len()).map_err(|_| InvalidEmbedding::Empty)?;
        if let Some(position) = values.iter().position(|value| !value.is_finite()) {
            return Err(InvalidEmbedding::NotFinite { position });
        }
        if values.iter().all(|value| *value == 0.0) {
            return Err(InvalidEmbedding::AllZero);
        }
        let squared = dot(&values, &values);
        Ok(Self {
            values,
            length,
            squared,
        })
    }

    /// Returns the cosine similarity: 1 for the same direction, 0 for
    /// unrelated, -1 for opposite. Both must have the same length.
    pub(crate) fn similarity(&self, other: &Self) -> f64 {
        // Embeddings are never all zero, so neither square is 0.
        dot(&self.values, &other.values) / libm::sqrt(self.squared * other.squared)
    }

    /// Returns the numbers.
    #[must_use]
    pub const fn as_slice(&self) -> &[f32] {
        self.values.as_slice()
    }

    /// Returns how many numbers there are.
    #[must_use]
    pub const fn length(&self) -> EmbeddingLength {
        self.length
    }
}

/// Adds up the products in a few sums side by side, which a processor can do at
/// once. The order is fixed, so every machine gets the same number.
fn dot(a: &[f32], b: &[f32]) -> f64 {
    const LANES: usize = 8;
    let product = |(a, b): (&f32, &f32)| f64::from(*a) * f64::from(*b);
    let ((a, rest_of_a), (b, rest_of_b)) = (a.as_chunks::<LANES>(), b.as_chunks::<LANES>());
    let rest: f64 = rest_of_a.iter().zip(rest_of_b).map(product).sum();
    let mut sums = [0.0; LANES];
    for (a, b) in a.iter().zip(b) {
        for (sum, pair) in sums.iter_mut().zip(a.iter().zip(b)) {
            *sum += product(pair);
        }
    }
    sums.iter().sum::<f64>() + rest
}

impl TryFrom<Vec<f32>> for Embedding {
    type Error = InvalidEmbedding;

    fn try_from(values: Vec<f32>) -> Result<Self, Self::Error> {
        Self::new(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn values_without_a_direction_are_rejected() {
        assert_eq!(Embedding::new(vec![]), Err(InvalidEmbedding::Empty));
        assert_eq!(
            Embedding::new(vec![0.0, -0.0]),
            Err(InvalidEmbedding::AllZero)
        );
    }

    #[test]
    fn first_value_that_is_not_finite_is_reported() {
        assert_eq!(
            Embedding::new(vec![1.0, f32::NAN, f32::INFINITY]),
            Err(InvalidEmbedding::NotFinite { position: 1 })
        );
    }
}
