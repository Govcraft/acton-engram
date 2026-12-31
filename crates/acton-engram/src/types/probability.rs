use core::fmt;

/// The chance that a trace is needed to answer a message, from 0 to 1.
///
/// Each trace has its own chance. They don't add up to 1, because one answer
/// can need several traces or none.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Probability(f64);

/// The error for a probability outside 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidProbability {
    /// The rejected value.
    pub value: f64,
}

impl fmt::Display for InvalidProbability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "probability {} is out of range; it must be from 0 to 1",
            self.value
        )
    }
}

impl core::error::Error for InvalidProbability {}

impl Probability {
    /// No chance at all.
    pub const ZERO: Self = Self(0.0);

    /// Makes a probability.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidProbability`] if the value isn't from 0 to 1.
    pub const fn new(value: f64) -> Result<Self, InvalidProbability> {
        if value >= 0.0 && value <= 1.0 {
            Ok(Self(value))
        } else {
            Err(InvalidProbability { value })
        }
    }

    /// Returns `1 ÷ (1 + e^(−log_odds))`, which is from 0 to 1 for any number.
    pub(crate) fn logistic(log_odds: f64) -> Self {
        Self(1.0 / (1.0 + libm::exp(-log_odds)))
    }

    /// Makes a probability from a result that only rounding can push outside 0
    /// to 1.
    pub(crate) const fn clamped(value: f64) -> Self {
        Self(value.clamp(0.0, 1.0))
    }

    /// Returns the chance of this or of something else that has the chance
    /// `other`, if neither depends on the other.
    pub(crate) const fn or(self, other: f64) -> Self {
        Self::clamped(self.0 + (1.0 - self.0) * other)
    }

    /// Returns the value.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }
}

impl fmt::Display for Probability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<f64> for Probability {
    type Error = InvalidProbability;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_outside_0_to_1_are_rejected() {
        for value in [-0.001, 1.001, f64::INFINITY, f64::NAN] {
            assert!(Probability::new(value).is_err(), "{value} was accepted");
        }
        assert_eq!(Probability::new(0.0).map(Probability::as_f64), Ok(0.0));
        assert_eq!(Probability::new(1.0).map(Probability::as_f64), Ok(1.0));
    }
}
