use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Fraction of tokens to remove (0.0 exclusive to 1.0 exclusive).
///
/// A ratio of 0.5 means remove 50% of tokens.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct CompressionRatio(f32);

#[derive(Debug, Clone, PartialEq)]
pub enum InvalidCompressionRatio {
    OutOfRange { value: f32 },
    NotFinite { value: f32 },
}

impl fmt::Display for InvalidCompressionRatio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange { value } => {
                write!(f, "compression ratio must be in (0.0, 1.0), got {value}")
            }
            Self::NotFinite { value } => {
                write!(f, "compression ratio must be finite, got {value}")
            }
        }
    }
}

impl std::error::Error for InvalidCompressionRatio {}

impl Eq for InvalidCompressionRatio {}

impl CompressionRatio {
    pub fn new(value: f32) -> Result<Self, InvalidCompressionRatio> {
        if !value.is_finite() {
            return Err(InvalidCompressionRatio::NotFinite { value });
        }
        if value <= 0.0 || value >= 1.0 {
            return Err(InvalidCompressionRatio::OutOfRange { value });
        }
        Ok(Self(value))
    }

    pub const TEN_PERCENT: Self = Self(0.10);
    pub const TWENTY_FIVE_PERCENT: Self = Self(0.25);
    pub const FIFTY_PERCENT: Self = Self(0.50);
    pub const SEVENTY_FIVE_PERCENT: Self = Self(0.75);
    pub const NINETY_PERCENT: Self = Self(0.90);

    /// Standard experiment ratios.
    pub fn standard_ratios() -> [Self; 5] {
        [
            Self::TEN_PERCENT,
            Self::TWENTY_FIVE_PERCENT,
            Self::FIFTY_PERCENT,
            Self::SEVENTY_FIVE_PERCENT,
            Self::NINETY_PERCENT,
        ]
    }

    /// Calculates how many tokens to remove from a passage of given length.
    pub fn tokens_to_remove(self, total_tokens: usize) -> usize {
        let remove = (total_tokens as f64 * self.0 as f64).round() as usize;
        // Ensure we don't remove all tokens
        remove.min(total_tokens.saturating_sub(1))
    }

    pub fn as_f32(self) -> f32 {
        self.0
    }
}

impl fmt::Display for CompressionRatio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.1}%", self.0 * 100.0)
    }
}

impl FromStr for CompressionRatio {
    type Err = InvalidCompressionRatio;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let value: f32 = s
            .trim_end_matches('%')
            .parse()
            .map_err(|_| InvalidCompressionRatio::NotFinite { value: f32::NAN })?;

        // If it was given as a percentage (e.g., "50%"), convert to fraction
        let value = if s.ends_with('%') || value > 1.0 {
            value / 100.0
        } else {
            value
        };

        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_boundaries() {
        assert!(CompressionRatio::new(0.01).is_ok());
        assert!(CompressionRatio::new(0.99).is_ok());
    }

    #[test]
    fn rejects_boundaries() {
        assert!(matches!(
            CompressionRatio::new(0.0),
            Err(InvalidCompressionRatio::OutOfRange { .. })
        ));
        assert!(matches!(
            CompressionRatio::new(1.0),
            Err(InvalidCompressionRatio::OutOfRange { .. })
        ));
    }

    #[test]
    fn rejects_out_of_range() {
        assert!(CompressionRatio::new(-0.5).is_err());
        assert!(CompressionRatio::new(1.5).is_err());
    }

    #[test]
    fn rejects_nan() {
        assert!(matches!(
            CompressionRatio::new(f32::NAN),
            Err(InvalidCompressionRatio::NotFinite { .. })
        ));
    }

    #[test]
    fn tokens_to_remove_standard_ratios() {
        assert_eq!(CompressionRatio::TEN_PERCENT.tokens_to_remove(100), 10);
        assert_eq!(
            CompressionRatio::TWENTY_FIVE_PERCENT.tokens_to_remove(100),
            25
        );
        assert_eq!(CompressionRatio::FIFTY_PERCENT.tokens_to_remove(100), 50);
        assert_eq!(
            CompressionRatio::SEVENTY_FIVE_PERCENT.tokens_to_remove(100),
            75
        );
        assert_eq!(CompressionRatio::NINETY_PERCENT.tokens_to_remove(100), 90);
    }

    #[test]
    fn tokens_to_remove_never_removes_all() {
        assert_eq!(CompressionRatio::NINETY_PERCENT.tokens_to_remove(1), 0);
        assert_eq!(CompressionRatio::NINETY_PERCENT.tokens_to_remove(0), 0);
    }

    #[test]
    fn display_format() {
        assert_eq!(CompressionRatio::FIFTY_PERCENT.to_string(), "50.0%");
    }

    #[test]
    fn from_str_fraction() {
        let r: CompressionRatio = "0.5"
            .parse()
            .unwrap_or_else(|e: InvalidCompressionRatio| panic!("{e}"));
        assert_eq!(r.as_f32(), 0.5);
    }

    #[test]
    fn from_str_percentage() {
        let r: CompressionRatio = "50%"
            .parse()
            .unwrap_or_else(|e: InvalidCompressionRatio| panic!("{e}"));
        assert_eq!(r.as_f32(), 0.5);
    }
}
