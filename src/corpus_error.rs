use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorpusError {
    Io {
        path: PathBuf,
        kind: std::io::ErrorKind,
        message: String,
    },
    JsonParse {
        path: PathBuf,
        message: String,
    },
    EmptyCorpus,
    InsufficientSamples {
        requested: usize,
        available: usize,
    },
    InvalidPassage {
        squad_id: String,
        reason: String,
    },
    Download {
        url: String,
        message: String,
    },
}

impl fmt::Display for CorpusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                path,
                kind,
                message,
            } => write!(f, "I/O error at {}: {kind}: {message}", path.display()),
            Self::JsonParse { path, message } => {
                write!(f, "JSON parse error in {}: {message}", path.display())
            }
            Self::EmptyCorpus => write!(f, "corpus contains no answerable questions"),
            Self::InsufficientSamples {
                requested,
                available,
            } => write!(
                f,
                "requested {requested} samples but only {available} available"
            ),
            Self::InvalidPassage { squad_id, reason } => {
                write!(f, "invalid passage {squad_id}: {reason}")
            }
            Self::Download { url, message } => {
                write!(f, "download failed from {url}: {message}")
            }
        }
    }
}

impl std::error::Error for CorpusError {}
