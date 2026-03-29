use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnalysisError {
    InsufficientData {
        context: String,
        count: usize,
        minimum: usize,
    },
    NumericalError {
        operation: String,
        message: String,
    },
    Io {
        path: PathBuf,
        kind: std::io::ErrorKind,
        message: String,
    },
}

impl fmt::Display for AnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientData {
                context,
                count,
                minimum,
            } => write!(
                f,
                "insufficient data for {context}: {count} samples, need at least {minimum}"
            ),
            Self::NumericalError { operation, message } => {
                write!(f, "numerical error in {operation}: {message}")
            }
            Self::Io {
                path,
                kind,
                message,
            } => write!(f, "I/O error at {}: {kind}: {message}", path.display()),
        }
    }
}

impl std::error::Error for AnalysisError {}
