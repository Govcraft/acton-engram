use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use acton_engram::{MemoryError, TraceId};

use crate::senses::NoRandomness;
use crate::types::{InvalidTicket, Ticket};

/// The error for a message that the actor couldn't carry out.
///
/// Except for [`Refused::Journal`] and [`Refused::Crashed`], it means that the
/// memory didn't change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// The memory refused.
    Memory(MemoryError),
    /// The ticket isn't one of this memory's, or it was dropped because there
    /// were too many newer ones.
    NoSuchTicket {
        /// The ticket.
        ticket: Ticket,
    },
    /// The ticket was used before. Nothing is credited twice.
    AlreadySettled {
        /// The ticket.
        ticket: Ticket,
    },
    /// An engram was to be formed alongside a waking that isn't settled yet.
    NotSettled {
        /// The ticket.
        ticket: Ticket,
    },
    /// A verdict was given on a trace that didn't wake.
    DidNotWake {
        /// The trace.
        trace: TraceId,
    },
    /// A ticket couldn't be made.
    Ticket(InvalidTicket),
    /// There were no random bytes to make an ID with.
    NoRandomness(NoRandomness),
    /// The journal couldn't be read or written. If the message would have
    /// changed the memory, the change may or may not have been saved. The next
    /// message opens the journal again.
    Journal(JournalError),
    /// Something panicked, which is a bug. The next message rebuilds the memory
    /// from its journal.
    Crashed,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Memory(error) => error.fmt(f),
            Self::NoSuchTicket { ticket } => write!(
                f,
                "there is no {ticket} here; settle sooner, keep more tickets, or check that it belongs to this memory"
            ),
            Self::AlreadySettled { ticket } => {
                write!(f, "{ticket} is already settled; wake again for a new one")
            }
            Self::NotSettled { ticket } => write!(
                f,
                "{ticket} isn't settled yet; settle it before forming an engram alongside it"
            ),
            Self::DidNotWake { trace } => write!(
                f,
                "{trace} didn't wake for this ticket; judge only the traces that came with it"
            ),
            Self::Ticket(error) => error.fmt(f),
            Self::NoRandomness(error) => error.fmt(f),
            Self::Journal(error) => error.fmt(f),
            Self::Crashed => f.write_str(
                "the memory's actor panicked; send the message again, and report the bug",
            ),
        }
    }
}

impl std::error::Error for Refused {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Memory(error) => Some(error),
            Self::Ticket(error) => Some(error),
            Self::NoRandomness(error) => Some(error),
            Self::Journal(error) => Some(error),
            Self::NoSuchTicket { .. }
            | Self::AlreadySettled { .. }
            | Self::NotSettled { .. }
            | Self::DidNotWake { .. }
            | Self::Crashed => None,
        }
    }
}

impl From<MemoryError> for Refused {
    fn from(error: MemoryError) -> Self {
        Self::Memory(error)
    }
}

impl From<InvalidTicket> for Refused {
    fn from(error: InvalidTicket) -> Self {
        Self::Ticket(error)
    }
}

impl From<NoRandomness> for Refused {
    fn from(error: NoRandomness) -> Self {
        Self::NoRandomness(error)
    }
}

impl From<JournalError> for Refused {
    fn from(error: JournalError) -> Self {
        Self::Journal(error)
    }
}

/// The error for a journal that can't be used.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum JournalError {
    /// The operating system refused to read or write a file.
    File {
        /// The file.
        path: PathBuf,
        /// What kind of problem it was.
        kind: io::ErrorKind,
        /// What the operating system said.
        detail: String,
    },
    /// Another actor has the journal open.
    InUse {
        /// The journal.
        path: PathBuf,
    },
    /// The memory was made with other settings.
    OtherSettings {
        /// The journal.
        path: PathBuf,
    },
    /// A line can't be read.
    Unreadable {
        /// The journal.
        path: PathBuf,
        /// The line, counted from 1.
        line: usize,
        /// What is wrong with it.
        detail: String,
    },
    /// Replaying the calls before a line gave other results than the first
    /// time.
    Diverged {
        /// The journal.
        path: PathBuf,
        /// The line, counted from 1.
        line: usize,
    },
}

impl JournalError {
    pub(crate) fn file(path: &Path, error: &io::Error) -> Self {
        Self::File {
            path: path.to_owned(),
            kind: error.kind(),
            detail: error.to_string(),
        }
    }

    pub(crate) fn unreadable(path: &Path, line: usize, error: &dyn std::error::Error) -> Self {
        Self::Unreadable {
            path: path.to_owned(),
            line,
            detail: error.to_string(),
        }
    }
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File { path, detail, .. } => {
                write!(f, "couldn't use {}: {detail}", path.display())
            }
            Self::InUse { path } => write!(
                f,
                "another actor has {} open; send messages to that one, or give this memory its own path",
                path.display()
            ),
            Self::OtherSettings { path } => write!(
                f,
                "the memory in {} was made with other settings; use those, or start a new memory",
                path.display()
            ),
            Self::Unreadable { path, line, detail } => write!(
                f,
                "line {line} of {} can't be read: {detail}; restore the file from a copy",
                path.display()
            ),
            Self::Diverged { path, line } => write!(
                f,
                "the calls before line {line} of {} no longer give the results they gave when they were recorded; open it with the version of acton-engram that recorded it, or restore the file if it was edited",
                path.display()
            ),
        }
    }
}

impl std::error::Error for JournalError {}
