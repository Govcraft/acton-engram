use std::fmt;

use serde::{Deserialize, Serialize};

/// Zero-based position of a token in a tokenized sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TokenIndex(usize);

impl TokenIndex {
    pub fn new(index: usize) -> Self {
        Self(index)
    }

    pub fn as_usize(self) -> usize {
        self.0
    }
}

impl fmt::Display for TokenIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construction_and_access() {
        let idx = TokenIndex::new(42);
        assert_eq!(idx.as_usize(), 42);
    }

    #[test]
    fn ordering() {
        let a = TokenIndex::new(1);
        let b = TokenIndex::new(5);
        assert!(a < b);
    }
}
