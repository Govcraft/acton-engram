//! How strength falls over time, as pure functions.

use core::time::Duration;

use crate::rules::FadeSettings;
use crate::types::{Credit, Strength, Viscosity};

/// Returns what is left of `strength` after `elapsed`:
/// `strength × e^(−elapsed ÷ (fade time × viscosity))`.
pub fn strength_after(
    strength: Strength,
    elapsed: Duration,
    viscosity: Viscosity,
    rules: &FadeSettings,
) -> Strength {
    // Dividing twice keeps a tiny viscosity from making this 0 ÷ 0.
    let fade_times = elapsed.as_secs_f64() / rules.fade_time.as_secs_f64() / viscosity.as_f64();
    strength.scaled(libm::exp(-fade_times))
}

/// Returns `strength` with its share of the boost added, up to the ceiling.
pub fn strengthened(strength: Strength, credit: Credit, rules: &FadeSettings) -> Strength {
    strength.raised(rules.boost.scaled(credit.as_f64()), rules.ceiling)
}

/// Returns how long a piece at `strength` takes to fall to the floor, or
/// [`Duration::MAX`] if that is too long to hold.
pub fn time_left(strength: Strength, viscosity: Viscosity, rules: &FadeSettings) -> Duration {
    if strength <= rules.floor {
        return Duration::ZERO;
    }
    // Every factor is above 0, so this can overflow but can't be NaN.
    let seconds = libm::log(strength.as_f64() / rules.floor.as_f64())
        * rules.fade_time.as_secs_f64()
        * viscosity.as_f64();
    Duration::try_from_secs_f64(seconds).unwrap_or(Duration::MAX)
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
    fn new_piece_of_normal_viscosity_lasts_ln_20_fade_times() -> TestResult {
        // ln(1 ÷ 0.05) × 5 days = 14.98 days
        let left = time_left(Strength::FORMED, Viscosity::NORMAL, &fading()?);
        let days = left.as_secs_f64() / 86_400.0;
        assert!((days - 14.978_661).abs() < 1e-6, "{days} days");
        Ok(())
    }

    #[test]
    fn doubling_viscosity_doubles_the_time_left() -> TestResult {
        let rules = fading()?;
        let once = time_left(Strength::FORMED, Viscosity::new(3.0)?, &rules);
        let twice = time_left(Strength::FORMED, Viscosity::new(6.0)?, &rules);
        assert!(twice.abs_diff(once * 2) <= Duration::from_nanos(1));
        Ok(())
    }

    #[test]
    fn one_fade_time_leaves_about_37_percent() -> TestResult {
        let rules = fading()?;
        let left = strength_after(
            Strength::FORMED,
            rules.fade_time * 3,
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
        fn strength_reaches_the_floor_when_the_time_left_is_up(
            strength in 0.06_f64..1.5,
            viscosity in 0.01_f64..1_000.0,
        ) {
            let rules = fading().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let (strength, viscosity) = (Strength::new(strength)?, Viscosity::new(viscosity)?);
            let left = time_left(strength, viscosity, &rules);
            let at_the_end = strength_after(strength, left, viscosity, &rules);
            prop_assert!((at_the_end.as_f64() - rules.floor.as_f64()).abs() < 1e-9);
        }
    }

    #[test]
    fn piece_at_the_floor_has_no_time_left() -> TestResult {
        let rules = fading()?;
        let left = time_left(rules.floor, Viscosity::new(f64::MAX)?, &rules);
        assert_eq!(left, Duration::ZERO);
        Ok(())
    }

    #[test]
    fn extreme_viscosity_gives_a_time_instead_of_a_panic() -> TestResult {
        let rules = fading()?;
        let thick = time_left(Strength::FORMED, Viscosity::new(f64::MAX)?, &rules);
        let thin = time_left(Strength::FORMED, Viscosity::new(f64::MIN_POSITIVE)?, &rules);
        assert_eq!((thick, thin), (Duration::MAX, Duration::ZERO));
        Ok(())
    }
}
