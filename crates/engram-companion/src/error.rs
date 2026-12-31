use std::error::Error;
use std::fmt;

use acton_reactive::prelude::AskError;
use engram_actor::{AlreadyAlongside, Refused};
use engram_conversation::{InvalidMessage, Unheard};

use crate::senses::EmbedError;

/// The error for something that the companion couldn't do.
#[derive(Debug)]
#[non_exhaustive]
pub enum CompanionError {
    /// The message has no words or no speaker.
    Message(InvalidMessage),
    /// The texts couldn't be embedded.
    Embed(EmbedError),
    /// There wasn't one embedding for each text.
    Unheard(Unheard),
    /// There was no embedding for the question.
    NoEmbedding,
    /// The memory's actor didn't answer. What it was told may still have been
    /// carried out.
    Ask(AskError),
    /// The memory refused.
    Refused(Refused),
    /// An engram was already associated with something. That is a bug here.
    Alongside(AlreadyAlongside),
}

impl fmt::Display for CompanionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(error) => error.fmt(f),
            Self::Embed(error) => write!(f, "couldn't embed the text: {error}"),
            Self::Unheard(error) => error.fmt(f),
            Self::NoEmbedding => f.write_str(
                "Senses::embed returned nothing for the question; return one embedding for each text",
            ),
            Self::Ask(error) => write!(f, "the memory's actor didn't answer: {error}"),
            Self::Refused(error) => error.fmt(f),
            Self::Alongside(error) => error.fmt(f),
        }
    }
}

impl Error for CompanionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Message(error) => Some(error),
            Self::Embed(error) => Some(error.as_ref()),
            Self::Unheard(error) => Some(error),
            Self::NoEmbedding => None,
            Self::Ask(error) => Some(error),
            Self::Refused(error) => Some(error),
            Self::Alongside(error) => Some(error),
        }
    }
}

impl From<InvalidMessage> for CompanionError {
    fn from(error: InvalidMessage) -> Self {
        Self::Message(error)
    }
}

impl From<Unheard> for CompanionError {
    fn from(error: Unheard) -> Self {
        Self::Unheard(error)
    }
}

impl From<AskError> for CompanionError {
    fn from(error: AskError) -> Self {
        Self::Ask(error)
    }
}

impl From<Refused> for CompanionError {
    fn from(error: Refused) -> Self {
        Self::Refused(error)
    }
}

impl From<AlreadyAlongside> for CompanionError {
    fn from(error: AlreadyAlongside) -> Self {
        Self::Alongside(error)
    }
}
