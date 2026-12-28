use core::fmt;

/// A trace's place in its engram. The gist is 0, and the details follow in
/// order.
///
/// A number is never reused, so it still names the same trace after others
/// have fallen silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TraceNumber(u16);

impl TraceNumber {
    /// The number of every gist.
    pub const GIST: Self = Self(0);

    /// Makes a trace number.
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

impl fmt::Display for TraceNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<u16> for TraceNumber {
    fn from(number: u16) -> Self {
        Self::new(number)
    }
}
