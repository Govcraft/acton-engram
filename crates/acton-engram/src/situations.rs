use alloc::collections::{BTreeMap, BTreeSet};

use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::types::{Embedding, EmbeddingLength};

/// Names a situation for as long as a trace matters in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SituationNumber(u64);

impl SituationNumber {
    pub fn write(self, writer: &mut Writer) {
        writer.u64(self.0);
    }

    pub fn read(reader: &mut Reader<'_>) -> Result<Self, InvalidSave> {
        reader.u64().map(Self)
    }
}

/// Every situation that a trace matters in, each of them once.
///
/// Several traces are often used together, and then all of them matter in the
/// one situation. Keeping it once saves its embedding for each of the others,
/// and it counts once when situations are judged against each other.
#[derive(Debug, Clone, PartialEq)]
pub struct Situations(BTreeMap<SituationNumber, Embedding>);

impl Situations {
    pub const fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub fn write(&self, writer: &mut Writer) {
        writer.list(self.0.iter(), |writer, (number, situation)| {
            number.write(writer);
            writer.embedding(situation);
        });
    }

    pub fn read(reader: &mut Reader<'_>, length: EmbeddingLength) -> Result<Self, InvalidSave> {
        let situations = reader
            .list(|reader| Ok((SituationNumber::read(reader)?, reader.embedding(length)?)))?;
        if situations.is_sorted_by(|(a, _), (b, _)| a < b) {
            Ok(Self(situations.into_iter().collect()))
        } else {
            Err(impossible("situations are out of order"))
        }
    }

    pub fn get(&self, number: SituationNumber) -> Option<&Embedding> {
        self.0.get(&number)
    }

    pub fn contains(&self, number: SituationNumber) -> bool {
        self.0.contains_key(&number)
    }

    pub fn find(&self, situation: &Embedding) -> Option<SituationNumber> {
        self.0
            .iter()
            .find_map(|(number, known)| (known == situation).then_some(*number))
    }

    /// Adds a situation that isn't there yet, and returns its number.
    pub fn add(&mut self, situation: &Embedding) -> SituationNumber {
        let next = self
            .0
            .last_key_value()
            .map_or(0, |(SituationNumber(last), _)| last.saturating_add(1));
        let number = SituationNumber(next);
        self.0.insert(number, situation.clone());
        number
    }

    pub fn remove(&mut self, unused: &BTreeSet<SituationNumber>) {
        self.0.retain(|number, _| !unused.contains(number));
    }

    /// Returns whether these are exactly the situations in use.
    pub fn are(&self, used: &BTreeSet<SituationNumber>) -> bool {
        self.0.keys().eq(used)
    }
}
