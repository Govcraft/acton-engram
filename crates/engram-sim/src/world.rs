use acton_engram::{
    Credit, Embedding, ExperienceId, MemoryText, MissedChance, NewExperience, NewPiece, PieceId,
    RandomBytes, Recalled, Time, TokenCount,
};
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::time::Duration;

use crate::error::SimError;
use crate::script::Script;

/// How many subjects the made-up conversation keeps coming back to.
const TOPICS: usize = 12;

/// Everything about a run that isn't decided by the memory: what is said, what
/// is worth remembering, and which recalled pieces help. All of it comes from
/// the seed.
#[derive(Debug)]
pub struct World {
    random: ChaCha8Rng,
    topics: Vec<Vec<f32>>,
}

impl World {
    pub fn new(seed: u64, script: &Script) -> Self {
        let mut random = ChaCha8Rng::seed_from_u64(seed);
        let length = script.rules.matching().embedding_length.as_usize();
        let topics = (0..TOPICS)
            .map(|_| {
                (0..length)
                    .map(|_| random.random_range(-1.0..1.0))
                    .collect()
            })
            .collect();
        Self { random, topics }
    }

    pub fn wait(&mut self, longest: Duration) -> Duration {
        let shortest = Duration::from_secs(1).min(longest);
        self.random.random_range(shortest..=longest)
    }

    /// Makes up the length of the next message. One in twenty has a pasted log.
    pub fn message_tokens(&mut self) -> u32 {
        let tokens = if self.random.random_bool(0.05) {
            5_000..=50_000
        } else {
            20..=1_000
        };
        self.random.random_range(tokens)
    }

    /// Picks what the next message is about. Low-numbered topics come up most,
    /// so some memories are used often and others hardly ever.
    pub fn topic(&mut self) -> usize {
        let highest = self.random.random_range(1..=TOPICS);
        self.random.random_range(0..highest)
    }

    pub fn embedding(&mut self, topic: usize) -> Result<Embedding, SimError> {
        let center = self.topics.get(topic).cloned().unwrap_or_default();
        let values = center
            .into_iter()
            .map(|value| value + self.random.random_range(-0.4..0.4))
            .collect();
        Ok(Embedding::new(values)?)
    }

    pub fn random_bytes(&mut self) -> RandomBytes {
        RandomBytes::new(self.random.random())
    }

    /// Makes up an experience to remember, for about three messages in four.
    pub fn experience(
        &mut self,
        now: Time,
        topic: usize,
        script: &Script,
    ) -> Result<Option<NewExperience>, SimError> {
        if !self.random.random_bool(0.75) {
            return Ok(None);
        }
        let pieces = (0..self.random.random_range(1..=6))
            .map(|number| self.piece(now, topic, number, script))
            .collect::<Result<_, _>>()?;
        let gist = MemoryText::new(format!("something about topic {topic}"))?;
        let gist_tokens = TokenCount::new(self.random.random_range(2..=8));
        Ok(Some(NewExperience::new(gist, gist_tokens, pieces)?))
    }

    fn piece(
        &mut self,
        now: Time,
        topic: usize,
        number: u16,
        script: &Script,
    ) -> Result<NewPiece, SimError> {
        let viscosity = script
            .viscosities
            .choose(&mut self.random)
            .copied()
            .unwrap_or(acton_engram::Viscosity::NORMAL);
        let piece = NewPiece::new(
            MemoryText::new(format!("detail {number} of topic {topic}"))?,
            self.embedding(topic)?,
            TokenCount::new(self.random.random_range(3..=15)),
            viscosity,
        );
        Ok(if self.random.random_bool(0.1) {
            piece.ending_at(now.after(self.wait(Duration::from_hours(24 * 30))))
        } else {
            piece
        })
    }

    /// Decides what each recalled piece earns. Most earn their probability. A
    /// check of the answer finds that some did nothing and some were vital.
    pub fn credit(&mut self, recalled: &[Recalled]) -> Vec<(PieceId, Credit)> {
        recalled
            .iter()
            .flat_map(|experience| &experience.pieces)
            .map(|piece| {
                let credit = match self.random.random_range(0..10) {
                    0 => Credit::NONE,
                    1 => Credit::FULL,
                    _ => Credit::from(piece.probability),
                };
                (piece.id.clone(), credit)
            })
            .collect()
    }

    /// Decides which recalled pieces missed a chance to help. A check of the
    /// answer finds one for about one piece in five.
    pub fn missed(&mut self, recalled: &[Recalled]) -> Vec<(PieceId, MissedChance)> {
        recalled
            .iter()
            .flat_map(|experience| &experience.pieces)
            .filter(|_| self.random.random_ratio(1, 5))
            .map(|piece| (piece.id.clone(), MissedChance::from(piece.probability)))
            .collect()
    }

    /// Picks a living experience for about one message in `one_in`.
    pub fn pick(&mut self, alive: &[ExperienceId], one_in: u32) -> Option<ExperienceId> {
        self.random
            .random_ratio(1, one_in)
            .then(|| alive.choose(&mut self.random).cloned())
            .flatten()
    }
}
