use core::fmt;

/// Why a piece is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FadeReason {
    /// Its strength fell to the floor.
    TooFaint,
    /// It reached the date it stopped being true.
    EndDate,
}

impl fmt::Display for FadeReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooFaint => "too faint",
            Self::EndDate => "reached its end date",
        })
    }
}
