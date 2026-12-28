use core::fmt;

use crate::types::{Activity, EmbeddingLength, EngramId, InvalidId, MemoryId, Time, TraceNumber};

/// The error for a call that a memory can't carry out. The memory is unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MemoryError {
    /// The time is earlier than one the memory has already seen.
    TimeWentBack {
        /// The latest time the memory has seen.
        latest: Time,
        /// The earlier time that was rejected.
        given: Time,
    },
    /// The activity is lower than one the memory has already seen.
    ActivityWentBack {
        /// The highest activity the memory has seen.
        latest: Activity,
        /// The lower activity that was rejected.
        given: Activity,
    },
    /// An embedding is a different length from the one in the rules.
    WrongEmbeddingLength {
        /// The length in the rules.
        expected: EmbeddingLength,
        /// The rejected length.
        actual: EmbeddingLength,
    },
    /// A detail would end before it formed, or at the same moment.
    AlreadyEnded {
        /// The detail's place in the new engram.
        detail: TraceNumber,
        /// The detail's end date.
        ends_at: Time,
        /// When the engram would have formed.
        now: Time,
    },
    /// Another engram has the same ID.
    DuplicateId {
        /// The ID.
        id: EngramId,
    },
    /// Something that woke in one memory was given to another.
    WrongMemory {
        /// The memory that it woke in.
        woke_in: MemoryId,
    },
    /// The engram can't be given an ID.
    Id(InvalidId),
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimeWentBack { latest, given } => write!(
                f,
                "time went back from {latest} to {given}; pass {latest} until the clock catches up"
            ),
            Self::ActivityWentBack { latest, given } => write!(
                f,
                "activity went back from {latest} to {given}; pass a running total that never falls"
            ),
            Self::WrongEmbeddingLength { expected, actual } => write!(
                f,
                "embedding has {actual} values but the rules expect {expected}; use the same embedding model for every text"
            ),
            Self::AlreadyEnded {
                detail,
                ends_at,
                now,
            } => write!(
                f,
                "detail {detail} ends at {ends_at}, which isn't after {now}; leave it out"
            ),
            Self::DuplicateId { id } => write!(
                f,
                "engram {id} already exists; pass new random bytes for every engram"
            ),
            Self::WrongMemory { woke_in } => write!(
                f,
                "this woke in {woke_in}, not here; give it to the memory it woke in"
            ),
            Self::Id(error) => write!(f, "engram can't be given an ID: {error}"),
        }
    }
}

impl core::error::Error for MemoryError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Id(error) => Some(error),
            Self::TimeWentBack { .. }
            | Self::ActivityWentBack { .. }
            | Self::WrongEmbeddingLength { .. }
            | Self::AlreadyEnded { .. }
            | Self::DuplicateId { .. }
            | Self::WrongMemory { .. } => None,
        }
    }
}

impl From<InvalidId> for MemoryError {
    fn from(error: InvalidId) -> Self {
        Self::Id(error)
    }
}
