use super::{InvalidMatching, Rivals};
use crate::saving::{InvalidSave, Reader, Writer};

/// How likely a match is to be the right one, from how similar it is to the cue.
///
/// The probability is `1 ÷ (1 + e^(−slope × (standing − middle)))`. The standing
/// is how far the similarity stands out from those of its [rivals](Rivals), or
/// the similarity itself, from -1 to 1, when there are none. Fit these settings
/// to your embedding model, because models differ in what counts as similar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matching {
    /// How sharply the probability rises around the middle. It must be finite
    /// and above 0.
    pub slope: f64,
    /// The standing at which the probability is one half. It must be finite.
    pub middle: f64,
    /// What each match is judged against.
    pub rivals: Rivals,
}

impl Matching {
    pub(super) fn write(&self, writer: &mut Writer) {
        writer.f64(self.slope);
        writer.f64(self.middle);
        self.rivals.write(writer);
    }

    pub(super) fn read(reader: &mut Reader<'_>) -> Result<Self, InvalidSave> {
        Ok(Self {
            slope: reader.f64()?,
            middle: reader.f64()?,
            rivals: Rivals::read(reader)?,
        })
    }

    pub(super) fn check(&self) -> Result<(), InvalidMatching> {
        if !self.slope.is_finite() || self.slope <= 0.0 {
            return Err(InvalidMatching::Slope { slope: self.slope });
        }
        if !self.middle.is_finite() {
            return Err(InvalidMatching::Middle {
                middle: self.middle,
            });
        }
        self.rivals.check()
    }
}
