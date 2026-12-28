use super::InvalidRules;
use crate::types::{Activity, EmbeddingLength, Hops, Probability};

/// How a cue wakes traces.
///
/// A trace matches a cue with probability
/// `1 ÷ (1 + e^(−slope × (similarity − middle)))`, where similarity runs from
/// -1 to 1. Fit `slope` and `middle` to your embedding model: a similarity that
/// means "clearly related" for one model means little for another. Waking then
/// spreads along associations, and strength moves the odds.
#[derive(Debug, Clone, PartialEq)]
pub struct WakeSettings {
    /// How sharply the probability rises around the middle. It must be finite
    /// and above 0.
    pub slope: f64,
    /// The similarity at which the probability is one half. It must be finite.
    pub middle: f64,
    /// How many associations waking can cross. At [`Hops::NONE`], only a match
    /// with a trace's own cues wakes it.
    pub hops: Hops,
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
    pub(super) fn check(&self) -> Result<(), InvalidRules> {
        if !self.slope.is_finite() || self.slope <= 0.0 {
            return Err(InvalidRules::Slope { slope: self.slope });
        }
        if !self.middle.is_finite() {
            return Err(InvalidRules::Middle {
                middle: self.middle,
            });
        }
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
