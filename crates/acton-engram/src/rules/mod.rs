//! The settings that decide how a memory wakes and fades.

mod fade_settings;
mod invalid_rules;
mod matching;
mod rivals;
mod wake_settings;

pub use fade_settings::FadeSettings;
pub use invalid_rules::{InvalidFading, InvalidMatching, InvalidRules};
pub use matching::Matching;
pub use rivals::Rivals;
pub use wake_settings::WakeSettings;

use crate::saving::{InvalidSave, Reader, Writer, impossible};
use crate::types::Strength;

/// Settings that have been checked and can run a memory.
///
/// There is no default, because no setting has been shown to be a good one
/// yet. Choose them from measurements. The example for the
/// [crate](crate#example) sets all of them.
///
/// # Switching parts off
///
/// Each part of the behavior can be switched off by itself, to measure what it
/// is worth:
///
/// | Without | Set |
/// |---|---|
/// | Spreading | `hops` to [`Hops::NONE`](crate::Hops::NONE) |
/// | Judging against rivals | Both `rivals` to [`Rivals::NONE`] |
/// | Strength in waking | `ease` to 0 |
/// | Tokens in choosing | `thrift` to 0 |
/// | New associations through use | The associations' `boost` to [`Strength::NONE`] |
/// | Learning which cues a trace is used for | `learned_from_use` to [`Probability::ZERO`](crate::Probability::ZERO) |
/// | Strengthening of traces | The traces' `boost` to [`Strength::NONE`] |
/// | Fading | `fade_activity` to [`Activity::MAX`](crate::Activity::MAX) |
/// | Missed chances | `missed_chance` to [`Activity::NONE`](crate::Activity::NONE) |
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    traces: FadeSettings,
    associations: FadeSettings,
    waking: WakeSettings,
}

impl Rules {
    /// Checks the settings and joins them.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidRules`] naming the first setting that can't work.
    pub fn new(
        traces: FadeSettings,
        associations: FadeSettings,
        waking: WakeSettings,
    ) -> Result<Self, InvalidRules> {
        traces.check().map_err(InvalidRules::Traces)?;
        associations.check().map_err(InvalidRules::Associations)?;
        if associations.ceiling > Strength::ONE {
            return Err(InvalidRules::AssociationCeiling {
                ceiling: associations.ceiling,
            });
        }
        waking.check()?;
        Ok(Self {
            traces,
            associations,
            waking,
        })
    }

    pub(crate) fn write(&self, writer: &mut Writer) {
        self.traces.write(writer);
        self.associations.write(writer);
        self.waking.write(writer);
    }

    pub(crate) fn read(reader: &mut Reader<'_>) -> Result<Self, InvalidSave> {
        let (traces, associations) = (FadeSettings::read(reader)?, FadeSettings::read(reader)?);
        Self::new(traces, associations, WakeSettings::read(reader)?)
            .map_err(|_| impossible("its rules can't run a memory"))
    }

    /// Returns how traces fade.
    #[must_use]
    pub const fn traces(&self) -> &FadeSettings {
        &self.traces
    }

    /// Returns how associations fade.
    #[must_use]
    pub const fn associations(&self) -> &FadeSettings {
        &self.associations
    }

    /// Returns how a cue wakes traces.
    #[must_use]
    pub const fn waking(&self) -> &WakeSettings {
        &self.waking
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::types::{Activity, CreditTotal, Curve, EmbeddingLength, Hops, Probability};
    use alloc::boxed::Box;
    use alloc::format;
    use core::error::Error;

    type TestResult = Result<(), Box<dyn Error>>;

    pub fn fading() -> Result<FadeSettings, Box<dyn Error>> {
        Ok(FadeSettings {
            fade_activity: Activity::new(5.0)?,
            curve: Curve::EXPONENTIAL,
            formed: Strength::ONE,
            floor: Strength::new(0.05)?,
            boost: Strength::new(0.5)?,
            boost_halves_at: CreditTotal::new(5.0)?,
            ceiling: Strength::new(1.5)?,
        })
    }

    fn associations() -> Result<FadeSettings, Box<dyn Error>> {
        Ok(FadeSettings {
            formed: Strength::new(0.5)?,
            ceiling: Strength::ONE,
            ..fading()?
        })
    }

    pub fn waking() -> Result<WakeSettings, Box<dyn Error>> {
        let matching = Matching {
            slope: 12.0,
            middle: 0.7,
            rivals: Rivals::NONE,
        };
        Ok(WakeSettings {
            traces: matching,
            situations: matching,
            learned_from_use: Probability::new(0.5)?,
            hops: Hops::new(1)?,
            passed_on: Probability::new(1.0)?,
            ease: 0.0,
            thrift: 1.0,
            least_probability: Probability::new(0.1)?,
            missed_chance: Activity::new(250.0)?,
            embedding_length: EmbeddingLength::new(2)?,
        })
    }

    /// Says what is wrong with the settings, as both kinds of thing that fade.
    fn rejected(broken: FadeSettings, why: InvalidFading) -> TestResult {
        assert_eq!(
            Rules::new(broken.clone(), associations()?, waking()?),
            Err(InvalidRules::Traces(why))
        );
        assert_eq!(
            Rules::new(fading()?, broken, waking()?),
            Err(InvalidRules::Associations(why))
        );
        Ok(())
    }

    #[test]
    fn fading_without_any_activity_is_rejected() -> TestResult {
        let broken = FadeSettings {
            fade_activity: Activity::NONE,
            ..fading()?
        };
        rejected(broken, InvalidFading::NoFadeActivity)
    }

    #[test]
    fn boost_that_would_never_add_anything_is_rejected() -> TestResult {
        let broken = FadeSettings {
            boost_halves_at: CreditTotal::NONE,
            ..fading()?
        };
        rejected(broken, InvalidFading::NoHalvingCredit)
    }

    #[test]
    fn floor_must_be_between_nothing_and_the_start() -> TestResult {
        for floor in [Strength::NONE, Strength::ONE] {
            let formed = Strength::ONE;
            let broken = FadeSettings { floor, ..fading()? };
            rejected(broken, InvalidFading::Floor { floor, formed })?;
        }
        Ok(())
    }

    #[test]
    fn ceiling_below_the_start_is_rejected() -> TestResult {
        let (ceiling, formed) = (Strength::new(0.9)?, Strength::ONE);
        let broken = FadeSettings {
            ceiling,
            ..fading()?
        };
        rejected(broken, InvalidFading::Ceiling { ceiling, formed })
    }

    #[test]
    fn association_that_would_amplify_waking_is_rejected() -> TestResult {
        let ceiling = Strength::new(1.1)?;
        let loud = FadeSettings {
            ceiling,
            ..associations()?
        };
        assert_eq!(
            Rules::new(fading()?, loud, waking()?),
            Err(InvalidRules::AssociationCeiling { ceiling })
        );
        Ok(())
    }

    /// Says what is wrong with the settings, as both kinds of match.
    fn mismatched(broken: Matching, expected: impl Fn(&InvalidMatching) -> bool) -> TestResult {
        for situations in [false, true] {
            let waking = if situations {
                WakeSettings {
                    situations: broken,
                    ..waking()?
                }
            } else {
                WakeSettings {
                    traces: broken,
                    ..waking()?
                }
            };
            let why = match Rules::new(fading()?, associations()?, waking) {
                Err(InvalidRules::SituationMatching(why)) if situations => why,
                Err(InvalidRules::TraceMatching(why)) if !situations => why,
                other => return Err(format!("{other:?}").into()),
            };
            assert!(expected(&why), "{why:?}");
        }
        Ok(())
    }

    #[test]
    fn matching_that_would_not_favor_closer_ones_is_rejected() -> TestResult {
        let base = waking()?.traces;
        for slope in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            mismatched(Matching { slope, ..base }, |why| {
                matches!(why, InvalidMatching::Slope { .. })
            })?;
        }
        for middle in [f64::NAN, f64::INFINITY] {
            mismatched(Matching { middle, ..base }, |why| {
                matches!(why, InvalidMatching::Middle { .. })
            })?;
        }
        for usual in [f64::NAN, f64::INFINITY] {
            let rivals = Rivals {
                usual,
                ..Rivals::NONE
            };
            mismatched(Matching { rivals, ..base }, |why| {
                matches!(why, InvalidMatching::Usual { .. })
            })?;
        }
        for usual_spread in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let rivals = Rivals {
                usual_spread,
                ..Rivals::NONE
            };
            mismatched(Matching { rivals, ..base }, |why| {
                matches!(why, InvalidMatching::UsualSpread { .. })
            })?;
        }
        Ok(())
    }

    #[test]
    fn waking_that_would_not_favor_stronger_or_cheaper_traces_is_rejected() -> TestResult {
        for ease in [-0.1, f64::NAN, f64::INFINITY] {
            let waking = WakeSettings { ease, ..waking()? };
            assert!(matches!(
                Rules::new(fading()?, associations()?, waking),
                Err(InvalidRules::Ease { .. })
            ));
        }
        for thrift in [-0.1, f64::NAN, f64::INFINITY] {
            let waking = WakeSettings {
                thrift,
                ..waking()?
            };
            assert!(matches!(
                Rules::new(fading()?, associations()?, waking),
                Err(InvalidRules::Thrift { .. })
            ));
        }
        Ok(())
    }
}
