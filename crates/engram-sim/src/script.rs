use std::time::Duration;

use acton_engram::{
    Activity, CreditTotal, Curve, EmbeddingLength, FadeSettings, MatchSettings, Probability, Rules,
    Strength, Time, TokenCount, Viscosity,
};

use crate::error::SimError;

/// The settings that a simulated conversation runs under. Everything else
/// comes from the seed.
#[derive(Debug, Clone, PartialEq)]
pub struct Script {
    /// The rules of the memory.
    pub rules: Rules,
    /// The viscosities that pieces are given.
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
    /// What each recall may spend.
    pub budget: TokenCount,
}

impl Script {
    /// Returns a conversation of `days` days with several messages a day and no
    /// heartbeat. Its activity is the number of tokens in the messages.
    ///
    /// The settings are placeholders that give a run plenty of fading, credit
    /// and full budgets. They aren't recommendations.
    ///
    /// # Errors
    ///
    /// Returns [`SimError`] if a setting is invalid.
    pub fn standard(days: u32) -> Result<Self, SimError> {
        let day = Duration::from_hours(24);
        let fading = FadeSettings {
            fade_activity: Activity::new(15_000.0)?,
            curve: Curve::EXPONENTIAL,
            floor: Strength::new(0.05)?,
            boost: Strength::new(0.5)?,
            boost_halves_at: CreditTotal::new(5.0)?,
            missed_chance: Activity::new(7_500.0)?,
            ceiling: Strength::new(1.5)?,
        };
        let matching = MatchSettings {
            slope: 12.0,
            middle: 0.7,
            least_probability: Probability::new(0.1)?,
            embedding_length: EmbeddingLength::new(8)?,
        };
        Ok(Self {
            rules: Rules::new(fading, matching)?,
            viscosities: [1.0, 2.0, 4.0, 8.0, 16.0]
                .into_iter()
                .map(Viscosity::new)
                .collect::<Result<_, _>>()?,
            starts_at: Time::from_unix_millis(1_798_761_600_000)?,
            lasts: day * days,
            longest_wait: Duration::from_hours(8),
            counted_tokens: 2_000,
            heartbeat: None,
            budget: TokenCount::new(120),
        })
    }

    /// Changes the curve that pieces fade along.
    ///
    /// # Errors
    ///
    /// Returns [`SimError`] if the rules don't work with it.
    pub fn with_curve(mut self, curve: Curve) -> Result<Self, SimError> {
        let fading = FadeSettings {
            curve,
            ..self.rules.fading().clone()
        };
        self.rules = Rules::new(fading, self.rules.matching().clone())?;
        Ok(self)
    }

    /// Adds a heartbeat.
    #[must_use]
    pub const fn with_heartbeat(mut self, every: Duration) -> Self {
        self.heartbeat = Some(every);
        self
    }
}
