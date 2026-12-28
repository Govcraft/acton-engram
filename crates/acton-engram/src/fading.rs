//! How strength falls as activity goes up, and rises with credit, as pure
//! functions.
//!
//! `strength = ceiling × e^(−age^curve)`
//!
//! Age goes up by `activity ÷ (fade activity × viscosity)`. It is always worked
//! out from the strength, so credit moves a piece back to the age that matches
//! its new strength. Restarting age on each use instead would let a tiny credit
//! shorten a piece's life when the curve is below 1.

use crate::rules::FadeSettings;
use crate::types::{Activity, Credit, CreditTotal, MissedChance, Strength, Viscosity};

/// Returns what is left of `strength` after `elapsed`.
pub fn strength_after(
    strength: Strength,
    elapsed: Activity,
    viscosity: Viscosity,
    rules: &FadeSettings,
) -> Strength {
    if elapsed == Activity::NONE {
        return strength;
    }
    let age = age_of(strength, rules) + aging(elapsed, viscosity, rules);
    let share = libm::exp(-libm::pow(age, rules.curve.as_f64()));
    // Rounding must not make a piece stronger.
    rules.ceiling.scaled(share).at_most(strength)
}

/// Returns what is left of `credit` after `elapsed`. It fades exponentially,
/// whatever the curve.
pub fn credit_after(
    credit: CreditTotal,
    elapsed: Activity,
    viscosity: Viscosity,
    rules: &FadeSettings,
) -> CreditTotal {
    credit.scaled(libm::exp(-aging(elapsed, viscosity, rules)))
}

/// Returns `strength` with its share of the boost added, up to the ceiling:
/// `boost × credit × (1 − strength ÷ ceiling) ÷ (1 + recent ÷ boost_halves_at)`.
///
/// Dividing by the recent credit, instead of shrinking the boost exponentially,
/// matters: it can't shrink the boosts of a piece in constant use so far that
/// the piece fades while it is needed.
pub fn strengthened(
    strength: Strength,
    recent: CreditTotal,
    credit: Credit,
    rules: &FadeSettings,
) -> Strength {
    let room = 1.0 - strength.as_f64() / rules.ceiling.as_f64();
    let tired = 1.0 + recent.as_f64() / rules.boost_halves_at.as_f64();
    let added = rules.boost.scaled(credit.as_f64() * room / tired);
    strength.raised(added, rules.ceiling)
}

/// Returns `strength` after a missed chance, which counts as extra activity.
pub fn weakened(
    strength: Strength,
    missed: MissedChance,
    viscosity: Viscosity,
    rules: &FadeSettings,
) -> Strength {
    let extra = rules.missed_chance.times(missed.as_f64());
    strength_after(strength, extra, viscosity, rules)
}

/// Returns how much activity it takes for a piece at `strength` to fall to the
/// floor.
pub fn activity_left(strength: Strength, viscosity: Viscosity, rules: &FadeSettings) -> Activity {
    if strength <= rules.floor {
        return Activity::NONE;
    }
    // The floor is the greater age, so this can be too large but can't be
    // negative or NaN.
    rules
        .fade_activity
        .times(age_of(rules.floor, rules) - age_of(strength, rules))
        .times(viscosity.as_f64())
}

/// Returns how far along the curve a piece at `strength` is. It is 0 at the
/// ceiling.
fn age_of(strength: Strength, rules: &FadeSettings) -> f64 {
    let fallen = libm::log(rules.ceiling.as_f64()) - libm::log(strength.as_f64());
    libm::pow(fallen.max(0.0), 1.0 / rules.curve.as_f64())
}

/// Returns how much `elapsed` ages a piece.
fn aging(elapsed: Activity, viscosity: Viscosity, rules: &FadeSettings) -> f64 {
    // Dividing twice keeps a tiny viscosity from making this 0 ÷ 0.
    elapsed.as_f64() / rules.fade_activity.as_f64() / viscosity.as_f64()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::fading;
    use crate::types::Curve;
    use alloc::boxed::Box;
    use alloc::string::ToString;
    use core::error::Error;
    use proptest::prelude::*;

    type TestResult = Result<(), Box<dyn Error>>;

    #[test]
    fn new_piece_of_normal_viscosity_lasts_ln_20_fade_activities() -> TestResult {
        // ln(1 ÷ 0.05) × 5 = 14.98
        let left = activity_left(Strength::FORMED, Viscosity::NORMAL, &fading()?);
        assert!((left.as_f64() - 14.978_661).abs() < 1e-6, "{left}");
        Ok(())
    }

    #[test]
    fn doubling_viscosity_doubles_the_activity_left() -> TestResult {
        let rules = fading()?;
        let once = activity_left(Strength::FORMED, Viscosity::new(3.0)?, &rules);
        let twice = activity_left(Strength::FORMED, Viscosity::new(6.0)?, &rules);
        assert_eq!(twice, once.times(2.0));
        Ok(())
    }

    #[test]
    fn one_fade_activity_leaves_about_37_percent() -> TestResult {
        let rules = fading()?;
        let left = strength_after(
            Strength::FORMED,
            rules.fade_activity.times(3.0),
            Viscosity::new(3.0)?,
            &rules,
        );
        assert!((left.as_f64() - 0.367_879).abs() < 1e-6, "{left}");
        Ok(())
    }

    #[test]
    fn boost_shrinks_to_nothing_at_the_ceiling() -> TestResult {
        let rules = fading()?;
        // A new piece is a third of the way below the ceiling: 0.5 ÷ 3 × 0.5.
        let half = strengthened(
            Strength::FORMED,
            CreditTotal::NONE,
            Credit::new(0.5)?,
            &rules,
        );
        assert!((half.as_f64() - 1.083_333).abs() < 1e-6, "{half}");
        let top = strengthened(rules.ceiling, CreditTotal::NONE, Credit::FULL, &rules);
        assert_eq!(top, rules.ceiling);
        Ok(())
    }

    #[test]
    fn boost_larger_than_the_ceiling_stops_at_the_ceiling() -> TestResult {
        let rules = FadeSettings {
            boost: Strength::new(100.0)?,
            ..fading()?
        };
        let after = strengthened(Strength::FORMED, CreditTotal::NONE, Credit::FULL, &rules);
        assert_eq!(after, rules.ceiling);
        Ok(())
    }

    #[test]
    fn boost_halves_at_the_credit_that_the_rules_name() -> TestResult {
        let rules = fading()?;
        let added =
            |recent| strengthened(Strength::FORMED, recent, Credit::FULL, &rules).as_f64() - 1.0;
        let (rested, tired) = (added(CreditTotal::NONE), added(rules.boost_halves_at));
        assert!((tired * 2.0 - rested).abs() < 1e-12, "{tired} of {rested}");
        Ok(())
    }

    /// The expected strengths come from the formula, worked out separately.
    #[test]
    fn curve_sets_the_shape_of_the_fall() -> TestResult {
        for (curve, early, late) in [
            (0.5, 0.663_887, 0.344_478),
            (1.0, 0.606_531, 0.135_335),
            (2.0, 0.411_988, 0.001_434),
        ] {
            let rules = FadeSettings {
                curve: Curve::new(curve)?,
                ..fading()?
            };
            for (ages, expected) in [(0.5, early), (2.0, late)] {
                let elapsed = rules.fade_activity.times(ages);
                let left = strength_after(Strength::FORMED, elapsed, Viscosity::NORMAL, &rules);
                assert!(
                    (left.as_f64() - expected).abs() < 1e-6,
                    "curve {curve} after {ages}: {left}"
                );
            }
        }
        Ok(())
    }

    proptest! {
        #[test]
        fn strength_reaches_the_floor_when_nothing_is_left(
            strength in 0.06_f64..1.5,
            viscosity in 0.01_f64..1_000.0,
            curve in 0.3_f64..4.0,
        ) {
            let mut rules = fading().map_err(|error| TestCaseError::fail(error.to_string()))?;
            rules.curve = Curve::new(curve)?;
            let (strength, viscosity) = (Strength::new(strength)?, Viscosity::new(viscosity)?);
            let left = activity_left(strength, viscosity, &rules);
            let at_the_end = strength_after(strength, left, viscosity, &rules);
            prop_assert!((at_the_end.as_f64() - rules.floor.as_f64()).abs() < 1e-9);
        }
    }

    proptest! {
        #[test]
        fn activity_never_makes_a_piece_stronger(
            strength in 0.06_f64..1.5,
            elapsed in 0.0_f64..1e-15,
            curve in 0.3_f64..4.0,
        ) {
            let mut rules = fading().map_err(|error| TestCaseError::fail(error.to_string()))?;
            rules.curve = Curve::new(curve)?;
            let strength = Strength::new(strength)?;
            let left = strength_after(strength, Activity::new(elapsed)?, Viscosity::NORMAL, &rules);
            prop_assert!(left <= strength, "{left} is above {strength}");
        }
    }

    #[test]
    fn piece_at_the_floor_has_no_activity_left() -> TestResult {
        let rules = fading()?;
        let left = activity_left(rules.floor, Viscosity::new(f64::MAX)?, &rules);
        assert_eq!(left, Activity::NONE);
        Ok(())
    }

    #[test]
    fn extreme_viscosity_stays_in_range() -> TestResult {
        let rules = fading()?;
        let thick = activity_left(Strength::FORMED, Viscosity::new(f64::MAX)?, &rules);
        let thin = activity_left(Strength::FORMED, Viscosity::new(f64::MIN_POSITIVE)?, &rules);
        assert_eq!(thick, Activity::MAX);
        assert!(thin < Activity::new(1e-300)?);
        let gone = strength_after(
            Strength::FORMED,
            thin,
            Viscosity::new(f64::MIN_POSITIVE)?,
            &rules,
        );
        assert!(gone.as_f64().is_finite());
        Ok(())
    }
}
