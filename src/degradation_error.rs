use std::fmt;

use crate::types::PassageId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DegradationError {
    EmptyTokenList {
        passage_id: PassageId,
    },
    InvalidRemovalCount {
        requested: usize,
        available: usize,
        passage_id: PassageId,
    },
    DetokenizationFailed {
        passage_id: PassageId,
        message: String,
    },
}

impl fmt::Display for DegradationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTokenList { passage_id } => {
                write!(f, "empty token list for passage {passage_id}")
            }
            Self::InvalidRemovalCount {
                requested,
                available,
                passage_id,
            } => write!(
                f,
                "cannot remove {requested} tokens from {available} total in passage {passage_id}"
            ),
            Self::DetokenizationFailed {
                passage_id,
                message,
            } => write!(
                f,
                "detokenization failed for passage {passage_id}: {message}"
            ),
        }
    }
}

impl std::error::Error for DegradationError {}
