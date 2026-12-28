use core::fmt;

use crate::types::Strength;

/// The error for a setting that can't run a memory.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum InvalidRules {
    /// The fade activity is 0, so everything would be gone at once.
    NoFadeActivity,
    /// The recent credit that halves the boost is 0, so nothing could ever be
    /// strengthened.
    NoHalvingCredit,
    /// The floor isn't between nothing and the strength of a new piece.
    Floor {
        /// The rejected floor.
        floor: Strength,
    },
    /// The ceiling is below the strength of a new piece.
    Ceiling {
        /// The rejected ceiling.
        ceiling: Strength,
    },
    /// The slope isn't finite and above 0.
    Slope {
        /// The rejected slope.
        slope: f64,
    },
    /// The middle isn't finite.
    Middle {
        /// The rejected middle.
        middle: f64,
    },
}

impl fmt::Display for InvalidRules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFadeActivity => f.write_str("fade_activity is 0; it must be above 0"),
            Self::NoHalvingCredit => f.write_str("boost_halves_at is 0; it must be above 0"),
            Self::Floor { floor } => write!(
                f,
                "floor {floor} is invalid; it must be above 0 and below {}, or pieces would never fade or never form",
                Strength::FORMED
            ),
            Self::Ceiling { ceiling } => write!(
                f,
                "ceiling {ceiling} is too low; it must be at least {}, the strength of a new piece",
                Strength::FORMED
            ),
            Self::Slope { slope } => write!(
                f,
                "slope {slope} is invalid; it must be finite and above 0, so that closer matches are more likely"
            ),
            Self::Middle { middle } => {
                write!(f, "middle {middle} is invalid; it must be a finite number")
            }
        }
    }
}

impl core::error::Error for InvalidRules {}
