use std::fmt;
use std::str::FromStr;

use mti::prelude::*;
use serde::{Deserialize, Serialize};

/// Project-specific namespace UUID for generating deterministic PassageIds.
const ENGRAM_NAMESPACE: &str = "f47ac10b-58cc-4372-a567-0e02b2c3d479";

const PREFIX: &str = "passage";

/// A deterministic identifier for a passage-question pair.
///
/// Built from a UUIDv5 hash of the SQuAD question ID, ensuring
/// the same input always produces the same `PassageId`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PassageId(MagicTypeId);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidPassageId {
    Parse {
        source: String,
    },
    WrongPrefix {
        expected: &'static str,
        actual: String,
    },
}

impl fmt::Display for InvalidPassageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { source } => write!(f, "invalid passage id: {source}"),
            Self::WrongPrefix { expected, actual } => {
                write!(f, "wrong prefix: expected '{expected}', got '{actual}'")
            }
        }
    }
}

impl std::error::Error for InvalidPassageId {}

impl PassageId {
    /// Creates a deterministic PassageId from a SQuAD question ID.
    ///
    /// The same `squad_question_id` always produces the same PassageId.
    pub fn from_squad_id(squad_question_id: &str) -> Self {
        let namespace = NamespaceId::from_str(ENGRAM_NAMESPACE).unwrap_or(NamespaceId::DNS);
        let id = PREFIX.create_type_id_v5(namespace, squad_question_id.as_bytes());
        Self(id)
    }

    /// Parses a PassageId from its string representation.
    ///
    /// Validates that the prefix is "passage".
    pub fn parse(s: &str) -> Result<Self, InvalidPassageId> {
        let id = MagicTypeId::from_str(s).map_err(|e| InvalidPassageId::Parse {
            source: e.to_string(),
        })?;

        let actual_prefix = id.prefix().as_str().to_owned();
        if actual_prefix != PREFIX {
            return Err(InvalidPassageId::WrongPrefix {
                expected: PREFIX,
                actual: actual_prefix,
            });
        }

        Ok(Self(id))
    }

    pub fn as_magic_type_id(&self) -> &MagicTypeId {
        &self.0
    }
}

impl fmt::Display for PassageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl FromStr for PassageId {
    type Err = InvalidPassageId;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl PartialOrd for PassageId {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PassageId {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_from_squad_id() {
        let id1 = PassageId::from_squad_id("56be85543aeaaa14008c9063");
        let id2 = PassageId::from_squad_id("56be85543aeaaa14008c9063");
        assert_eq!(id1, id2);
    }

    #[test]
    fn different_inputs_produce_different_ids() {
        let id1 = PassageId::from_squad_id("56be85543aeaaa14008c9063");
        let id2 = PassageId::from_squad_id("56be85543aeaaa14008c9064");
        assert_ne!(id1, id2);
    }

    #[test]
    fn round_trip_parse() {
        let original = PassageId::from_squad_id("56be85543aeaaa14008c9063");
        let serialized = original.to_string();
        let parsed = PassageId::parse(&serialized);
        assert!(parsed.is_ok());
        assert_eq!(parsed.unwrap_or_else(|_| panic!()), original);
    }

    #[test]
    fn wrong_prefix_rejected() {
        let result = PassageId::parse("user_01h455vb4pex5vsknk084sn02q");
        assert!(matches!(result, Err(InvalidPassageId::WrongPrefix { .. })));
    }

    #[test]
    fn display_starts_with_prefix() {
        let id = PassageId::from_squad_id("test");
        assert!(id.to_string().starts_with("passage_"));
    }
}
