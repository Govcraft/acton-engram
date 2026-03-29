use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScoringError {
    EmptyGroundTruth,
}

impl fmt::Display for ScoringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGroundTruth => write!(f, "ground truth answer is empty after normalization"),
        }
    }
}

impl std::error::Error for ScoringError {}
