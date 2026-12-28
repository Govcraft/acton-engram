use alloc::vec::Vec;

use crate::change::Change;
use crate::types::{Credit, MemoryId, TraceId, Viscosity};

/// What came of settling a [`Woken`](crate::Woken) pattern.
///
/// Pass it to [`NewEngram::alongside`](crate::NewEngram::alongside) to
/// associate a new engram with what was just used.
#[derive(Debug, Clone, PartialEq)]
pub struct Settled {
    memory: MemoryId,
    changes: Vec<Change>,
    used: Vec<Used>,
}

/// A trace that earned credit.
#[derive(Debug, Clone, PartialEq)]
pub struct Used {
    pub trace: TraceId,
    pub credit: Credit,
    pub viscosity: Viscosity,
}

impl Settled {
    pub(crate) const fn new(memory: MemoryId, changes: Vec<Change>, used: Vec<Used>) -> Self {
        Self {
            memory,
            changes,
            used,
        }
    }

    /// Returns what happened to the memory, in order.
    #[must_use]
    pub const fn changes(&self) -> &[Change] {
        self.changes.as_slice()
    }

    /// Lists the traces that earned credit, and how much.
    pub fn used(&self) -> impl Iterator<Item = (&TraceId, Credit)> {
        self.used.iter().map(|used| (&used.trace, used.credit))
    }

    pub(crate) const fn memory(&self) -> &MemoryId {
        &self.memory
    }

    pub(crate) const fn used_traces(&self) -> &[Used] {
        self.used.as_slice()
    }
}
