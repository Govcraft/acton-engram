use super::InvalidRules;
use crate::types::{Activity, CreditTotal, Curve, Strength};

/// How pieces fade and how credit slows that down.
#[derive(Debug, Clone, PartialEq)]
pub struct FadeSettings {
    /// How much activity adds 1 to the age of a piece of
    /// [normal viscosity](crate::Viscosity::NORMAL). It must be above
    /// [`Activity::NONE`].
    ///
    /// On the [exponential curve](Curve::EXPONENTIAL), this is how much it
    /// takes for a piece to fall to about 37% of its strength.
    pub fade_activity: Activity,
    /// The shape in which strength falls with age.
    pub curve: Curve,
    /// The strength at which a piece is gone. It must be above 0 and below
    /// [`Strength::FORMED`].
    pub floor: Strength,
    /// The strength that full credit would add to a piece with none. The closer
    /// a piece is to the ceiling, the less of it is added.
    pub boost: Strength,
    /// The recent credit at which a piece gets only half of what is left of the
    /// boost. It must be above [`CreditTotal::NONE`]. A very high total turns
    /// this off.
    pub boost_halves_at: CreditTotal,
    /// How much activity a [full](crate::MissedChance::FULL) missed chance counts
    /// as. At [`Activity::NONE`], missed chances do nothing.
    pub missed_chance: Activity,
    /// The most strength a piece can have. It must be at least
    /// [`Strength::FORMED`].
    pub ceiling: Strength,
}

impl FadeSettings {
    pub(super) fn check(&self) -> Result<(), InvalidRules> {
        if self.fade_activity == Activity::NONE {
            return Err(InvalidRules::NoFadeActivity);
        }
        if self.boost_halves_at == CreditTotal::NONE {
            return Err(InvalidRules::NoHalvingCredit);
        }
        if self.floor.as_f64() <= 0.0 || self.floor >= Strength::FORMED {
            return Err(InvalidRules::Floor { floor: self.floor });
        }
        if self.ceiling < Strength::FORMED {
            return Err(InvalidRules::Ceiling {
                ceiling: self.ceiling,
            });
        }
        Ok(())
    }
}
