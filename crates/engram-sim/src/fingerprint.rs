use std::fmt;

use crate::run::Run;

/// A short number that stands for everything in a run.
///
/// Two runs that differ anywhere, down to the last bit of a strength, almost
/// surely have different fingerprints. Comparing them shows whether two
/// machines agree without copying the whole run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint(u64);

impl Fingerprint {
    /// Works out the fingerprint of a run, using the FNV-1a hash.
    #[must_use]
    pub fn of(run: &Run) -> Self {
        // Rust prints a float with enough digits to tell it from any other.
        let changes = run.changes().map(|change| format!("{change:?}"));
        let recalls = run.recalls().map(|found| format!("{found:?}"));
        let hash = changes
            .chain(recalls)
            .flat_map(String::into_bytes)
            .fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            });
        Self(hash)
    }

    /// Returns the number.
    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}
