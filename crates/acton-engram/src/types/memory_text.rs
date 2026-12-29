use alloc::string::String;
use core::fmt;
use core::str::FromStr;

/// The text of a trace. It is never blank.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MemoryText(String);

/// The error for text with nothing in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidMemoryText;

impl fmt::Display for InvalidMemoryText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("memory text is blank; write what should be remembered, or leave the trace out")
    }
}

impl core::error::Error for InvalidMemoryText {}

impl MemoryText {
    /// Wraps text, exactly as written.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidMemoryText`] if the text is empty or only whitespace.
    pub fn new(text: impl Into<String>) -> Result<Self, InvalidMemoryText> {
        let text = text.into();
        if text.trim().is_empty() {
            return Err(InvalidMemoryText);
        }
        Ok(Self(text))
    }

    /// Stands in for words that are gone for good.
    pub(crate) fn lost() -> Self {
        Self(String::from("[forgotten]"))
    }

    /// Returns the text.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for MemoryText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl AsRef<str> for MemoryText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for MemoryText {
    type Error = InvalidMemoryText;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::new(text)
    }
}

impl FromStr for MemoryText {
    type Err = InvalidMemoryText;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_text_is_rejected() {
        assert_eq!(MemoryText::new(""), Err(InvalidMemoryText));
        assert_eq!(MemoryText::new(" \n\t"), Err(InvalidMemoryText));
    }

    #[test]
    fn text_is_kept_exactly_as_written() {
        let text = MemoryText::new(" 5 mg, twice a day ");
        assert_eq!(
            text.as_ref().map(MemoryText::as_str),
            Ok(" 5 mg, twice a day ")
        );
    }
}
