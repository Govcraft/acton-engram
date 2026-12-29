use std::time::Duration;

use acton_engram::{
    Activity, CreditTotal, Curve, EmbeddingLength, FadeSettings, Hops, Matching, Probability,
    Rivals, Rules, Strength, Time, TokenCount, Viscosity, WakeSettings,
};

use crate::error::SimError;

/// The settings that a simulated conversation runs under. Everything else
/// comes from the seed.
#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    /// The rules of the memory.
    pub rules: Rules,
    /// The viscosities that traces are given.
    pub viscosities: Vec<Viscosity>,
    /// When the conversation begins.
    pub starts_at: Time,
    /// How long it goes on.
    pub lasts: Duration,
    /// The longest wait between two messages.
    pub longest_wait: Duration,
    /// The most tokens of one message that count as activity, so that a pasted
    /// log doesn't age everything at once.
    pub counted_tokens: u32,
    /// How often the memory is told to fade between messages, if ever.
    pub heartbeat: Option<Duration>,
    /// Whether the memory is saved and loaded again after every call.
    pub reload: bool,
    /// What each waking may spend.
    pub budget: TokenCount,
}

impl Script {
    /// Returns a conversation of `days` days with several messages a day and no
    /// heartbeat. Its activity is the number of tokens in the messages.
    ///
    /// The settings are placeholders that give a run plenty of fading, credit,
    /// associations and full budgets. They aren't recommendations.
    ///
    /// # Errors
    ///
    /// Returns [`SimError`] if a setting is invalid.
    pub fn standard(days: u32) -> Result<Self, SimError> {
        let day = Duration::from_hours(24);
        let traces = FadeSettings {
            fade_activity: Activity::new(8_000.0)?,
            curve: Curve::EXPONENTIAL,
            formed: Strength::ONE,
            floor: Strength::new(0.05)?,
            boost: Strength::new(0.5)?,
            boost_halves_at: CreditTotal::new(5.0)?,
            ceiling: Strength::new(1.5)?,
        };
        let associations = FadeSettings {
            fade_activity: Activity::new(5_000.0)?,
            formed: Strength::new(0.5)?,
            ceiling: Strength::ONE,
            ..traces
        };
        let matching = Matching {
            slope: 2.4,
            middle: 1.0,
            rivals: Rivals {
                most: 20,
                usual: 0.5,
                usual_spread: 0.2,
            },
        };
        let waking = WakeSettings {
            traces: matching,
            situations: Matching {
                slope: 1.6,
                middle: 1.4,
                rivals: Rivals {
                    most: 10,
                    usual: 0.4,
                    usual_spread: 0.25,
                },
            },
            learned_from_use: Probability::new(0.4)?,
            hops: Hops::new(2)?,
            passed_on: Probability::new(0.5)?,
            ease: 0.5,
            thrift: 1.0,
            least_probability: Probability::new(0.1)?,
            missed_chance: Activity::new(4_000.0)?,
            embedding_length: EmbeddingLength::new(8)?,
        };
        Ok(Self {
            rules: Rules::new(traces, associations, waking)?,
            viscosities: [1.0, 2.0, 4.0, 8.0, 16.0]
                .into_iter()
                .map(Viscosity::new)
                .collect::<Result<_, _>>()?,
            starts_at: Time::from_unix_millis(1_798_761_600_000)?,
            lasts: day * days,
            longest_wait: Duration::from_hours(8),
            counted_tokens: 2_000,
            heartbeat: None,
            reload: false,
            budget: TokenCount::new(60),
        })
    }

    /// Changes the curve that traces and associations fade along.
    ///
    /// # Errors
    ///
    /// Returns [`SimError`] if the rules don't work with it.
    pub fn with_curve(mut self, curve: Curve) -> Result<Self, SimError> {
        let along = |settings: &FadeSettings| FadeSettings {
            curve,
            ..settings.clone()
        };
        self.rules = Rules::new(
            along(self.rules.traces()),
            along(self.rules.associations()),
            self.rules.waking().clone(),
        )?;
        Ok(self)
    }

    /// Saves the memory and loads it again after every call.
    #[must_use]
    pub const fn with_reloads(mut self) -> Self {
        self.reload = true;
        self
    }

    /// Adds a heartbeat.
    #[must_use]
    pub const fn with_heartbeat(mut self, every: Duration) -> Self {
        self.heartbeat = Some(every);
        self
    }
}
