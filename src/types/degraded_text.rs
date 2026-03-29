use std::fmt;

use serde::{Deserialize, Serialize};

/// Post-degradation passage text with tokens removed.
///
/// No validation beyond construction. Content may be garbled — that's the point.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DegradedText(String);

impl DegradedText {
    pub fn new(text: String) -> Self {
        Self(text)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl fmt::Display for DegradedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AsRef<str> for DegradedText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_any_string() {
        let dt = DegradedText::new(String::new());
        assert_eq!(dt.as_str(), "");

        let dt = DegradedText::new("garbled text here".to_owned());
        assert_eq!(dt.as_str(), "garbled text here");
    }
}
