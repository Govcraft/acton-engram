use std::fmt;
use std::path::PathBuf;

use crate::types::PassageId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvaluationError {
    Generation {
        passage_id: PassageId,
        message: String,
    },
    TokenizationFailed {
        message: String,
    },
    ModelNotLoaded {
        message: String,
    },
    Io {
        path: PathBuf,
        kind: std::io::ErrorKind,
        message: String,
    },
}

impl fmt::Display for EvaluationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Generation {
                passage_id,
                message,
            } => write!(f, "generation failed for {passage_id}: {message}"),
            Self::TokenizationFailed { message } => {
                write!(f, "tokenization failed: {message}")
            }
            Self::ModelNotLoaded { message } => write!(f, "model not loaded: {message}"),
            Self::Io {
                path,
                kind,
                message,
            } => write!(f, "I/O error at {}: {kind}: {message}", path.display()),
        }
    }
}

impl std::error::Error for EvaluationError {}
