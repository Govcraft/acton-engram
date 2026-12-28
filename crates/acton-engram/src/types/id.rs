//! Type-prefixed IDs, made from a time and random bytes that the caller gives.

use alloc::string::{String, ToString};
use core::fmt;
use core::str::FromStr;

use mti::prelude::{MagicTypeId, MagicTypeIdError, MagicTypeIdExt, TypeIdSuffix, V7};

use super::{RandomBytes, Time};

/// The error for an ID that can't be made or read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidId {
    /// The text isn't a type-prefixed ID.
    Parse(MagicTypeIdError),
    /// The text is an ID for something else.
    WrongPrefix {
        /// The prefix that the ID should have.
        expected: &'static str,
        /// The prefix that was found.
        actual: String,
    },
    /// The time doesn't fit in an ID.
    TimeOutOfRange {
        /// The rejected time.
        time: Time,
    },
}

impl fmt::Display for InvalidId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => write!(f, "invalid ID: {error}"),
            Self::WrongPrefix { expected, actual } => write!(
                f,
                "expected an ID that starts with '{expected}_', but its prefix is '{actual}'"
            ),
            Self::TimeOutOfRange { time } => write!(f, "time {time} doesn't fit in an ID"),
        }
    }
}

impl core::error::Error for InvalidId {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Parse(error) => Some(error),
            Self::WrongPrefix { .. } | Self::TimeOutOfRange { .. } => None,
        }
    }
}

pub fn make(prefix: &str, time: Time, random: RandomBytes) -> Result<MagicTypeId, InvalidId> {
    TypeIdSuffix::try_new_v7(time.as_unix_millis(), random.as_bytes())
        .map(|suffix| prefix.create_type_id_with_suffix::<V7>(suffix))
        .map_err(|_| InvalidId::TimeOutOfRange { time })
}

pub fn parse(expected: &'static str, text: &str) -> Result<MagicTypeId, InvalidId> {
    let id = MagicTypeId::from_str(text).map_err(InvalidId::Parse)?;
    let prefix = id.prefix().as_str();
    if prefix == expected {
        Ok(id)
    } else {
        Err(InvalidId::WrongPrefix {
            expected,
            actual: prefix.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{EngramId, MemoryId};
    use proptest::prelude::*;

    fn id(unix_millis: u64, random: [u8; 10]) -> Result<EngramId, InvalidId> {
        let time = Time::from_unix_millis(unix_millis).unwrap_or(Time::MAX);
        EngramId::new(time, RandomBytes::new(random))
    }

    #[test]
    fn id_for_something_else_is_rejected() -> Result<(), InvalidId> {
        let memory = MemoryId::new(Time::MAX, RandomBytes::new([1; 10]))?;
        assert_eq!(
            EngramId::parse(memory.as_str()),
            Err(InvalidId::WrongPrefix {
                expected: "engram",
                actual: "memory".to_string()
            })
        );
        Ok(())
    }

    #[test]
    fn text_that_is_not_an_id_is_rejected() {
        assert!(matches!(
            EngramId::parse("engram_dinner"),
            Err(InvalidId::Parse(_))
        ));
    }

    proptest! {
        #[test]
        fn every_id_reads_back_from_its_text(
            millis in 0..=Time::MAX.as_unix_millis(),
            random in any::<[u8; 10]>(),
        ) {
            let id = id(millis, random)?;
            prop_assert!(id.as_str().starts_with("engram_"));
            prop_assert_eq!(EngramId::parse(id.as_str()), Ok(id));
        }

        #[test]
        fn later_ids_sort_last_whatever_their_random_bytes(
            millis in 0..Time::MAX.as_unix_millis(),
            earlier in any::<[u8; 10]>(),
            later in any::<[u8; 10]>(),
        ) {
            prop_assert!(id(millis, earlier)? < id(millis + 1, later)?);
        }
    }
}
