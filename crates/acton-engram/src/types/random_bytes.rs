/// The ten random bytes that make one [`ExperienceId`](crate::ExperienceId)
/// unique.
///
/// The crate has no source of randomness, so the caller supplies these. Use
/// fresh bytes for every experience. A simulation takes them from a seeded
/// generator, which makes its IDs repeatable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RandomBytes([u8; Self::LEN]);

impl RandomBytes {
    /// How many bytes there are.
    pub const LEN: usize = 10;

    /// Wraps ten bytes that the caller drew at random.
    #[must_use]
    pub const fn new(bytes: [u8; Self::LEN]) -> Self {
        Self(bytes)
    }

    /// Returns the bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; Self::LEN] {
        &self.0
    }
}

impl From<[u8; Self::LEN]> for RandomBytes {
    fn from(bytes: [u8; Self::LEN]) -> Self {
        Self::new(bytes)
    }
}
