use core::fmt;
use core::str::FromStr;

use mti::prelude::MagicTypeId;

use super::{InvalidId, RandomBytes, Time, id};

/// The unique ID of one engram, such as `engram_01max3h0bkethsq7vycf6mmxyw`.
///
/// IDs sort by the time the engram formed. Engrams that formed in the same
/// millisecond sort by their random bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngramId(MagicTypeId);

impl EngramId {
    /// The prefix of every engram ID.
    pub const PREFIX: &'static str = "engram";

    /// Makes the ID of an engram that forms at `formed_at`.
    ///
    /// The same time and bytes always make the same ID.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidId::TimeOutOfRange`] if the time doesn't fit in an ID.
    /// Every valid [`Time`] fits.
    pub fn new(formed_at: Time, random: RandomBytes) -> Result<Self, InvalidId> {
        id::make(Self::PREFIX, formed_at, random).map(Self)
    }

    /// Reads an ID from text and checks its prefix.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidId::Parse`] if the text isn't an ID, or
    /// [`InvalidId::WrongPrefix`] if it is an ID for something else.
    pub fn parse(text: &str) -> Result<Self, InvalidId> {
        id::parse(Self::PREFIX, text).map(Self)
    }

    /// Returns the ID as text.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for EngramId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for EngramId {
    type Err = InvalidId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl AsRef<MagicTypeId> for EngramId {
    fn as_ref(&self) -> &MagicTypeId {
        &self.0
    }
}
