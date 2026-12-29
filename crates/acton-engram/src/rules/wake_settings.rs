use super::fade_settings::read_activity;
use super::{InvalidRules, Matching};
use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::types::{Activity, EmbeddingLength, Hops, Probability};

/// How a cue wakes traces.
///
/// A trace matches a cue by what it says, and by the situations in which it
/// matters. Those are two kinds of match, and each has its own settings, because
/// a phrase about a situation reads unlike a memory. Waking then spreads along
/// associations, and strength moves the odds.
#[derive(Debug, Clone, PartialEq)]
pub struct WakeSettings {
    /// How likely a trace is to be needed, from how similar what it says is to
    /// the cue.
    pub traces: Matching,
    /// How likely it is that a situation has come up, from how similar it is to
    /// the cue. A trace that matters in it then wakes with this times the
    /// situation's weight.
    pub situations: Matching,
    /// How much a trace learns from having helped. With full credit, the cue that
    /// woke it becomes a situation in which it matters, with this weight. When
    /// it helps with the same cue again, the weight goes as much of the rest of
    /// the way to 1. Less credit counts for less, and what nobody checked counts
    /// for nothing. At 0, nothing is learned.
    pub learned_from_use: Probability,
    /// How many associations waking can cross. At [`Hops::NONE`], only a match
    /// with a trace's own cues wakes it.
    pub hops: Hops,
    /// The most of its waking that a trace passes on, along all its
    /// associations together. Each association passes on as much as it is
    /// strong, until that is more than this, and then the trace shares this
    /// among them by their strength. At 0, nothing is passed on.
    pub passed_on: Probability,
    /// How much strength matters to waking. The odds are multiplied by
    /// `strength^ease`, so at 0 it doesn't matter. It must be finite and at
    /// least 0.
    pub ease: f64,
    /// How much a trace's tokens count against it when not everything fits.
    /// Traces are chosen by `probability ÷ tokens^thrift`: at 0 the likeliest
    /// come first whatever they cost, and at 1 the ones that buy the most
    /// probability with each token. It must be finite and at least 0.
    pub thrift: f64,
    /// Traces less likely than this never wake by themselves, even with tokens
    /// to spare.
    pub least_probability: Probability,
    /// How much activity a [full](crate::MissedChance::FULL) missed chance
    /// counts as. At [`Activity::NONE`], missed chances do nothing.
    pub missed_chance: Activity,
    /// The length of every embedding.
    pub embedding_length: EmbeddingLength,
}

impl WakeSettings {
    pub(super) fn write(&self, writer: &mut Writer) {
        self.traces.write(writer);
        self.situations.write(writer);
        writer.f64(self.learned_from_use.as_f64());
        writer.u8(self.hops.as_u8());
        writer.f64(self.passed_on.as_f64());
        writer.f64(self.ease);
        writer.f64(self.thrift);
        writer.f64(self.least_probability.as_f64());
        writer.f64(self.missed_chance.as_f64());
        writer.count(self.embedding_length.as_usize());
    }

    pub(super) fn read(reader: &mut Reader<'_>) -> Result<Self, InvalidSave> {
        Ok(Self {
            traces: Matching::read(reader)?,
            situations: Matching::read(reader)?,
            learned_from_use: read_probability(reader)?,
            hops: Hops::new(reader.u8()?)
                .map_err(|_| impossible("the rules let waking cross too many associations"))?,
            passed_on: read_probability(reader)?,
            ease: reader.f64()?,
            thrift: reader.f64()?,
            least_probability: read_probability(reader)?,
            missed_chance: read_activity(reader)?,
            embedding_length: EmbeddingLength::new(reader.count()?)
                .map_err(|_| impossible("the rules say that embeddings are empty"))?,
        })
    }

    pub(super) fn check(&self) -> Result<(), InvalidRules> {
        self.traces.check().map_err(InvalidRules::TraceMatching)?;
        self.situations
            .check()
            .map_err(InvalidRules::SituationMatching)?;
        if !self.ease.is_finite() || self.ease < 0.0 {
            return Err(InvalidRules::Ease { ease: self.ease });
        }
        if !self.thrift.is_finite() || self.thrift < 0.0 {
            return Err(InvalidRules::Thrift {
                thrift: self.thrift,
            });
        }
        Ok(())
    }
}

fn read_probability(reader: &mut Reader<'_>) -> Result<Probability, InvalidSave> {
    Probability::new(reader.f64()?)
        .map_err(|_| impossible("a probability in the rules is out of range"))
}
