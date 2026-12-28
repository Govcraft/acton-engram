use std::error::Error;
use std::fmt;

use crate::error::SimError;
use crate::shadow::Disagreement;

/// The error for a seed that broke one of the memory's rules.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Failure {
    /// The run couldn't be played.
    Stopped(SimError),
    /// The same seed gave two different runs.
    NotRepeatable,
    /// Telling the memory to fade more often changed what happened.
    HeartbeatMattered,
    /// Saving the memory and loading it again changed what happened.
    ReloadMattered,
    /// The memory and the second model disagree.
    Disagreed(Box<Disagreement>),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped(error) => write!(f, "{error}"),
            Self::NotRepeatable => f.write_str("the same seed gave two different runs"),
            Self::HeartbeatMattered => f.write_str("a heartbeat changed what happened"),
            Self::ReloadMattered => {
                f.write_str("saving and loading the memory changed what happened")
            }
            Self::Disagreed(error) => write!(f, "{error}"),
        }
    }
}

impl Error for Failure {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Stopped(error) => Some(error),
            Self::Disagreed(error) => Some(error.as_ref()),
            Self::NotRepeatable | Self::HeartbeatMattered | Self::ReloadMattered => None,
        }
    }
}

impl From<SimError> for Failure {
    fn from(error: SimError) -> Self {
        Self::Stopped(error)
    }
}

impl From<Box<Disagreement>> for Failure {
    fn from(error: Box<Disagreement>) -> Self {
        Self::Disagreed(error)
    }
}
