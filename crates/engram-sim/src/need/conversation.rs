use acton_engram::{
    Activity, Embedding, MemoryText, NewExperience, NewPiece, TokenCount, Viscosity,
};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::Pattern;
use crate::error::SimError;

/// The length of every made-up embedding.
pub const DIMENSIONS: usize = 16;

const MESSAGES: u32 = 1_500;
const TOPICS: usize = 30;

/// A conversation whose needs are known. It is the same whatever the memory
/// does, so different rules can be compared on it.
#[derive(Debug, Clone)]
pub struct Conversation {
    pub(super) messages: Vec<Message>,
    pub(super) pieces: Vec<Fact>,
}

/// One message.
#[derive(Debug, Clone)]
pub struct Message {
    /// The tokens of the conversation so far, with a cap on each message.
    pub activity: Activity,
    pub cue: Embedding,
    /// The piece that answers it, as a place in the conversation's pieces. The
    /// memory may have lost it. A message that isn't a question needs none.
    pub needs: Option<usize>,
    /// What the message gives to remember, and the place of its first piece.
    pub new: Option<(usize, NewExperience)>,
}

/// What is known about a piece from the outside.
#[derive(Debug, Clone)]
pub struct Fact {
    pub critical: bool,
    direction: Vec<f64>,
    topic: usize,
    formed: u32,
    /// The message after which nobody needs it, for a useful piece.
    useful_until: Option<f64>,
}

impl Conversation {
    /// Makes up a conversation from a seed.
    ///
    /// # Errors
    ///
    /// Returns [`SimError`] if a made-up value is invalid.
    pub fn new(seed: u64, pattern: Pattern) -> Result<Self, SimError> {
        let mut random = ChaCha8Rng::seed_from_u64(seed);
        let topics = (0..TOPICS).map(|_| direction(&mut random)).collect();
        let mut maker = Maker {
            random,
            pattern,
            topics,
            pieces: Vec::new(),
        };
        let mut activity = Activity::NONE;
        let messages = (0..MESSAGES)
            .map(|number| {
                activity = activity.after(maker.tokens()?);
                maker.message(number, activity)
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            messages,
            pieces: maker.pieces,
        })
    }
}

struct Maker {
    random: ChaCha8Rng,
    pattern: Pattern,
    topics: Vec<Vec<f64>>,
    pieces: Vec<Fact>,
}

impl Maker {
    /// The counted tokens of a message. One in twenty has a pasted log and
    /// reaches the cap.
    fn tokens(&mut self) -> Result<Activity, SimError> {
        let has_log = self.random.random_bool(0.05);
        let typed: u32 = self.random.random_range(20..=1_000);
        Ok(Activity::new(if has_log { 2_000.0 } else { typed.into() })?)
    }

    fn message(&mut self, number: u32, activity: Activity) -> Result<Message, SimError> {
        let is_question = self.random.random_bool(0.6);
        // Critical pieces are asked about whether or not their topic is a common
        // one.
        let any_topic =
            is_question && self.pattern == Pattern::Critical && self.random.random_bool(0.1);
        let topic = if any_topic {
            self.random.random_range(0..TOPICS)
        } else {
            self.topic()
        };
        let needs = is_question.then(|| self.needed(number, topic)).flatten();
        let about = needs
            .and_then(|place| self.pieces.get(place))
            .map(|piece| piece.direction.clone())
            .or_else(|| self.topics.get(topic).cloned())
            .unwrap_or_default();
        let cue = embedding(&self.near(&about, 0.5))?;
        let new = self
            .random
            .random_bool(0.5)
            .then(|| self.experience(number, topic))
            .transpose()?;
        Ok(Message {
            activity,
            cue,
            needs,
            new,
        })
    }

    /// Picks a topic. Low-numbered ones come up most.
    fn topic(&mut self) -> usize {
        let highest = self.random.random_range(1..=TOPICS);
        self.random.random_range(0..highest)
    }

    /// Picks the piece that a question about `topic` needs, if there is one.
    fn needed(&mut self, number: u32, topic: usize) -> Option<usize> {
        let critical = self.pattern == Pattern::Critical && self.random.random_bool(0.1);
        let chances: Vec<(usize, f64)> = self
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| piece.topic == topic)
            .map(|(place, piece)| (place, piece.chance(number, self.pattern, critical)))
            .filter(|(_, chance)| *chance > 0.0)
            .collect();
        let total: f64 = chances.iter().map(|(_, chance)| chance).sum();
        let mut left = self.random.random::<f64>() * total;
        chances
            .iter()
            .find(|(_, chance)| {
                left -= chance;
                left <= 0.0
            })
            .or_else(|| chances.last())
            .map(|(place, _)| *place)
    }

    fn experience(
        &mut self,
        number: u32,
        topic: usize,
    ) -> Result<(usize, NewExperience), SimError> {
        let first = self.pieces.len();
        let pieces = (0..self.random.random_range(1..=6))
            .map(|_| self.piece(number, topic))
            .collect::<Result<_, _>>()?;
        let gist = MemoryText::new(format!("about topic {topic}"))?;
        let gist_tokens = TokenCount::new(self.random.random_range(2..=8));
        Ok((first, NewExperience::new(gist, gist_tokens, pieces)?))
    }

    fn piece(&mut self, number: u32, topic: usize) -> Result<NewPiece, SimError> {
        let useful = self.random.random_bool(0.3);
        let critical = self.pattern == Pattern::Critical && self.random.random_bool(0.03);
        // The level is a guess at how useful the piece is, and right about it
        // more often than not.
        let level: i32 = if critical {
            4
        } else if self.random.random_bool(0.5) {
            self.random.random_range(0..=2) + if useful { 2 } else { 0 }
        } else {
            self.random.random_range(0..=4)
        };
        let center = self.topics.get(topic).cloned().unwrap_or_default();
        let direction = self.near(&center, 0.6);
        let lasts = -libm::log(1.0 - self.random.random::<f64>()) * 300.0;
        let useful_until = useful.then(|| match self.pattern {
            Pattern::Changing | Pattern::Critical => f64::from(number + 1) + lasts,
            Pattern::Lasting | Pattern::Recent | Pattern::Even => f64::INFINITY,
        });
        let piece = NewPiece::new(
            MemoryText::new(format!("detail of topic {topic}"))?,
            embedding(&direction)?,
            TokenCount::new(self.random.random_range(3..=15)),
            Viscosity::new(2.0_f64.powi(level))?,
        );
        self.pieces.push(Fact {
            critical,
            direction,
            topic,
            formed: number,
            useful_until,
        });
        Ok(piece)
    }

    /// Returns a direction near `center`. The larger `noise`, the further away.
    fn near(&mut self, center: &[f64], noise: f64) -> Vec<f64> {
        let other = direction(&mut self.random);
        let sum: Vec<f64> = center
            .iter()
            .zip(other)
            .map(|(center, other)| center + noise * other)
            .collect();
        unit(&sum)
    }
}

impl Fact {
    fn chance(&self, now: u32, pattern: Pattern, critical: bool) -> f64 {
        let certain = |needed: bool| if needed { 1.0 } else { 0.0 };
        let useful = self
            .useful_until
            .is_some_and(|until| f64::from(now) < until);
        match pattern {
            Pattern::Lasting | Pattern::Changing => certain(useful),
            Pattern::Recent => {
                let age = now.saturating_sub(self.formed);
                libm::exp(-f64::from(age) / 150.0)
            }
            Pattern::Even => 1.0,
            Pattern::Critical if critical => certain(self.critical),
            Pattern::Critical => certain(useful && !self.critical),
        }
    }
}

/// Returns a random direction, spread evenly.
fn direction(random: &mut ChaCha8Rng) -> Vec<f64> {
    let values: Vec<f64> = (0..DIMENSIONS)
        .map(|_| {
            // The Box-Muller transform gives normally distributed values.
            let radius = (-2.0 * libm::log(1.0 - random.random::<f64>())).sqrt();
            radius * libm::cos(std::f64::consts::TAU * random.random::<f64>())
        })
        .collect();
    unit(&values)
}

fn unit(values: &[f64]) -> Vec<f64> {
    let length = values.iter().map(|value| value * value).sum::<f64>().sqrt();
    values.iter().map(|value| value / length).collect()
}

fn embedding(values: &[f64]) -> Result<Embedding, SimError> {
    #[expect(clippy::cast_possible_truncation, reason = "embeddings are f32")]
    let values = values.iter().map(|value| *value as f32).collect();
    Ok(Embedding::new(values)?)
}
