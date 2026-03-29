use std::fmt;

use serde::{Deserialize, Serialize};

/// Token-level F1 score in [0.0, 1.0].
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct F1Score(f64);

#[derive(Debug, Clone, PartialEq)]
pub enum InvalidF1Score {
    OutOfRange { value: f64 },
    NotFinite { value: f64 },
}

impl fmt::Display for InvalidF1Score {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange { value } => {
                write!(f, "F1 score must be in [0.0, 1.0], got {value}")
            }
            Self::NotFinite { value } => write!(f, "F1 score must be finite, got {value}"),
        }
    }
}

impl std::error::Error for InvalidF1Score {}

impl Eq for InvalidF1Score {}

impl F1Score {
    pub fn new(value: f64) -> Result<Self, InvalidF1Score> {
        if !value.is_finite() {
            return Err(InvalidF1Score::NotFinite { value });
        }
        if !(0.0..=1.0).contains(&value) {
            return Err(InvalidF1Score::OutOfRange { value });
        }
        Ok(Self(value))
    }

    pub fn zero() -> Self {
        Self(0.0)
    }

    pub fn perfect() -> Self {
        Self(1.0)
    }

    pub fn as_f64(self) -> f64 {
        self.0
    }

    /// Returns this score as a fraction of the baseline.
    pub fn relative_to(self, baseline: Self) -> f64 {
        if baseline.0 == 0.0 {
            return 0.0;
        }
        self.0 / baseline.0
    }
}

impl fmt::Display for F1Score {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.4}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_construction() {
        assert!(F1Score::new(0.0).is_ok());
        assert!(F1Score::new(0.5).is_ok());
        assert!(F1Score::new(1.0).is_ok());
    }

    #[test]
    fn rejects_out_of_range() {
        assert!(matches!(
            F1Score::new(-0.1),
            Err(InvalidF1Score::OutOfRange { .. })
        ));
        assert!(matches!(
            F1Score::new(1.1),
            Err(InvalidF1Score::OutOfRange { .. })
        ));
    }

    #[test]
    fn rejects_nan() {
        assert!(matches!(
            F1Score::new(f64::NAN),
            Err(InvalidF1Score::NotFinite { .. })
        ));
    }

    #[test]
    fn zero_and_perfect() {
        assert_eq!(F1Score::zero().as_f64(), 0.0);
        assert_eq!(F1Score::perfect().as_f64(), 1.0);
    }

    #[test]
    fn relative_to_baseline() {
        let score = F1Score::new(0.68).unwrap_or_else(|e| panic!("{e}"));
        let baseline = F1Score::new(0.72).unwrap_or_else(|e| panic!("{e}"));
        let relative = score.relative_to(baseline);
        assert!((relative - 0.9444).abs() < 0.001);
    }

    #[test]
    fn relative_to_zero_baseline() {
        let score = F1Score::new(0.5).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(score.relative_to(F1Score::zero()), 0.0);
    }
}
