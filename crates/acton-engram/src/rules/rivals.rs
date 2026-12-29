use super::InvalidMatching;
use crate::saving::{InvalidSave, Reader, Writer};

/// What a match is judged against.
///
/// The same similarity can mean a lot for one cue and nothing for another. So
/// each match is compared with the best matches of the same cue, its rivals,
/// and its **standing** is how far it stands out from their mean, counted in
/// their spread (one standard deviation).
///
/// A small memory has too few rivals to say much. Their mean and spread then
/// lean on the usual ones, by the share of rivals that are missing. Measure
/// those for your embedding model: they are the mean and the spread of the best
/// `most` similarities, averaged over many cues in large memories.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rivals {
    /// How many of the best matches count as rivals. At 0, only the usual values
    /// count, so a similarity means the same for every cue.
    pub most: u16,
    /// The usual mean of the rivals' similarities. It must be finite.
    pub usual: f64,
    /// The usual spread of the rivals' similarities. It must be finite and above
    /// 0. A spread below a tenth of this counts as a tenth of it, so that a
    /// memory full of equal matches can't make a tiny difference look large.
    pub usual_spread: f64,
}

impl Rivals {
    /// No rivals: a match stands as high as its similarity.
    pub const NONE: Self = Self {
        most: 0,
        usual: 0.0,
        usual_spread: 1.0,
    };

    pub(super) fn write(&self, writer: &mut Writer) {
        writer.u16(self.most);
        writer.f64(self.usual);
        writer.f64(self.usual_spread);
    }

    pub(super) fn read(reader: &mut Reader<'_>) -> Result<Self, InvalidSave> {
        Ok(Self {
            most: reader.u16()?,
            usual: reader.f64()?,
            usual_spread: reader.f64()?,
        })
    }

    pub(super) fn check(&self) -> Result<(), InvalidMatching> {
        if !self.usual.is_finite() {
            return Err(InvalidMatching::Usual { usual: self.usual });
        }
        if !self.usual_spread.is_finite() || self.usual_spread <= 0.0 {
            return Err(InvalidMatching::UsualSpread {
                usual_spread: self.usual_spread,
            });
        }
        Ok(())
    }
}
