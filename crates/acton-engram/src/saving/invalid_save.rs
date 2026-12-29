use core::fmt;

use super::VERSION;

/// The error for bytes that no memory can be loaded from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidSave {
    /// Another version of this crate saved the memory, in a form that this one
    /// can't read.
    Version {
        /// The version of the form it was saved in.
        found: u32,
    },
    /// Bytes are missing or have changed since the memory was saved.
    Damaged,
    /// The bytes are as they were written, but they don't describe a memory.
    Impossible {
        /// What is wrong with them.
        what: &'static str,
    },
    /// Something awake was saved with the memory, and [`Memory::load`] would
    /// lose it. [`Memory::load_with`] gives it back.
    ///
    /// [`Memory::load`]: crate::Memory::load
    /// [`Memory::load_with`]: crate::Memory::load_with
    Awake,
}

impl fmt::Display for InvalidSave {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version { found } => write!(
                f,
                "the memory was saved in form {found}, and this version of acton-engram reads form {VERSION}; load it with the version that saved it"
            ),
            Self::Damaged => f.write_str(
                "the saved memory is cut off or has changed since it was saved; use another copy",
            ),
            Self::Impossible { what } => write!(
                f,
                "the saved memory can't be right: {what}; use bytes that Memory::save made"
            ),
            Self::Awake => f.write_str(
                "something awake was saved with the memory; use Memory::load_with, which gives it back",
            ),
        }
    }
}

impl core::error::Error for InvalidSave {}
