use std::fmt;
use std::str::FromStr;

use acton_engram::{RandomBytes, Time};
use mti::prelude::{MagicTypeId, MagicTypeIdError, MagicTypeIdExt, TypeIdSuffix, V7};

/// Stands for one waking, such as `ticket_01max3h0bkethsq7vycf6mmxyw`.
///
/// What woke can't be copied, so the actor keeps it and gives out a ticket.
/// Any number of copies of a ticket can exist, and the first one used to
/// [settle](crate::Settle) is the only one that counts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ticket(MagicTypeId);

/// The error for a ticket that can't be made or read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidTicket {
    /// The text isn't a type-prefixed ID.
    Parse(MagicTypeIdError),
    /// The text is an ID for something else.
    WrongPrefix {
        /// The prefix that was found.
        actual: String,
    },
    /// The time doesn't fit in an ID.
    TimeOutOfRange {
        /// The rejected time.
        time: Time,
    },
}

impl fmt::Display for InvalidTicket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => write!(f, "invalid ticket: {error}"),
            Self::WrongPrefix { actual } => write!(
                f,
                "expected an ID that starts with '{}_', but its prefix is '{actual}'",
                Ticket::PREFIX
            ),
            Self::TimeOutOfRange { time } => write!(f, "time {time} doesn't fit in a ticket"),
        }
    }
}

impl std::error::Error for InvalidTicket {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(error) => Some(error),
            Self::WrongPrefix { .. } | Self::TimeOutOfRange { .. } => None,
        }
    }
}

impl Ticket {
    /// The prefix of every ticket.
    pub const PREFIX: &'static str = "ticket";

    pub(crate) fn new(woke_at: Time, random: RandomBytes) -> Result<Self, InvalidTicket> {
        TypeIdSuffix::try_new_v7(woke_at.as_unix_millis(), random.as_bytes())
            .map(|suffix| Self(Self::PREFIX.create_type_id_with_suffix::<V7>(suffix)))
            .map_err(|_| InvalidTicket::TimeOutOfRange { time: woke_at })
    }

    /// Reads a ticket from text and checks its prefix.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidTicket::Parse`] if the text isn't an ID, or
    /// [`InvalidTicket::WrongPrefix`] if it is an ID for something else.
    pub fn parse(text: &str) -> Result<Self, InvalidTicket> {
        let id = MagicTypeId::from_str(text).map_err(InvalidTicket::Parse)?;
        let prefix = id.prefix().as_str();
        if prefix == Self::PREFIX {
            Ok(Self(id))
        } else {
            Err(InvalidTicket::WrongPrefix {
                actual: prefix.to_owned(),
            })
        }
    }

    /// Returns the ticket as text.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for Ticket {
    type Err = InvalidTicket;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}
