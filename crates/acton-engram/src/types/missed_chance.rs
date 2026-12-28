use core::fmt;

use super::Probability;

/// How much of a chance to help a piece had and didn't take, from 0 for none to
/// 1 for a certain one.
///
/// It is the [`Probability`] that recall gave the piece, multiplied by the share
/// of the answer that didn't depend on it. Work the share out by checking the
/// answer with and without the piece, not by asking the model that answered. An
/// answer that nobody checked says nothing, so it isn't a missed chance.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct MissedChance(f64);

/// The error for a missed chance outside 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InvalidMissedChance {
    /// The rejected value.
    pub value: f64,
}

impl fmt::Display for InvalidMissedChance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "missed chance {} is out of range; it must be from 0 to 1",
            self.value
        )
    }
}

impl core::error::Error for InvalidMissedChance {}

impl MissedChance {
    /// Nothing missed. It leaves a piece exactly as it was.
    pub const NONE: Self = Self(0.0);

    /// The piece was certain to be needed, and it wasn't.
    pub const FULL: Self = Self(1.0);

    /// Makes a missed chance.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidMissedChance`] if the value isn't from 0 to 1.
    pub fn new(value: f64) -> Result<Self, InvalidMissedChance> {
        if (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(InvalidMissedChance { value })
        }
    }

    /// Returns the value.
    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }
}

impl fmt::Display for MissedChance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<f64> for MissedChance {
    type Error = InvalidMissedChance;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// The missed chance of a piece that made no difference to the answer.
impl From<Probability> for MissedChance {
    fn from(probability: Probability) -> Self {
        Self(probability.as_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missed_chance_outside_its_range_is_rejected() {
        for value in [-0.001, 1.001, f64::NAN] {
            assert!(MissedChance::new(value).is_err(), "{value} was accepted");
        }
        assert_eq!(MissedChance::new(1.0), Ok(MissedChance::FULL));
    }
}
