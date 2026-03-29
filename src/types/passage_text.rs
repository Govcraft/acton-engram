use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Raw, undegraded passage text from the corpus.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PassageText(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidPassageText {
    Empty,
}

impl fmt::Display for InvalidPassageText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "passage text cannot be empty"),
        }
    }
}

impl std::error::Error for InvalidPassageText {}

impl PassageText {
    pub fn new(text: String) -> Result<Self, InvalidPassageText> {
        if text.trim().is_empty() {
            return Err(InvalidPassageText::Empty);
        }
        Ok(Self(text))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_inner(self) -> String {
        self.0
    }
}

impl fmt::Display for PassageText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl AsRef<str> for PassageText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl FromStr for PassageText {
    type Err = InvalidPassageText;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_construction() {
        assert!(PassageText::new("hello".to_owned()).is_ok());
    }

    #[test]
    fn rejects_empty() {
        assert!(matches!(
            PassageText::new(String::new()),
            Err(InvalidPassageText::Empty)
        ));
        assert!(matches!(
            PassageText::new("   ".to_owned()),
            Err(InvalidPassageText::Empty)
        ));
    }

    #[test]
    fn as_str_returns_content() {
        let pt = PassageText::new("test passage".to_owned()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(pt.as_str(), "test passage");
    }
}
