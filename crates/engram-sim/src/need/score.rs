use std::collections::BTreeMap;

use acton_engram::{
    Activity, Change, Credit, CreditTotal, Curve, EmbeddingLength, Engram, ExperienceId,
    FadeSettings, MatchSettings, MissedChance, Now, PieceId, Probability, RandomBytes, Recalled,
    Rules, Strength, Time, TokenCount,
};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::Conversation;
use super::conversation::{DIMENSIONS, Message};
use crate::error::SimError;

/// The settings that are compared.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arm {
    /// How much activity adds 1 to the age of a piece of normal viscosity.
    pub fade_activity: Activity,
    /// How many ages a full missed chance counts as.
    pub missed_ages: f64,
}

/// How answers are checked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Checks {
    /// The share of messages whose answer is checked, from 0 to 1.
    pub rate: f64,
    /// The chance that a check gets one piece wrong, from 0 to 1.
    pub wrong: f64,
}

/// How well a memory served one conversation, after its first third.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Score {
    /// Questions that needed a piece.
    pub questions: u32,
    /// Those whose piece was recalled.
    pub found: u32,
    /// Questions that needed a critical piece.
    pub critical_questions: u32,
    /// Those whose piece was recalled.
    pub critical_found: u32,
    /// Messages.
    pub messages: u32,
    /// The living pieces at each message, added up.
    pub alive: u64,
    /// The tokens that recalls spent.
    pub tokens: u64,
}

/// Runs a conversation through a memory and counts how often a question finds
/// the piece it needs.
///
/// Pieces shown for a message that isn't checked earn their probability. When a
/// message is checked, a piece that was needed earns full credit, and any other
/// piece earns none and missed a chance.
///
/// # Errors
///
/// Returns [`SimError`] if a setting is invalid or the memory refuses a call.
pub fn score(
    conversation: &Conversation,
    seed: u64,
    arm: Arm,
    checks: Checks,
    budget: TokenCount,
) -> Result<Score, SimError> {
    let mut trial = Trial {
        memory: Engram::new(rules(arm)?),
        places: BTreeMap::new(),
        random: ChaCha8Rng::seed_from_u64(seed),
        checks,
        budget,
    };
    let mut score = Score::default();
    let skipped = conversation.messages.len() / 3;
    for (number, message) in (0..).zip(&conversation.messages) {
        let now = Now::new(Time::from_unix_millis(1_798_761_600_000)?, message.activity);
        trial.memory.fade(now)?;
        let found = trial.memory.recall(now, &message.cue, budget)?;
        if usize::try_from(number).is_ok_and(|number| number >= skipped) {
            score.count(conversation, message, &trial, &found);
        }
        trial.learn(now, number, message, &found)?;
        trial.remember(now, number, message)?;
    }
    Ok(score)
}

fn rules(arm: Arm) -> Result<Rules, SimError> {
    let fading = FadeSettings {
        fade_activity: arm.fade_activity,
        curve: Curve::EXPONENTIAL,
        floor: Strength::new(0.05)?,
        boost: Strength::new(0.5)?,
        boost_halves_at: CreditTotal::new(5.0)?,
        missed_chance: Activity::new(arm.fade_activity.as_f64() * arm.missed_ages)?,
        ceiling: Strength::new(1.5)?,
    };
    let matching = MatchSettings {
        slope: 12.0,
        middle: 0.7,
        least_probability: Probability::new(0.1)?,
        embedding_length: EmbeddingLength::new(DIMENSIONS)?,
    };
    Ok(Rules::new(fading, matching)?)
}

struct Trial {
    memory: Engram,
    /// The place of each experience's first piece in the conversation.
    places: BTreeMap<ExperienceId, usize>,
    random: ChaCha8Rng,
    checks: Checks,
    budget: TokenCount,
}

impl Trial {
    fn place(&self, piece: &PieceId) -> Option<usize> {
        let first = self.places.get(piece.experience())?;
        Some(first + usize::from(piece.number().as_u16()))
    }

    /// Gives a number from 0 to 1 that depends only on the seed, the message
    /// and the piece. Every arm then has the same luck.
    fn luck(&mut self, number: u32, place: usize) -> f64 {
        self.random.set_stream(place as u64);
        self.random.set_word_pos(u128::from(number) * 16);
        self.random.random()
    }

    fn learn(
        &mut self,
        now: Now,
        number: u32,
        message: &Message,
        found: &[Recalled],
    ) -> Result<(), SimError> {
        let checked = self.luck(number, usize::MAX) < self.checks.rate;
        let mut credit = Vec::new();
        let mut missed = Vec::new();
        for piece in found.iter().flat_map(|experience| &experience.pieces) {
            let Some(place) = self.place(&piece.id) else {
                continue;
            };
            if !checked {
                credit.push((piece.id.clone(), Credit::from(piece.probability)));
                continue;
            }
            let wrong = self.luck(number, place) < self.checks.wrong;
            if (message.needs == Some(place)) == wrong {
                missed.push((piece.id.clone(), MissedChance::from(piece.probability)));
            } else {
                credit.push((piece.id.clone(), Credit::FULL));
            }
        }
        self.memory.reinforce(now, &credit)?;
        self.memory.weaken(now, &missed)?;
        Ok(())
    }

    fn remember(&mut self, now: Now, number: u32, message: &Message) -> Result<(), SimError> {
        let Some((first, new)) = &message.new else {
            return Ok(());
        };
        let mut bytes = [0; RandomBytes::LEN];
        bytes[..8].copy_from_slice(&u64::from(number).to_be_bytes());
        let changes = self
            .memory
            .remember(now, RandomBytes::new(bytes), new.clone())?;
        for change in changes {
            if let Change::Formed { id, .. } = change {
                self.places.insert(id, *first);
            }
        }
        Ok(())
    }
}

impl Score {
    fn count(
        &mut self,
        conversation: &Conversation,
        message: &Message,
        trial: &Trial,
        found: &[Recalled],
    ) {
        let spent: u32 = found
            .iter()
            .map(|experience| experience.tokens.as_u32())
            .sum();
        self.messages += 1;
        self.alive += trial.memory.pieces().count() as u64;
        self.tokens += u64::from(spent.min(trial.budget.as_u32()));
        let Some(needed) = message.needs else {
            return;
        };
        let hit = found
            .iter()
            .flat_map(|experience| &experience.pieces)
            .any(|piece| trial.place(&piece.id) == Some(needed));
        let critical = conversation
            .pieces
            .get(needed)
            .is_some_and(|piece| piece.critical);
        self.questions += 1;
        self.found += u32::from(hit);
        self.critical_questions += u32::from(critical);
        self.critical_found += u32::from(critical && hit);
    }

    /// The percentage of questions that found their piece.
    #[must_use]
    pub fn found_percent(&self) -> f64 {
        percent(self.found, self.questions)
    }

    /// The percentage of questions about critical pieces that found theirs.
    #[must_use]
    pub fn critical_percent(&self) -> f64 {
        percent(self.critical_found, self.critical_questions)
    }
}

fn percent(part: u32, whole: u32) -> f64 {
    100.0 * f64::from(part) / f64::from(whole.max(1))
}
