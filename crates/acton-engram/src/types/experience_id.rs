use alloc::string::{String, ToString};
use core::fmt;
use core::str::FromStr;

use mti::prelude::{MagicTypeId, MagicTypeIdError, MagicTypeIdExt, TypeIdSuffix, V7};

use super::{RandomBytes, Time};

/// The unique ID of one experience, such as
/// `engram_01max3h0bkethsq7vycf6mmxyw`.
///
/// IDs sort by the time the experience formed. Experiences that formed in the
/// same millisecond sort by their random bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExperienceId(MagicTypeId);

/// The error for an ID that can't be made or read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidExperienceId {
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

impl fmt::Display for InvalidExperienceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => write!(f, "invalid experience ID: {error}"),
            Self::WrongPrefix { actual } => write!(
                f,
                "expected an ID that starts with '{}_', but its prefix is '{actual}'",
                ExperienceId::PREFIX
            ),
            Self::TimeOutOfRange { time } => {
                write!(f, "time {time} doesn't fit in an experience ID")
            }
        }
    }
}

impl core::error::Error for InvalidExperienceId {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Parse(error) => Some(error),
            Self::WrongPrefix { .. } | Self::TimeOutOfRange { .. } => None,
        }
    }
}

impl ExperienceId {
    /// The prefix of every experience ID.
    pub const PREFIX: &'static str = "engram";

    /// Makes the ID of an experience that forms at `formed_at`.
    ///
    /// The same time and bytes always make the same ID.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidExperienceId::TimeOutOfRange`] if the time doesn't fit
    /// in an ID. Every valid [`Time`] fits.
    pub fn new(formed_at: Time, random: RandomBytes) -> Result<Self, InvalidExperienceId> {
        TypeIdSuffix::try_new_v7(formed_at.as_unix_millis(), random.as_bytes())
            .map(|suffix| Self(Self::PREFIX.create_type_id_with_suffix::<V7>(suffix)))
            .map_err(|_| InvalidExperienceId::TimeOutOfRange { time: formed_at })
    }

    /// Reads an ID from text and checks its prefix.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidExperienceId::Parse`] if the text isn't an ID, or
    /// [`InvalidExperienceId::WrongPrefix`] if it is an ID for something else.
    pub fn parse(text: &str) -> Result<Self, InvalidExperienceId> {
        let id = MagicTypeId::from_str(text).map_err(InvalidExperienceId::Parse)?;
        let prefix = id.prefix().as_str();
        if prefix != Self::PREFIX {
            return Err(InvalidExperienceId::WrongPrefix {
                actual: prefix.to_string(),
            });
        }
        Ok(Self(id))
    }

    /// Returns the ID as text.
    #[must_use]
    pub const fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for ExperienceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ExperienceId {
    type Err = InvalidExperienceId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl AsRef<MagicTypeId> for ExperienceId {
    fn as_ref(&self) -> &MagicTypeId {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn id(unix_millis: u64, random: [u8; 10]) -> Result<ExperienceId, InvalidExperienceId> {
        let time = Time::from_unix_millis(unix_millis).unwrap_or(Time::MAX);
        ExperienceId::new(time, RandomBytes::new(random))
    }

    #[test]
    fn id_for_something_else_is_rejected() {
        assert_eq!(
            ExperienceId::parse("user_01h455vb4pex5vsknk084sn02q"),
            Err(InvalidExperienceId::WrongPrefix {
                actual: "user".to_string()
            })
        );
    }

    #[test]
    fn text_that_is_not_an_id_is_rejected() {
        assert!(matches!(
            ExperienceId::parse("engram_dinner"),
            Err(InvalidExperienceId::Parse(_))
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
            prop_assert_eq!(ExperienceId::parse(id.as_str()), Ok(id));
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
