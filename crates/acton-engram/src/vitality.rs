use crate::fading;
use crate::rules::FadeSettings;
use crate::types::{Activity, Credit, CreditTotal, Strength, Viscosity};

/// How alive a trace or an association is.
///
/// Strength isn't updated as activity goes up. A vitality keeps the last
/// strength and recent credit it had and when, and works out where it becomes
/// too faint from those. How often a caller looks at it therefore can't change
/// when it fades.
#[derive(Debug, Clone, PartialEq)]
pub struct Vitality {
    viscosity: Viscosity,
    strength: Strength,
    recent_credit: CreditTotal,
    set_at: Activity,
    faint_at: Activity,
}

/// How something's strength moved, and when it will now be too faint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    pub before: Strength,
    pub after: Strength,
    pub faint_at: Activity,
}

impl Vitality {
    /// Starts something at `strength`, with the credit that it formed from.
    pub fn form(
        strength: Strength,
        credit: CreditTotal,
        viscosity: Viscosity,
        now: Activity,
        rules: &FadeSettings,
    ) -> Self {
        Self {
            viscosity,
            strength,
            recent_credit: credit,
            set_at: now,
            faint_at: now.after(fading::activity_left(strength, viscosity, rules)),
        }
    }

    pub fn strength_at(&self, now: Activity, rules: &FadeSettings) -> Strength {
        fading::strength_after(self.strength, now.since(self.set_at), self.viscosity, rules)
    }

    /// Adds credit. Nothing becomes faint sooner because of it, even when
    /// rounding would make it so.
    pub fn strengthen(&mut self, now: Activity, credit: Credit, rules: &FadeSettings) -> Moved {
        let before = self.strength_at(now, rules);
        let recent = self.recent_credit_at(now, rules);
        let after = fading::strengthened(before, recent, credit, rules);
        self.recent_credit = recent.plus(credit);
        self.faint_at = self.faint_at.max(self.faint_from(now, after, rules));
        self.settle(now, before, after)
    }

    /// Ages this by `extra` activity at once. It never becomes faint later
    /// because of it, even when rounding would make it so.
    pub fn weaken(&mut self, now: Activity, extra: Activity, rules: &FadeSettings) -> Moved {
        let before = self.strength_at(now, rules);
        let after = fading::strength_after(before, extra, self.viscosity, rules);
        self.recent_credit = self.recent_credit_at(now, rules);
        self.faint_at = self.faint_at.min(self.faint_from(now, after, rules));
        self.settle(now, before, after)
    }

    const fn settle(&mut self, now: Activity, before: Strength, after: Strength) -> Moved {
        self.strength = after;
        self.set_at = now;
        Moved {
            before,
            after,
            faint_at: self.faint_at,
        }
    }

    fn recent_credit_at(&self, now: Activity, rules: &FadeSettings) -> CreditTotal {
        fading::credit_after(
            self.recent_credit,
            now.since(self.set_at),
            self.viscosity,
            rules,
        )
    }

    fn faint_from(&self, now: Activity, strength: Strength, rules: &FadeSettings) -> Activity {
        now.after(fading::activity_left(strength, self.viscosity, rules))
    }

    pub const fn viscosity(&self) -> Viscosity {
        self.viscosity
    }

    pub const fn faint_at(&self) -> Activity {
        self.faint_at
    }

    pub fn is_faint(&self, now: Activity) -> bool {
        self.faint_at <= now
    }
}
