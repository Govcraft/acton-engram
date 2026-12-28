//! How strength falls as activity goes up, as pure functions.

use crate::rules::FadeSettings;
use crate::types::{Activity, Credit, Strength, Viscosity};

/// Returns what is left of `strength` after `elapsed`:
/// `strength × e^(−elapsed ÷ (fade activity × viscosity))`.
pub fn strength_after(
    strength: Strength,
    elapsed: Activity,
    viscosity: Viscosity,
    rules: &FadeSettings,
) -> Strength {
    // Dividing twice keeps a tiny viscosity from making this 0 ÷ 0.
    let faded = elapsed.as_f64() / rules.fade_activity.as_f64() / viscosity.as_f64();
    strength.scaled(libm::exp(-faded))
}

/// Returns `strength` with its share of the boost added, up to the ceiling.
pub fn strengthened(strength: Strength, credit: Credit, rules: &FadeSettings) -> Strength {
    strength.raised(rules.boost.scaled(credit.as_f64()), rules.ceiling)
}

/// Returns how much activity it takes for a piece at `strength` to fall to the
/// floor.
pub fn activity_left(strength: Strength, viscosity: Viscosity, rules: &FadeSettings) -> Activity {
    if strength <= rules.floor {
        return Activity::NONE;
    }
    // Every factor is above 0, so this can be too large but can't be NaN.
    rules
        .fade_activity
        .times(libm::log(strength.as_f64() / rules.floor.as_f64()))
        .times(viscosity.as_f64())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::tests::fading;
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
    fn strengthening_adds_a_share_of_the_boost_up_to_the_ceiling() -> TestResult {
        let rules = fading()?;
        let half = strengthened(Strength::FORMED, Credit::new(0.5)?, &rules);
        let full = strengthened(Strength::new(1.2)?, Credit::FULL, &rules);
        assert_eq!((half, full), (Strength::new(1.25)?, rules.ceiling));
        Ok(())
    }

    proptest! {
        #[test]
        fn strength_reaches_the_floor_when_nothing_is_left(
            strength in 0.06_f64..1.5,
            viscosity in 0.01_f64..1_000.0,
        ) {
            let rules = fading().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let (strength, viscosity) = (Strength::new(strength)?, Viscosity::new(viscosity)?);
            let left = activity_left(strength, viscosity, &rules);
            let at_the_end = strength_after(strength, left, viscosity, &rules);
            prop_assert!((at_the_end.as_f64() - rules.floor.as_f64()).abs() < 1e-9);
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
