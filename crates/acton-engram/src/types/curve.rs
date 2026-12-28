use core::fmt;

/// The shape in which strength falls with age: a power that the age is raised
/// to.
///
/// At [`Curve::EXPONENTIAL`], a piece loses the same share of its strength for
/// every unit of age. Below it, strength drops fast and then levels off. Above
/// it, strength holds and then drops.
///
/// The curve also changes how long pieces last. To compare only the shape of
/// two curves, adjust the fade activity so that unused pieces last equally
/// long.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Curve(f64);

/// The error for a curve outside 0.1 to 10.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidCurve {
    /// The rejected value.
    pub value: f64,
}

impl fmt::Display for InvalidCurve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "curve {} is out of range; it must be from 0.1 to 10",
            self.value
        )
    }
}

impl core::error::Error for InvalidCurve {}

impl Curve {
    /// The plain exponential curve.
    pub const EXPONENTIAL: Self = Self(1.0);

    /// Makes a curve.
    ///
    /// The range is wide on purpose. It only keeps the math away from numbers
    /// too large to hold.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidCurve`] if the value isn't from 0.1 to 10.
    pub fn new(value: f64) -> Result<Self, InvalidCurve> {
        if (0.1..=10.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(InvalidCurve { value })
        }
    }

    /// Returns the value.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }
}

impl fmt::Display for Curve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<f64> for Curve {
    type Error = InvalidCurve;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_out_of_range_is_rejected() {
        for value in [0.0, 0.09, 10.1, -1.0, f64::NAN, f64::INFINITY] {
            assert!(Curve::new(value).is_err(), "{value} was accepted");
        }
        assert_eq!(Curve::new(1.0), Ok(Curve::EXPONENTIAL));
    }
}
