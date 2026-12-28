use std::fmt;

use serde::{Deserialize, Serialize};

/// Per-token salience as negative log-probability.
///
/// Higher values mean more surprising (more information content).
/// NaN and negative values are rejected at construction.
/// Infinity is allowed as a sentinel for the first token.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct SalienceScore(f32);

#[derive(Debug, Clone, PartialEq)]
pub enum InvalidSalienceScore {
    Negative { value: f32 },
    NotFinite { value: f32 },
}

impl fmt::Display for InvalidSalienceScore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Negative { value } => write!(f, "salience score cannot be negative: {value}"),
            Self::NotFinite { value } => {
                write!(f, "salience score must be finite or +inf: {value}")
            }
        }
    }
}

impl std::error::Error for InvalidSalienceScore {}

impl Eq for InvalidSalienceScore {}

impl SalienceScore {
    pub fn new(value: f32) -> Result<Self, InvalidSalienceScore> {
        if value.is_nan() {
            return Err(InvalidSalienceScore::NotFinite { value });
        }
        if value < 0.0 {
            return Err(InvalidSalienceScore::Negative { value });
        }
        Ok(Self(value))
    }

    /// Returns the maximum possible salience score.
    /// Used for the first token which always survives.
    pub fn maximum() -> Self {
        Self(f32::MAX)
    }

    pub fn as_f32(self) -> f32 {
        self.0
    }

    /// Total ordering comparison for deterministic sorting.
    pub fn total_cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl fmt::Display for SalienceScore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.4}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_construction() {
        assert!(SalienceScore::new(1.23).is_ok());
        assert!(SalienceScore::new(0.0).is_ok());
        assert!(SalienceScore::new(f32::INFINITY).is_ok());
    }

    #[test]
    fn rejects_negative() {
        assert!(matches!(
            SalienceScore::new(-0.5),
            Err(InvalidSalienceScore::Negative { .. })
        ));
    }

    #[test]
    fn rejects_nan() {
        assert!(matches!(
            SalienceScore::new(f32::NAN),
            Err(InvalidSalienceScore::NotFinite { .. })
        ));
    }

    #[test]
    fn maximum_returns_f32_max() {
        assert_eq!(SalienceScore::maximum().as_f32(), f32::MAX);
    }

    #[test]
    fn total_cmp_provides_deterministic_ordering() {
        let a = SalienceScore::new(1.0).unwrap_or_else(|e| panic!("{e}"));
        let b = SalienceScore::new(2.0).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(a.total_cmp(&b), std::cmp::Ordering::Less);
        assert_eq!(b.total_cmp(&a), std::cmp::Ordering::Greater);
        assert_eq!(a.total_cmp(&a), std::cmp::Ordering::Equal);
    }

    #[test]
    fn display_format() {
        let s = SalienceScore::new(1.23456).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.to_string(), "1.2346");
    }
}
