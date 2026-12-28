use core::fmt;

/// How alive a piece is.
///
/// A piece forms at [`Strength::FORMED`], falls over time, and rises when it
/// earns credit. Strength decides only whether a piece is still here, never
/// whether it matches a message.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Strength(f64);

/// The error for a strength that is negative or not finite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidStrength {
    /// The rejected value.
    pub value: f64,
}

impl fmt::Display for InvalidStrength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "strength {} is invalid; it must be a finite number that is at least 0",
            self.value
        )
    }
}

impl core::error::Error for InvalidStrength {}

impl Strength {
    /// The strength of every new piece.
    pub const FORMED: Self = Self(1.0);

    /// Makes a strength.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidStrength`] if the value isn't finite and at least 0.
    pub fn new(value: f64) -> Result<Self, InvalidStrength> {
        if value.is_finite() && value >= 0.0 {
            Ok(Self(value))
        } else {
            Err(InvalidStrength { value })
        }
    }

    /// Scales the strength by `share`, which must be from 0 to 1.
    pub(crate) fn scaled(self, share: f64) -> Self {
        Self(self.0 * share)
    }

    /// Returns the lower of the two.
    pub(crate) const fn at_most(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    /// Adds `more`, stopping at `ceiling`.
    pub(crate) fn raised(self, more: Self, ceiling: Self) -> Self {
        Self(self.0 + more.0).at_most(ceiling)
    }

    /// Returns the value.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }
}

impl fmt::Display for Strength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<f64> for Strength {
    type Error = InvalidStrength;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_or_infinite_strength_is_rejected() {
        for value in [-0.001, f64::INFINITY, f64::NAN] {
            assert!(Strength::new(value).is_err(), "{value} was accepted");
        }
        assert_eq!(Strength::new(0.0).map(Strength::as_f64), Ok(0.0));
    }
}
