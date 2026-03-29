use std::fmt;
use std::path::PathBuf;

use crate::types::{PassageId, TokenIndex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SalienceError {
    ModelLoad {
        model_id: String,
        message: String,
    },
    TokenizerLoad {
        message: String,
    },
    ForwardPass {
        passage_id: PassageId,
        message: String,
    },
    LogitExtraction {
        passage_id: PassageId,
        token_index: TokenIndex,
        message: String,
    },
    Io {
        path: PathBuf,
        kind: std::io::ErrorKind,
        message: String,
    },
    DeviceUnavailable {
        requested: String,
        message: String,
    },
}

impl fmt::Display for SalienceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ModelLoad { model_id, message } => {
                write!(f, "failed to load model '{model_id}': {message}")
            }
            Self::TokenizerLoad { message } => {
                write!(f, "failed to load tokenizer: {message}")
            }
            Self::ForwardPass {
                passage_id,
                message,
            } => write!(f, "forward pass failed for {passage_id}: {message}"),
            Self::LogitExtraction {
                passage_id,
                token_index,
                message,
            } => write!(
                f,
                "logit extraction failed at token {token_index} in {passage_id}: {message}"
            ),
            Self::Io {
                path,
                kind,
                message,
            } => write!(f, "I/O error at {}: {kind}: {message}", path.display()),
            Self::DeviceUnavailable { requested, message } => {
                write!(f, "device '{requested}' unavailable: {message}")
            }
        }
    }
}

impl std::error::Error for SalienceError {}
