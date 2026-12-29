use std::error::Error;
use std::fmt;

use acton_engram::{
    InvalidActivity, InvalidCreditTotal, InvalidEmbedding, InvalidEmbeddingLength, InvalidHops,
    InvalidId, InvalidMemoryText, InvalidProbability, InvalidRules, InvalidSave, InvalidStrength,
    InvalidTime, InvalidViscosity, MemoryError, TooManyDetails,
};

/// The error for a run that couldn't be played to its end.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum SimError {
    /// A strength in the rules is invalid.
    Strength(InvalidStrength),
    /// A credit total in the rules is invalid.
    CreditTotal(InvalidCreditTotal),
    /// The least probability in the rules is invalid.
    Probability(InvalidProbability),
    /// The embedding length in the rules is invalid.
    EmbeddingLength(InvalidEmbeddingLength),
    /// A viscosity level is invalid.
    Viscosity(InvalidViscosity),
    /// The rules can't run a memory.
    Rules(InvalidRules),
    /// The start time is invalid.
    Time(InvalidTime),
    /// An amount of activity is invalid.
    Activity(InvalidActivity),
    /// A made-up text is blank.
    Text(InvalidMemoryText),
    /// A made-up embedding is invalid.
    Embedding(InvalidEmbedding),
    /// A made-up engram has too many details.
    Engram(TooManyDetails),
    /// The number of hops in the rules is invalid.
    Hops(InvalidHops),
    /// The memory can't be given an ID.
    Id(InvalidId),
    /// A saved memory couldn't be loaded.
    Save(InvalidSave),
    /// A saved memory came back without what was awake.
    NotReloaded,
    /// The memory refused a call that the script expected to work.
    Memory(MemoryError),
}

impl SimError {
    fn cause(&self) -> Option<&(dyn Error + 'static)> {
        Some(match self {
            Self::Strength(error) => error,
            Self::CreditTotal(error) => error,
            Self::Probability(error) => error,
            Self::EmbeddingLength(error) => error,
            Self::Viscosity(error) => error,
            Self::Rules(error) => error,
            Self::Time(error) => error,
            Self::Activity(error) => error,
            Self::Text(error) => error,
            Self::Embedding(error) => error,
            Self::Engram(error) => error,
            Self::Hops(error) => error,
            Self::Id(error) => error,
            Self::Save(error) => error,
            Self::Memory(error) => error,
            Self::NotReloaded => return None,
        })
    }
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.cause() {
            Some(cause) => write!(f, "simulation stopped: {cause}"),
            None => f.write_str("simulation stopped: what was awake didn't come back"),
        }
    }
}

impl Error for SimError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.cause()
    }
}

impl From<InvalidStrength> for SimError {
    fn from(error: InvalidStrength) -> Self {
        Self::Strength(error)
    }
}

impl From<InvalidCreditTotal> for SimError {
    fn from(error: InvalidCreditTotal) -> Self {
        Self::CreditTotal(error)
    }
}

impl From<InvalidProbability> for SimError {
    fn from(error: InvalidProbability) -> Self {
        Self::Probability(error)
    }
}

impl From<InvalidEmbeddingLength> for SimError {
    fn from(error: InvalidEmbeddingLength) -> Self {
        Self::EmbeddingLength(error)
    }
}

impl From<InvalidViscosity> for SimError {
    fn from(error: InvalidViscosity) -> Self {
        Self::Viscosity(error)
    }
}

impl From<InvalidRules> for SimError {
    fn from(error: InvalidRules) -> Self {
        Self::Rules(error)
    }
}

impl From<InvalidTime> for SimError {
    fn from(error: InvalidTime) -> Self {
        Self::Time(error)
    }
}

impl From<InvalidActivity> for SimError {
    fn from(error: InvalidActivity) -> Self {
        Self::Activity(error)
    }
}

impl From<InvalidMemoryText> for SimError {
    fn from(error: InvalidMemoryText) -> Self {
        Self::Text(error)
    }
}

impl From<InvalidEmbedding> for SimError {
    fn from(error: InvalidEmbedding) -> Self {
        Self::Embedding(error)
    }
}

impl From<TooManyDetails> for SimError {
    fn from(error: TooManyDetails) -> Self {
        Self::Engram(error)
    }
}

impl From<InvalidHops> for SimError {
    fn from(error: InvalidHops) -> Self {
        Self::Hops(error)
    }
}

impl From<InvalidId> for SimError {
    fn from(error: InvalidId) -> Self {
        Self::Id(error)
    }
}

impl From<InvalidSave> for SimError {
    fn from(error: InvalidSave) -> Self {
        Self::Save(error)
    }
}

impl From<MemoryError> for SimError {
    fn from(error: MemoryError) -> Self {
        Self::Memory(error)
    }
}
