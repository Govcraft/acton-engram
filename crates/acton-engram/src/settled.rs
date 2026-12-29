use alloc::vec::Vec;

use crate::change::Change;
use crate::new_engram::NewEngram;
use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::types::{Credit, EngramId, MemoryId, TraceId, TraceNumber, Viscosity};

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

    /// Writes what was used. The changes are a report that has been given, and
    /// there can be thousands.
    pub(crate) fn write(&self, writer: &mut Writer) {
        writer.list(self.used.iter(), |writer, used| {
            writer.text(used.trace.engram().as_str());
            writer.u16(used.trace.number().as_u16());
            writer.f64(used.credit.as_f64());
            writer.f64(used.viscosity.as_f64());
        });
    }

    pub(crate) fn read(reader: &mut Reader<'_>, memory: &MemoryId) -> Result<Self, InvalidSave> {
        let used = reader.list(|reader| {
            let engram = EngramId::parse(reader.text()?)
                .map_err(|_| impossible("a used engram has no valid ID"))?;
            let number = TraceNumber::new(reader.u16()?);
            if usize::from(number.as_u16()) > NewEngram::MOST_DETAILS {
                return Err(impossible("a trace was used that can't exist"));
            }
            Ok(Used {
                trace: TraceId::new(engram, number),
                credit: Credit::new(reader.f64()?)
                    .map_err(|_| impossible("a credit is out of range"))?,
                viscosity: Viscosity::new(reader.f64()?)
                    .map_err(|_| impossible("a viscosity is out of range"))?,
            })
        })?;
        if !used.is_sorted_by(|a, b| a.trace < b.trace) {
            return Err(impossible("used traces are out of order"));
        }
        Ok(Self::new(memory.clone(), Vec::new(), used))
    }

    /// Returns what happened to the memory, in order.
    ///
    /// There is nothing here after [`Memory::load_with`], because the changes
    /// aren't saved.
    ///
    /// [`Memory::load_with`]: crate::Memory::load_with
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
