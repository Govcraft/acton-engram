use core::fmt;

use super::Probability;

/// How much of the boost a trace earns, from 0 for none to 1 for all of it.
///
/// The simplest credit is the [`Probability`] that waking gave the trace. The
/// caller can raise or lower it after checking the answer.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Credit(f64);

/// The error for a credit outside 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidCredit {
    /// The rejected value.
    pub value: f64,
}

impl fmt::Display for InvalidCredit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "credit {} is out of range; it must be from 0 to 1",
            self.value
        )
    }
}

impl core::error::Error for InvalidCredit {}

impl Credit {
    /// No credit. It leaves a trace exactly as it was.
    pub const NONE: Self = Self(0.0);

    /// All of the boost.
    pub const FULL: Self = Self(1.0);

    /// Makes a credit.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidCredit`] if the value isn't from 0 to 1.
    pub fn new(value: f64) -> Result<Self, InvalidCredit> {
        if (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(InvalidCredit { value })
        }
    }

    /// Returns the credit for two traces that earned it together.
    pub(crate) fn jointly(self, other: Self) -> Self {
        Self(self.0 * other.0)
    }

    /// Returns the value.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }
}

impl fmt::Display for Credit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<f64> for Credit {
    type Error = InvalidCredit;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Probability> for Credit {
    fn from(probability: Probability) -> Self {
        Self(probability.as_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_outside_0_to_1_are_rejected() {
        for value in [-0.001, 1.001, f64::INFINITY, f64::NAN] {
            assert!(Credit::new(value).is_err(), "{value} was accepted");
        }
        assert_eq!(Credit::new(0.0).map(Credit::as_f64), Ok(0.0));
        assert_eq!(Credit::new(1.0).map(Credit::as_f64), Ok(1.0));
    }
}
