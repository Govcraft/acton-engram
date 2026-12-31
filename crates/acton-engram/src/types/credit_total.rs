use core::fmt;

use super::Credit;

/// An amount of [`Credit`] added up over several uses, so it can be above 1.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct CreditTotal(f64);

/// The error for a credit total that is negative or not finite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidCreditTotal {
    /// The rejected value.
    pub value: f64,
}

impl fmt::Display for InvalidCreditTotal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "credit total {} is invalid; it must be a finite number that is at least 0",
            self.value
        )
    }
}

impl core::error::Error for InvalidCreditTotal {}

impl CreditTotal {
    /// No credit.
    pub const NONE: Self = Self(0.0);

    /// Makes a credit total.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidCreditTotal`] if the value isn't finite and at least 0.
    pub const fn new(value: f64) -> Result<Self, InvalidCreditTotal> {
        if value.is_finite() && value >= 0.0 {
            Ok(Self(value))
        } else {
            Err(InvalidCreditTotal { value })
        }
    }

    /// Adds one more credit, stopping at the highest finite total.
    pub(crate) fn plus(self, credit: Credit) -> Self {
        Self((self.0 + credit.as_f64()).min(f64::MAX))
    }

    /// Scales the total by `share`, which must be from 0 to 1.
    pub(crate) fn scaled(self, share: f64) -> Self {
        Self(self.0 * share)
    }

    /// Returns the value.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }
}

impl fmt::Display for CreditTotal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<f64> for CreditTotal {
    type Error = InvalidCreditTotal;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_or_infinite_total_is_rejected() {
        for value in [-0.001, f64::INFINITY, f64::NAN] {
            assert!(CreditTotal::new(value).is_err(), "{value} was accepted");
        }
        assert_eq!(CreditTotal::new(0.0), Ok(CreditTotal::NONE));
    }

    #[test]
    fn total_adds_up_and_stays_finite() {
        let two = CreditTotal::NONE.plus(Credit::FULL).plus(Credit::FULL);
        assert_eq!(CreditTotal::new(2.0), Ok(two));
        assert_eq!(CreditTotal(f64::MAX).plus(Credit::FULL).as_f64(), f64::MAX);
    }
}
