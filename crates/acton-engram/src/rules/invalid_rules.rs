use core::fmt;

use crate::types::Strength;

/// The error for a setting that can't run a memory.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum InvalidRules {
    /// A setting for how traces fade can't work.
    Traces(InvalidFading),
    /// A setting for how associations fade can't work.
    Associations(InvalidFading),
    /// Associations could pass on more waking than they got.
    AssociationCeiling {
        /// The rejected ceiling.
        ceiling: Strength,
    },
    /// A setting for how likely traces are to match can't work.
    TraceMatching(InvalidMatching),
    /// A setting for how likely situations are to match can't work.
    SituationMatching(InvalidMatching),
    /// The ease isn't finite and at least 0.
    Ease {
        /// The rejected ease.
        ease: f64,
    },
    /// The thrift isn't finite and at least 0.
    Thrift {
        /// The rejected thrift.
        thrift: f64,
    },
}

/// The error for a setting with which nothing could match properly.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum InvalidMatching {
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
    /// The usual similarity of rivals isn't finite.
    Usual {
        /// The rejected similarity.
        usual: f64,
    },
    /// The usual spread of rivals isn't finite and above 0.
    UsualSpread {
        /// The rejected spread.
        usual_spread: f64,
    },
}

/// The error for a setting with which nothing could fade properly.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum InvalidFading {
    /// The fade activity is 0, so everything would be gone at once.
    NoFadeActivity,
    /// The recent credit that halves the boost is 0, so nothing could ever be
    /// strengthened.
    NoHalvingCredit,
    /// The floor isn't between nothing and the strength at the start.
    Floor {
        /// The rejected floor.
        floor: Strength,
        /// The strength at the start.
        formed: Strength,
    },
    /// The ceiling is below the strength at the start.
    Ceiling {
        /// The rejected ceiling.
        ceiling: Strength,
        /// The strength at the start.
        formed: Strength,
    },
}

impl fmt::Display for InvalidRules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Traces(error) => write!(f, "settings for traces: {error}"),
            Self::Associations(error) => write!(f, "settings for associations: {error}"),
            Self::AssociationCeiling { ceiling } => write!(
                f,
                "settings for associations: ceiling {ceiling} is too high; it must be at most {}, or waking would grow as it spreads",
                Strength::ONE
            ),
            Self::TraceMatching(error) => write!(f, "settings for matching traces: {error}"),
            Self::SituationMatching(error) => {
                write!(f, "settings for matching situations: {error}")
            }
            Self::Ease { ease } => write!(
                f,
                "ease {ease} is invalid; it must be finite and at least 0, so that stronger traces never wake less easily"
            ),
            Self::Thrift { thrift } => write!(
                f,
                "thrift {thrift} is invalid; it must be finite and at least 0, so that a trace never gains from costing more"
            ),
        }
    }
}

impl fmt::Display for InvalidMatching {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Slope { slope } => write!(
                f,
                "slope {slope} is invalid; it must be finite and above 0, so that closer matches are more likely"
            ),
            Self::Middle { middle } => {
                write!(f, "middle {middle} is invalid; it must be a finite number")
            }
            Self::Usual { usual } => {
                write!(f, "usual {usual} is invalid; it must be a finite number")
            }
            Self::UsualSpread { usual_spread } => write!(
                f,
                "usual_spread {usual_spread} is invalid; it must be finite and above 0, so that matches can be told apart"
            ),
        }
    }
}

impl fmt::Display for InvalidFading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFadeActivity => f.write_str("fade_activity is 0; it must be above 0"),
            Self::NoHalvingCredit => f.write_str("boost_halves_at is 0; it must be above 0"),
            Self::Floor { floor, formed } => write!(
                f,
                "floor {floor} is invalid; it must be above 0 and below formed, which is {formed}"
            ),
            Self::Ceiling { ceiling, formed } => write!(
                f,
                "ceiling {ceiling} is too low; it must be at least formed, which is {formed}"
            ),
        }
    }
}

impl core::error::Error for InvalidRules {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Traces(error) | Self::Associations(error) => Some(error),
            Self::TraceMatching(error) | Self::SituationMatching(error) => Some(error),
            Self::AssociationCeiling { .. } | Self::Ease { .. } | Self::Thrift { .. } => None,
        }
    }
}

impl core::error::Error for InvalidFading {}

impl core::error::Error for InvalidMatching {}
