use core::fmt;

use crate::types::{
    Activity, EmbeddingLength, ExperienceId, InvalidExperienceId, PieceNumber, Time,
};

/// The error for a call that a memory can't carry out. The memory is unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EngramError {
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
    /// A piece would end before it formed, or at the same moment.
    AlreadyEnded {
        /// The piece's place in the new experience.
        piece: PieceNumber,
        /// The piece's end date.
        ends_at: Time,
        /// When the experience would have formed.
        now: Time,
    },
    /// Another experience has the same ID.
    DuplicateId {
        /// The ID.
        id: ExperienceId,
    },
    /// The experience can't be given an ID.
    Id(InvalidExperienceId),
}

impl fmt::Display for EngramError {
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
                piece,
                ends_at,
                now,
            } => write!(
                f,
                "piece {piece} ends at {ends_at}, which isn't after {now}; leave it out"
            ),
            Self::DuplicateId { id } => write!(
                f,
                "experience {id} already exists; pass new random bytes for every experience"
            ),
            Self::Id(error) => write!(f, "experience can't be given an ID: {error}"),
        }
    }
}

impl core::error::Error for EngramError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Id(error) => Some(error),
            Self::TimeWentBack { .. }
            | Self::ActivityWentBack { .. }
            | Self::WrongEmbeddingLength { .. }
            | Self::AlreadyEnded { .. }
            | Self::DuplicateId { .. } => None,
        }
    }
}

impl From<InvalidExperienceId> for EngramError {
    fn from(error: InvalidExperienceId) -> Self {
        Self::Id(error)
    }
}
