//! The settings that decide how a memory fades and matches.

mod fade_settings;
mod invalid_rules;
mod match_settings;

pub use fade_settings::FadeSettings;
pub use invalid_rules::InvalidRules;
pub use match_settings::MatchSettings;

/// Settings that have been checked and can run a memory.
///
/// There is no default, because no setting has been shown to be a good one
/// yet. Choose them from measurements.
///
/// ```
/// use acton_engram::{
///     Activity, CreditTotal, Curve, EmbeddingLength, FadeSettings, MatchSettings, Probability,
///     Rules, Strength,
/// };
///
/// let rules = Rules::new(
///     FadeSettings {
///         fade_activity: Activity::new(500.0)?,
///         curve: Curve::EXPONENTIAL,
///         floor: Strength::new(0.05)?,
///         boost: Strength::new(0.5)?,
///         boost_halves_at: CreditTotal::new(5.0)?,
///         missed_chance: Activity::new(250.0)?,
///         ceiling: Strength::new(1.5)?,
///     },
///     MatchSettings {
///         slope: 12.0,
///         middle: 0.7,
///         least_probability: Probability::new(0.1)?,
///         embedding_length: EmbeddingLength::new(768)?,
///     },
/// )?;
/// # let _ = rules;
/// # Ok::<(), Box<dyn core::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    fading: FadeSettings,
    matching: MatchSettings,
}

impl Rules {
    /// Checks the settings and joins them.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidRules`] naming the first setting that can't work.
    pub fn new(fading: FadeSettings, matching: MatchSettings) -> Result<Self, InvalidRules> {
        fading.check()?;
        matching.check()?;
        Ok(Self { fading, matching })
    }

    /// Returns the settings for fading.
    #[must_use]
    pub const fn fading(&self) -> &FadeSettings {
        &self.fading
    }

    /// Returns the settings for matching.
    #[must_use]
    pub const fn matching(&self) -> &MatchSettings {
        &self.matching
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::types::{Activity, CreditTotal, Curve, EmbeddingLength, Probability, Strength};
    use alloc::boxed::Box;
    use core::error::Error;

    type TestResult = Result<(), Box<dyn Error>>;

    pub fn fading() -> Result<FadeSettings, Box<dyn Error>> {
        Ok(FadeSettings {
            fade_activity: Activity::new(5.0)?,
            curve: Curve::EXPONENTIAL,
            floor: Strength::new(0.05)?,
            boost: Strength::new(0.5)?,
            boost_halves_at: CreditTotal::new(5.0)?,
            missed_chance: Activity::new(250.0)?,
            ceiling: Strength::new(1.5)?,
        })
    }

    pub fn matching() -> Result<MatchSettings, Box<dyn Error>> {
        Ok(MatchSettings {
            slope: 12.0,
            middle: 0.7,
            least_probability: Probability::new(0.1)?,
            embedding_length: EmbeddingLength::new(2)?,
        })
    }

    #[test]
    fn fading_without_any_activity_is_rejected() -> TestResult {
        let fading = FadeSettings {
            fade_activity: Activity::NONE,
            ..fading()?
        };
        assert_eq!(
            Rules::new(fading, matching()?),
            Err(InvalidRules::NoFadeActivity)
        );
        Ok(())
    }

    #[test]
    fn boost_that_would_never_add_anything_is_rejected() -> TestResult {
        let fading = FadeSettings {
            boost_halves_at: CreditTotal::NONE,
            ..fading()?
        };
        assert_eq!(
            Rules::new(fading, matching()?),
            Err(InvalidRules::NoHalvingCredit)
        );
        Ok(())
    }

    #[test]
    fn floor_must_be_between_nothing_and_a_new_piece() -> TestResult {
        for floor in [Strength::new(0.0)?, Strength::FORMED] {
            let fading = FadeSettings { floor, ..fading()? };
            assert_eq!(
                Rules::new(fading, matching()?),
                Err(InvalidRules::Floor { floor })
            );
        }
        Ok(())
    }

    #[test]
    fn ceiling_below_a_new_piece_is_rejected() -> TestResult {
        let ceiling = Strength::new(0.9)?;
        let fading = FadeSettings {
            ceiling,
            ..fading()?
        };
        assert_eq!(
            Rules::new(fading, matching()?),
            Err(InvalidRules::Ceiling { ceiling })
        );
        Ok(())
    }

    #[test]
    fn slope_that_would_not_favor_closer_matches_is_rejected() -> TestResult {
        for slope in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let matching = MatchSettings {
                slope,
                ..matching()?
            };
            assert!(matches!(
                Rules::new(fading()?, matching),
                Err(InvalidRules::Slope { .. })
            ));
        }
        Ok(())
    }
}
