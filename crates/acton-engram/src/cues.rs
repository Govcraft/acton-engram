use alloc::vec::Vec;

use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::types::{Embedding, EmbeddingLength};

/// What can trigger a trace. There is always at least one cue.
#[derive(Debug, Clone, PartialEq)]
pub struct Cues {
    first: Embedding,
    more: Vec<Embedding>,
}

impl Cues {
    pub const fn new(first: Embedding) -> Self {
        Self {
            first,
            more: Vec::new(),
        }
    }

    pub fn add(&mut self, cue: Embedding) {
        self.more.push(cue);
    }

    /// Writes the numbers of each cue. Their length is in the rules.
    pub fn write(&self, writer: &mut Writer) {
        let write = |writer: &mut Writer, cue: &Embedding| {
            for value in cue.as_slice() {
                writer.f32(*value);
            }
        };
        write(writer, &self.first);
        writer.list(self.more.iter(), write);
    }

    pub fn read(reader: &mut Reader<'_>, length: EmbeddingLength) -> Result<Self, InvalidSave> {
        let read = |reader: &mut Reader<'_>| {
            let mut values = Vec::new();
            for _ in 0..length.as_usize() {
                values.push(reader.f32()?);
            }
            Embedding::new(values).map_err(|_| impossible("a cue doesn't point in any direction"))
        };
        Ok(Self {
            first: read(reader)?,
            more: reader.list(read)?,
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = &Embedding> {
        core::iter::once(&self.first).chain(&self.more)
    }
}
