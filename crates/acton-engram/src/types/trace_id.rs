use core::fmt;

use super::{EngramId, TraceNumber};

/// Names one trace: its engram, and its place in that engram.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TraceId {
    engram: EngramId,
    number: TraceNumber,
}

impl TraceId {
    /// Names the trace at `number` in `engram`.
    #[must_use]
    pub const fn new(engram: EngramId, number: TraceNumber) -> Self {
        Self { engram, number }
    }

    /// Returns the engram that the trace belongs to.
    #[must_use]
    pub const fn engram(&self) -> &EngramId {
        &self.engram
    }

    /// Returns the trace's place in its engram.
    #[must_use]
    pub const fn number(&self) -> TraceNumber {
        self.number
    }
}

impl fmt::Display for TraceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.engram, self.number)
    }
}
