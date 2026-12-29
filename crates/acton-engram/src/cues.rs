use alloc::collections::BTreeMap;

use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::situations::{SituationNumber, Situations};
use crate::types::{Embedding, EmbeddingLength, Probability};

/// What can trigger a trace: what it says, and any situations in which it
/// matters.
#[derive(Debug, Clone, PartialEq)]
pub struct Cues {
    own: Embedding,
    situations: BTreeMap<SituationNumber, Probability>,
}

impl Cues {
    pub const fn new(own: Embedding) -> Self {
        Self {
            own,
            situations: BTreeMap::new(),
        }
    }

    /// Sets how much the trace matters in a situation. One with no weight is
    /// removed. What the trace says is a cue of its own, which this never
    /// touches.
    pub fn weigh(&mut self, situation: SituationNumber, weight: Probability) {
        if weight == Probability::ZERO {
            self.situations.remove(&situation);
        } else {
            self.situations.insert(situation, weight);
        }
    }

    /// Returns how much the trace matters in a situation.
    pub fn weight(&self, situation: SituationNumber) -> Probability {
        self.situations
            .get(&situation)
            .copied()
            .unwrap_or(Probability::ZERO)
    }

    /// Writes the numbers of each cue. Their length is in the rules.
    pub fn write(&self, writer: &mut Writer) {
        writer.embedding(&self.own);
        writer.list(self.situations.iter(), |writer, (situation, weight)| {
            situation.write(writer);
            writer.f64(weight.as_f64());
        });
    }

    /// Reads what [`Cues::write`] wrote. `known` has the situations themselves.
    pub fn read(
        reader: &mut Reader<'_>,
        length: EmbeddingLength,
        known: &Situations,
    ) -> Result<Self, InvalidSave> {
        let own = reader.embedding(length)?;
        let situations = reader.list(|reader| {
            let situation = SituationNumber::read(reader)?;
            if !known.contains(situation) {
                return Err(impossible(
                    "a trace matters in a situation that isn't there",
                ));
            }
            let weight = Probability::new(reader.f64()?)
                .ok()
                .filter(|weight| *weight > Probability::ZERO)
                .ok_or_else(|| impossible("a situation has no weight"))?;
            Ok((situation, weight))
        })?;
        if !situations.is_sorted_by(|(a, _), (b, _)| a < b) {
            return Err(impossible("the situations of a trace are out of order"));
        }
        Ok(Self {
            own,
            situations: situations.into_iter().collect(),
        })
    }

    /// Returns the cue that stands for what the trace says.
    pub const fn own(&self) -> &Embedding {
        &self.own
    }

    /// Lists the situations in which the trace matters, and how much.
    pub fn situations(&self) -> impl Iterator<Item = (SituationNumber, Probability)> {
        self.situations
            .iter()
            .map(|(number, weight)| (*number, *weight))
    }
}
