use std::error::Error;
use std::fmt;

use acton_engram::{
    InvalidActivity, InvalidCreditTotal, InvalidEmbedding, InvalidEmbeddingLength, InvalidHops,
    InvalidId, InvalidMemoryText, InvalidProbability, InvalidRules, InvalidStrength, InvalidTime,
    InvalidViscosity, MemoryError, TooManyDetails, Unsettled,
};

/// Makes the error enum with a variant for each cause.
macro_rules! causes {
    ($($(#[$doc:meta])* $variant:ident($cause:ty),)*) => {
        /// The error for a replay that couldn't be played to its end.
        #[derive(Debug)]
        #[non_exhaustive]
        pub enum ReplayError {
            $($(#[$doc])* $variant($cause),)*
            /// Rules for the crate were asked of a version that doesn't use it.
            NotAnEngram,
        }

        impl fmt::Display for ReplayError {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $(Self::$variant(cause) => write!(f, "replay stopped: {cause}"),)*
                    Self::NotAnEngram => f.write_str(
                        "replay stopped: only a version of the kind engram has rules",
                    ),
                }
            }
        }

        impl Error for ReplayError {
            fn source(&self) -> Option<&(dyn Error + 'static)> {
                match self {
                    $(Self::$variant(cause) => Some(cause),)*
                    Self::NotAnEngram => None,
                }
            }
        }

        $(impl From<$cause> for ReplayError {
            fn from(cause: $cause) -> Self {
                Self::$variant(cause)
            }
        })*
    };
}

causes! {
    /// An amount of activity is invalid.
    Activity(InvalidActivity),
    /// A credit total in the rules is invalid.
    CreditTotal(InvalidCreditTotal),
    /// An embedding is invalid.
    Embedding(InvalidEmbedding),
    /// The embedding length is invalid.
    EmbeddingLength(InvalidEmbeddingLength),
    /// The number of hops is invalid.
    Hops(InvalidHops),
    /// The memory can't be given an ID.
    Id(InvalidId),
    /// A text is blank.
    Text(InvalidMemoryText),
    /// The least probability is invalid.
    Probability(InvalidProbability),
    /// The settings can't run a memory.
    Rules(InvalidRules),
    /// A strength is invalid.
    Strength(InvalidStrength),
    /// A time is invalid.
    Time(InvalidTime),
    /// A viscosity in the recording is invalid.
    Viscosity(InvalidViscosity),
    /// The memory refused a call.
    Memory(MemoryError),
    /// An engram has too many details.
    Engram(TooManyDetails),
    /// Nobody said what was used, or not in the expected form.
    Reply(std::io::Error),
    /// What woke couldn't be settled.
    Unsettled(Box<Unsettled>),
}

impl From<Unsettled> for ReplayError {
    fn from(cause: Unsettled) -> Self {
        Self::Unsettled(Box::new(cause))
    }
}
