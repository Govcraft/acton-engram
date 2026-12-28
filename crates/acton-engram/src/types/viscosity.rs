use core::fmt;

/// How slowly a trace fades. Doubling it makes an unused trace last twice as
/// long.
///
/// This is a coefficient, not a level. A caller that asks a model to pick from
/// a list of levels keeps its own table from levels to coefficients.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Viscosity(f64);

/// The error for a viscosity that isn't finite and above 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidViscosity {
    /// The rejected value.
    pub value: f64,
}

impl fmt::Display for InvalidViscosity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "viscosity {} is invalid; it must be a finite number above 0",
            self.value
        )
    }
}

impl core::error::Error for InvalidViscosity {}

impl Viscosity {
    /// The viscosity at which a trace fades at the rate the rules set.
    pub const NORMAL: Self = Self(1.0);

    /// Makes a viscosity.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidViscosity`] if the value isn't finite and above 0.
    pub fn new(value: f64) -> Result<Self, InvalidViscosity> {
        if value.is_finite() && value > 0.0 {
            Ok(Self(value))
        } else {
            Err(InvalidViscosity { value })
        }
    }

    /// Returns the higher of the two. An association lasts as long as whichever
    /// of its ends fades more slowly, so that the way to a trace isn't lost
    /// before the trace is.
    pub(crate) const fn thicker(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }

    /// Returns the value.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }
}

impl fmt::Display for Viscosity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<f64> for Viscosity {
    type Error = InvalidViscosity;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viscosity_must_be_finite_and_above_zero() {
        for value in [0.0, -1.0, f64::INFINITY, f64::NAN] {
            assert!(Viscosity::new(value).is_err(), "{value} was accepted");
        }
        assert!(Viscosity::new(f64::MIN_POSITIVE).is_ok());
    }
}
