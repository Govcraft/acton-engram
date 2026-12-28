use core::fmt;

/// A number of tokens: what a text costs, or what a recall may spend.
///
/// The caller counts tokens, because the count depends on the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct TokenCount(u32);

impl TokenCount {
    /// No tokens.
    pub const ZERO: Self = Self(0);

    /// Makes a token count.
    #[must_use]
    pub const fn new(tokens: u32) -> Self {
        Self(tokens)
    }

    /// Returns the number of tokens.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    /// Adds two counts, or returns `None` if the total is too large to hold.
    #[must_use]
    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    /// Adds two counts, stopping at the largest count that can be held.
    #[must_use]
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }

    /// Takes `cost` away, or returns `None` if there isn't enough left.
    #[must_use]
    pub fn checked_sub(self, cost: Self) -> Option<Self> {
        self.0.checked_sub(cost.0).map(Self)
    }
}

impl fmt::Display for TokenCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} tokens", self.0)
    }
}

impl From<u32> for TokenCount {
    fn from(tokens: u32) -> Self {
        Self::new(tokens)
    }
}

impl From<TokenCount> for u32 {
    fn from(count: TokenCount) -> Self {
        count.0
    }
}
