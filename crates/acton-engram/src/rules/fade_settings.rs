use super::InvalidFading;
use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::types::{Activity, CreditTotal, Curve, Strength};

/// How something fades, and how credit slows that down.
///
/// Traces and associations each have their own settings, and both work the same
/// way.
#[derive(Debug, Clone, PartialEq)]
pub struct FadeSettings {
    /// How much activity adds 1 to the age of something of
    /// [normal viscosity](crate::Viscosity::NORMAL). It must be above
    /// [`Activity::NONE`]. At [`Activity::MAX`], nothing fades.
    ///
    /// On the [exponential curve](Curve::EXPONENTIAL), this is how much it
    /// takes to fall to about 37% of the strength.
    pub fade_activity: Activity,
    /// The shape in which strength falls with age.
    pub curve: Curve,
    /// The strength at the start. It must be above the floor and at most the
    /// ceiling. For associations, it is for those inside a new engram.
    pub formed: Strength,
    /// The strength at which it is gone. It must be above 0.
    pub floor: Strength,
    /// The strength that full credit would add to something with none. The
    /// closer it is to the ceiling, the less of this is added. At
    /// [`Strength::NONE`], credit does nothing.
    pub boost: Strength,
    /// The recent credit at which only half of what is left of the boost is
    /// added. It must be above [`CreditTotal::NONE`]. A very high total turns
    /// this off.
    pub boost_halves_at: CreditTotal,
    /// The most strength it can have. For associations, it can be at most
    /// [`Strength::ONE`].
    pub ceiling: Strength,
}

impl FadeSettings {
    pub(super) fn write(&self, writer: &mut Writer) {
        writer.f64(self.fade_activity.as_f64());
        writer.f64(self.curve.as_f64());
        writer.f64(self.formed.as_f64());
        writer.f64(self.floor.as_f64());
        writer.f64(self.boost.as_f64());
        writer.f64(self.boost_halves_at.as_f64());
        writer.f64(self.ceiling.as_f64());
    }

    pub(super) fn read(reader: &mut Reader<'_>) -> Result<Self, InvalidSave> {
        let strength = |reader: &mut Reader<'_>| {
            Strength::new(reader.f64()?)
                .map_err(|_| impossible("a strength in the rules is out of range"))
        };
        Ok(Self {
            fade_activity: read_activity(reader)?,
            curve: Curve::new(reader.f64()?)
                .map_err(|_| impossible("a curve in the rules is out of range"))?,
            formed: strength(reader)?,
            floor: strength(reader)?,
            boost: strength(reader)?,
            boost_halves_at: CreditTotal::new(reader.f64()?)
                .map_err(|_| impossible("a credit total in the rules is out of range"))?,
            ceiling: strength(reader)?,
        })
    }

    pub(super) fn check(&self) -> Result<(), InvalidFading> {
        if self.fade_activity == Activity::NONE {
            return Err(InvalidFading::NoFadeActivity);
        }
        if self.boost_halves_at == CreditTotal::NONE {
            return Err(InvalidFading::NoHalvingCredit);
        }
        if self.floor <= Strength::NONE || self.floor >= self.formed {
            return Err(InvalidFading::Floor {
                floor: self.floor,
                formed: self.formed,
            });
        }
        if self.ceiling < self.formed {
            return Err(InvalidFading::Ceiling {
                ceiling: self.ceiling,
                formed: self.formed,
            });
        }
        Ok(())
    }
}

pub(super) fn read_activity(reader: &mut Reader<'_>) -> Result<Activity, InvalidSave> {
    Activity::new(reader.f64()?).map_err(|_| impossible("an activity in the rules is out of range"))
}
