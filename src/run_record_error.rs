//! Errors from writing run records.

use std::fmt;
use std::path::PathBuf;

/// Why a run record could not be gathered or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunRecordError {
    /// A file could not be read, hashed or appended to.
    Io {
        /// The file involved.
        path: PathBuf,
        /// The kind of failure.
        kind: std::io::ErrorKind,
        /// The operating system's message.
        message: String,
    },
    /// A record could not be turned into JSON.
    Serialize {
        /// The serializer's message.
        message: String,
    },
    /// A model server did not describe its model.
    Server {
        /// The address asked.
        url: String,
        /// What went wrong.
        message: String,
    },
    /// A string was not a lowercase hex sha256 digest.
    InvalidDigest {
        /// The rejected string.
        value: String,
    },
    /// A string was not a run identifier.
    InvalidRunId {
        /// The rejected string.
        value: String,
        /// Why it was rejected.
        reason: String,
    },
}

impl RunRecordError {
    /// Builds an [`RunRecordError::Io`] from an I/O error at `path`.
    pub fn io(path: impl Into<PathBuf>, error: &std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl fmt::Display for RunRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                path,
                kind,
                message,
            } => write!(f, "I/O error at {}: {kind}: {message}", path.display()),
            Self::Serialize { message } => write!(f, "could not serialize run record: {message}"),
            Self::Server { url, message } => {
                write!(f, "could not describe the model at {url}: {message}")
            }
            Self::InvalidDigest { value } => {
                write!(
                    f,
                    "not a sha256 digest (64 lowercase hex characters): {value:?}"
                )
            }
            Self::InvalidRunId { value, reason } => {
                write!(f, "not a run id: {value:?}: {reason}")
            }
        }
    }
}

impl std::error::Error for RunRecordError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_error_names_the_file() {
        let error = std::io::Error::new(std::io::ErrorKind::NotFound, "gone");
        let message = RunRecordError::io("results/x.json", &error).to_string();
        assert!(message.contains("results/x.json"));
        assert!(message.contains("gone"));
    }

    #[test]
    fn digest_error_says_what_is_expected() {
        let message = RunRecordError::InvalidDigest {
            value: "abc".to_owned(),
        }
        .to_string();
        assert!(message.contains("64 lowercase hex"));
    }
}
