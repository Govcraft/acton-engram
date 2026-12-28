use core::fmt;

/// A piece's place in its experience, counting from 0.
///
/// A number is never reused, so it still names the same piece after other
/// pieces have faded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PieceNumber(u16);

impl PieceNumber {
    /// Makes a piece number.
    #[must_use]
    pub const fn new(number: u16) -> Self {
        Self(number)
    }

    /// Returns the number.
    #[must_use]
    pub const fn as_u16(self) -> u16 {
        self.0
    }
}

impl fmt::Display for PieceNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<u16> for PieceNumber {
    fn from(number: u16) -> Self {
        Self::new(number)
    }
}
