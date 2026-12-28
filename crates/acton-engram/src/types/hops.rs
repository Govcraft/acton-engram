use core::fmt;

/// How many associations waking can cross, one after another, from 0 to
/// [`Hops::MAX`].
///
/// At 0, a trace wakes only if a cue matches it. At 1, it also wakes when a
/// trace that it is associated with matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Hops(u8);

/// The error for more hops than waking can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidHops {
    /// The rejected number.
    pub value: u8,
}

impl fmt::Display for InvalidHops {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} hops are too many; use at most {}, because waking everything helps nobody",
            self.value,
            Hops::MAX
        )
    }
}

impl core::error::Error for InvalidHops {}

impl Hops {
    /// Waking doesn't spread.
    pub const NONE: Self = Self(0);

    /// The most hops.
    pub const MAX: Self = Self(8);

    /// Makes a number of hops.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidHops`] if there are more than [`Hops::MAX`].
    pub const fn new(value: u8) -> Result<Self, InvalidHops> {
        if value <= Self::MAX.0 {
            Ok(Self(value))
        } else {
            Err(InvalidHops { value })
        }
    }

    /// Returns the number.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self.0
    }
}

impl fmt::Display for Hops {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<u8> for Hops {
    type Error = InvalidHops;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_than_8_hops_are_rejected() {
        assert_eq!(Hops::new(8), Ok(Hops::MAX));
        assert_eq!(Hops::new(9), Err(InvalidHops { value: 9 }));
    }
}
