use std::fmt;

use serde::{Deserialize, Serialize};

/// Binary exact-match result after answer normalization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExactMatch(bool);

impl ExactMatch {
    pub fn new(matched: bool) -> Self {
        Self(matched)
    }

    pub fn is_match(self) -> bool {
        self.0
    }
}

impl fmt::Display for ExactMatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", if self.0 { "match" } else { "no match" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construction_and_access() {
        assert!(ExactMatch::new(true).is_match());
        assert!(!ExactMatch::new(false).is_match());
    }

    #[test]
    fn display_format() {
        assert_eq!(ExactMatch::new(true).to_string(), "match");
        assert_eq!(ExactMatch::new(false).to_string(), "no match");
    }
}
