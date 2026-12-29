use alloc::vec::Vec;

use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::types::{Embedding, EmbeddingLength, Probability};

/// What can trigger a trace: what it says, and any situations in which it
/// matters.
#[derive(Debug, Clone, PartialEq)]
pub struct Cues {
    own: Embedding,
    situations: Vec<(Embedding, Probability)>,
}

impl Cues {
    pub const fn new(own: Embedding) -> Self {
        Self {
            own,
            situations: Vec::new(),
        }
    }

    /// Associates a situation with the trace. One that is already there gets the
    /// new weight, and one with no weight is removed. What the trace says is a
    /// cue of its own, which this never touches.
    ///
    /// Returns the weight that the situation had before.
    pub fn weigh(&mut self, situation: Embedding, weight: Probability) -> Probability {
        let known = self.situations.iter().position(|(at, _)| *at == situation);
        let before = known
            .and_then(|place| self.situations.get(place))
            .map_or(Probability::ZERO, |(_, before)| *before);
        if weight == Probability::ZERO {
            if let Some(place) = known {
                self.situations.remove(place);
            }
        } else if let Some((_, old)) = known.and_then(|place| self.situations.get_mut(place)) {
            *old = weight;
        } else {
            self.situations.push((situation, weight));
        }
        before
    }

    /// Writes the numbers of each cue. Their length is in the rules.
    pub fn write(&self, writer: &mut Writer) {
        write_embedding(writer, &self.own);
        writer.list(self.situations.iter(), |writer, (situation, weight)| {
            write_embedding(writer, situation);
            writer.f64(weight.as_f64());
        });
    }

    pub fn read(reader: &mut Reader<'_>, length: EmbeddingLength) -> Result<Self, InvalidSave> {
        Ok(Self {
            own: read_embedding(reader, length)?,
            situations: reader.list(|reader| {
                let situation = read_embedding(reader, length)?;
                let weight = Probability::new(reader.f64()?)
                    .ok()
                    .filter(|weight| *weight > Probability::ZERO)
                    .ok_or_else(|| impossible("a situation has no weight"))?;
                Ok((situation, weight))
            })?,
        })
    }

    /// Returns the cue that stands for what the trace says.
    pub const fn own(&self) -> &Embedding {
        &self.own
    }

    /// Lists the situations in which the trace matters, and how much.
    pub const fn situations(&self) -> &[(Embedding, Probability)] {
        self.situations.as_slice()
    }
}

fn write_embedding(writer: &mut Writer, embedding: &Embedding) {
    for value in embedding.as_slice() {
        writer.f32(*value);
    }
}

fn read_embedding(
    reader: &mut Reader<'_>,
    length: EmbeddingLength,
) -> Result<Embedding, InvalidSave> {
    let mut values = Vec::new();
    for _ in 0..length.as_usize() {
        values.push(reader.f32()?);
    }
    Embedding::new(values).map_err(|_| impossible("a cue doesn't point in any direction"))
}
