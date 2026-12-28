//! How strength falls over time, as pure functions.

use core::time::Duration;

use crate::rules::FadeSettings;
use crate::types::{Strength, Viscosity};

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
    use core::error::Error;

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
