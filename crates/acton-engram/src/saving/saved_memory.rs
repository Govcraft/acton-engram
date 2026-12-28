use alloc::vec::Vec;
use core::fmt;

use super::{InvalidSave, Reader, VERSION, Writer, checksum};

/// A whole memory as bytes, to be kept somewhere and [loaded] later.
///
/// **The bytes hold the words of every trace that still has them, and they
/// aren't encrypted.** That dormant text can't be read is a rule about this
/// crate's functions. It can't protect a file from someone who opens it, so
/// store the bytes as carefully as you would the text.
///
/// Saving the same memory gives the same bytes every time, on every machine.
///
/// [loaded]: crate::Memory::load
#[derive(Clone, PartialEq, Eq)]
pub struct SavedMemory(Vec<u8>);

impl fmt::Debug for SavedMemory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SavedMemory({} bytes)", self.0.len())
    }
}

impl SavedMemory {
    /// Wraps bytes that were kept somewhere. [`Memory::load`] checks them.
    ///
    /// [`Memory::load`]: crate::Memory::load
    #[must_use]
    pub const fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Returns the bytes.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    /// Gives the bytes away.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    /// Puts a version before what `write` writes, and a checksum after it.
    pub(crate) fn seal(write: impl FnOnce(&mut Writer)) -> Self {
        let mut writer = Writer::new();
        writer.u32(VERSION);
        write(&mut writer);
        let mut bytes = writer.into_bytes();
        let sum = checksum(&bytes);
        bytes.extend(sum.to_le_bytes());
        Self(bytes)
    }

    /// Checks the version and the checksum, and returns what is between them.
    pub(crate) fn open(&self) -> Result<Reader<'_>, InvalidSave> {
        let (version, _) = self.0.split_first_chunk().ok_or(InvalidSave::Damaged)?;
        let found = u32::from_le_bytes(*version);
        if found != VERSION {
            return Err(InvalidSave::Version { found });
        }
        let (sealed, sum) = self.0.split_last_chunk().ok_or(InvalidSave::Damaged)?;
        if u64::from_le_bytes(*sum) != checksum(sealed) {
            return Err(InvalidSave::Damaged);
        }
        let (_, body) = sealed
            .split_at_checked(version.len())
            .ok_or(InvalidSave::Damaged)?;
        Ok(Reader::new(body))
    }
}
