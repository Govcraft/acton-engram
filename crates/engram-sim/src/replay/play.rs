use std::collections::{BTreeMap, BTreeSet};

use acton_engram::{
    Activity, Change, Credit, CreditTotal, Curve, Embedding, EmbeddingLength, Engram, FadeSettings,
    MatchSettings, MemoryText, MissedChance, NewExperience, NewPiece, Now, PieceId, PieceNumber,
    Probability, RandomBytes, Recalled, Rules, Strength, Time, TokenCount, Viscosity,
};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::history::{DIMENSIONS, Detail, History, Message};
use crate::error::SimError;
use crate::need::{Arm, Checks};

const GIST_TOKENS: TokenCount = TokenCount::new(4);

/// How a history is replayed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting {
    /// How pieces age.
    pub arm: Arm,
    /// How answers are checked.
    pub checks: Checks,
    /// The most tokens that one recall may spend.
    pub budget: TokenCount,
    /// How similarity becomes a probability.
    pub slope: f64,
    /// The similarity at which the probability is one half.
    pub middle: f64,
}

/// How well a memory served one person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Outcome {
    /// Details that were typed again in a later session.
    pub needed: u32,
    /// Those that recall had just supplied.
    pub found: u32,
    /// Those that the memory still held.
    pub held: u32,
    /// The living pieces at each message, added up.
    pub alive: u64,
    /// The tokens that recalls spent.
    pub tokens: u64,
}

impl Outcome {
    /// The percentage of needed details that recall supplied.
    #[must_use]
    pub fn found_percent(&self) -> f64 {
        100.0 * f64::from(self.found) / f64::from(self.needed.max(1))
    }
}

/// Replays a history and counts how often recall supplies a detail that the
/// person then typed again.
///
/// A detail that is typed again gets full credit if the memory still has it,
/// and is remembered again if not. A piece that was recalled and not needed
/// earns its probability, unless the answer is checked. Then it missed a chance.
///
/// # Errors
///
/// Returns [`SimError`] if a setting is invalid or the memory refuses a call.
pub fn play(history: &History, seed: u64, setting: &Setting) -> Result<Outcome, SimError> {
    let mut memory = Engram::new(rules(setting)?);
    let mut held = Held::default();
    let mut luck = Luck(ChaCha8Rng::seed_from_u64(seed));
    let mut outcome = Outcome::default();
    for (number, message) in (0..).zip(&history.messages) {
        let now = Now::new(
            Time::from_unix_millis(1_798_761_600_000)?,
            Activity::new(message.activity)?,
        );
        held.drop_faded(&memory.fade(now)?);
        let cue = Embedding::new(message.cue.clone())?;
        let recalled = memory.recall(now, &cue, setting.budget)?;
        outcome.count(message, &held, &recalled);

        let (again, new): (Vec<_>, Vec<_>) = message
            .details
            .iter()
            .partition(|detail| held.pieces.contains_key(&detail.place));
        let mut credit: Vec<_> = again
            .iter()
            .filter_map(|detail| Some((held.pieces.get(&detail.place)?.clone(), Credit::FULL)))
            .collect();
        let mut missed = Vec::new();
        let checked = luck.draw(number, usize::MAX) < setting.checks.rate;
        let used: BTreeSet<usize> = again.iter().map(|detail| detail.place).collect();
        for piece in recalled.iter().flat_map(|experience| &experience.pieces) {
            let Some(place) = held.places.get(&piece.id).copied() else {
                continue;
            };
            if used.contains(&place) {
                continue;
            }
            if !checked {
                credit.push((piece.id.clone(), Credit::from(piece.probability)));
            } else if luck.draw(number, place) < setting.checks.wrong {
                credit.push((piece.id.clone(), Credit::FULL));
            } else {
                missed.push((piece.id.clone(), MissedChance::from(piece.probability)));
            }
        }
        memory.reinforce(now, &credit)?;
        held.drop_faded(&memory.weaken(now, &missed)?);
        if !new.is_empty() {
            let mut bytes = [0; RandomBytes::LEN];
            bytes[..8].copy_from_slice(&u64::from(number).to_be_bytes());
            let formed = memory.remember(now, RandomBytes::new(bytes), experience(&new)?)?;
            held.add(&formed, &new);
        }
        outcome.alive += held.pieces.len() as u64;
    }
    Ok(outcome)
}

fn rules(setting: &Setting) -> Result<Rules, SimError> {
    let arm = setting.arm;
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
        slope: setting.slope,
        middle: setting.middle,
        least_probability: Probability::new(0.001)?,
        embedding_length: EmbeddingLength::new(DIMENSIONS)?,
    };
    Ok(Rules::new(fading, matching)?)
}

fn experience(details: &[&Detail]) -> Result<NewExperience, SimError> {
    let pieces = details
        .iter()
        .map(|detail| {
            Ok(NewPiece::new(
                MemoryText::new(format!("detail {}", detail.place))?,
                Embedding::new(detail.phrase.clone())?,
                TokenCount::new(detail.tokens),
                Viscosity::new(1.0)?,
            ))
        })
        .collect::<Result<_, SimError>>()?;
    let gist = MemoryText::new("a message".to_owned())?;
    Ok(NewExperience::new(gist, GIST_TOKENS, pieces)?)
}

/// The pieces that are alive, both ways round.
#[derive(Debug, Default)]
struct Held {
    pieces: BTreeMap<usize, PieceId>,
    places: BTreeMap<PieceId, usize>,
}

impl Held {
    fn add(&mut self, changes: &[Change], details: &[&Detail]) {
        for change in changes {
            let Change::Formed { id, pieces } = change else {
                continue;
            };
            for (number, detail) in (0..*pieces).zip(details) {
                let piece = PieceId::new(id.clone(), PieceNumber::new(number));
                self.pieces.insert(detail.place, piece.clone());
                self.places.insert(piece, detail.place);
            }
        }
    }

    fn drop_faded(&mut self, changes: &[Change]) {
        for change in changes {
            if let Change::PieceFaded { piece, .. } = change
                && let Some(place) = self.places.remove(piece)
            {
                self.pieces.remove(&place);
            }
        }
    }
}

/// Numbers from 0 to 1 that depend only on the seed, the message and the
/// detail, so every setting has the same luck.
struct Luck(ChaCha8Rng);

impl Luck {
    fn draw(&mut self, message: u32, place: usize) -> f64 {
        self.0.set_stream(place as u64);
        self.0.set_word_pos(u128::from(message) * 16);
        self.0.random()
    }
}

impl Outcome {
    fn count(&mut self, message: &Message, held: &Held, recalled: &[Recalled]) {
        let supplied: BTreeSet<usize> = recalled
            .iter()
            .flat_map(|experience| &experience.pieces)
            .filter_map(|piece| held.places.get(&piece.id).copied())
            .collect();
        for detail in message.details.iter().filter(|detail| detail.needed) {
            self.needed += 1;
            self.held += u32::from(held.pieces.contains_key(&detail.place));
            self.found += u32::from(supplied.contains(&detail.place));
        }
        self.tokens += recalled
            .iter()
            .map(|experience| u64::from(experience.tokens.as_u32()))
            .sum::<u64>();
    }
}
