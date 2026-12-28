use core::time::Duration;

use super::InvalidRules;
use crate::types::Strength;

/// How pieces fade and how credit slows that down.
#[derive(Debug, Clone, PartialEq)]
pub struct FadeSettings {
    /// How long a piece of [normal viscosity](crate::Viscosity::NORMAL) takes
    /// to fall to about 37% of its strength. It must be above zero.
    pub fade_time: Duration,
    /// The strength at which a piece is gone. It must be above 0 and below
    /// [`Strength::FORMED`].
    pub floor: Strength,
    /// The strength that full credit adds.
    pub boost: Strength,
    /// The most strength a piece can have. It must be at least
    /// [`Strength::FORMED`].
    pub ceiling: Strength,
}

impl FadeSettings {
    pub(super) fn check(&self) -> Result<(), InvalidRules> {
        if self.fade_time.is_zero() {
            return Err(InvalidRules::ZeroFadeTime);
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
