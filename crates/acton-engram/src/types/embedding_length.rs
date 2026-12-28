use core::fmt;

/// How many numbers are in each embedding. Every embedding in a memory has the
/// same length, because only then can two be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EmbeddingLength(usize);

/// The error for an embedding length of zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidEmbeddingLength;

impl fmt::Display for InvalidEmbeddingLength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("embedding length is 0; use the length your embedding model produces")
    }
}

impl core::error::Error for InvalidEmbeddingLength {}

impl EmbeddingLength {
    /// Makes an embedding length.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidEmbeddingLength`] if the length is zero.
    pub const fn new(length: usize) -> Result<Self, InvalidEmbeddingLength> {
        if length == 0 {
            return Err(InvalidEmbeddingLength);
        }
        Ok(Self(length))
    }

    /// Returns the length.
    #[must_use]
    pub const fn as_usize(self) -> usize {
        self.0
    }
}

impl fmt::Display for EmbeddingLength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl TryFrom<usize> for EmbeddingLength {
    type Error = InvalidEmbeddingLength;

    fn try_from(length: usize) -> Result<Self, Self::Error> {
        Self::new(length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_length_is_rejected() {
        assert_eq!(EmbeddingLength::new(0), Err(InvalidEmbeddingLength));
    }
}
