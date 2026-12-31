use std::ops::RangeInclusive;
use std::time::Duration;

use acton_engram::{
    Credit, Embedding, EngramId, MemoryText, MissedChance, NewDetail, NewEngram, NewTrace,
    Probability, RandomBytes, Time, TokenCount, TraceId, TraceNumber, Verdict, Viscosity,
};
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::error::SimError;
use crate::script::Script;

/// How many subjects the made-up conversation keeps coming back to.
const TOPICS: usize = 12;

/// Everything about a run that isn't decided by the memory: what is said, what
/// is worth remembering, and which woken traces help. All of it comes from
/// the seed.
#[derive(Debug)]
pub struct World {
    random: ChaCha8Rng,
    topics: Vec<Vec<f32>>,
}

impl World {
    pub fn new(seed: u64, script: &Script) -> Self {
        let mut random = ChaCha8Rng::seed_from_u64(seed);
        let length = script.rules.waking().embedding_length.as_usize();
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

    /// Makes up the message in which something was told again, for one waking in
    /// four.
    pub fn told_again(&mut self, topic: usize) -> Result<Option<Embedding>, SimError> {
        if self.random.random_bool(0.25) {
            self.embedding(topic).map(Some)
        } else {
            Ok(None)
        }
    }

    pub fn random_bytes(&mut self) -> RandomBytes {
        RandomBytes::new(self.random.random())
    }

    /// Makes up an engram to form, for about three messages in four.
    pub fn engram(
        &mut self,
        now: Time,
        topic: usize,
        script: &Script,
    ) -> Result<Option<NewEngram>, SimError> {
        if !self.random.random_bool(0.75) {
            return Ok(None);
        }
        let count = self.random.random_range(1..=6);
        let gist = self.trace(
            format!("something about topic {topic}"),
            topic,
            // One in nine costs nothing, so it has to come with every detail.
            0..=8,
            script,
        )?;
        let mut new = NewEngram::new(gist, self.detail(now, topic, 1, script)?);
        for number in 2..=count {
            new = new.with(self.detail(now, topic, number, script)?)?;
        }
        Ok(Some(new))
    }

    /// Makes up a detail. One in three is about something else entirely, so
    /// that only its associations lead to it.
    fn detail(
        &mut self,
        now: Time,
        topic: usize,
        number: u16,
        script: &Script,
    ) -> Result<NewDetail, SimError> {
        let about = if self.random.random_ratio(1, 3) {
            self.topic()
        } else {
            topic
        };
        let text = format!("detail {number} of topic {topic}");
        let detail = self.trace(text, about, 3..=15, script)?;
        Ok(if self.random.random_bool(0.1) {
            detail.until(now.after(self.wait(Duration::from_hours(24 * 30))))
        } else {
            detail.into()
        })
    }

    fn trace(
        &mut self,
        text: String,
        topic: usize,
        tokens: RangeInclusive<u32>,
        script: &Script,
    ) -> Result<NewTrace, SimError> {
        let viscosity = script
            .viscosities
            .choose(&mut self.random)
            .copied()
            .unwrap_or(Viscosity::NORMAL);
        let trace = NewTrace::new(
            MemoryText::new(text)?,
            self.embedding(topic)?,
            TokenCount::new(self.random.random_range(tokens)),
            viscosity,
        );
        Ok(if self.random.random_bool(0.1) {
            let other = self.topic();
            trace.also_woken_by(self.embedding(other)?, self.weight()?)
        } else {
            trace
        })
    }

    /// Makes up how much a trace matters in a situation. One in five doesn't.
    fn weight(&mut self) -> Result<Probability, SimError> {
        Ok(if self.random.random_bool(0.2) {
            Probability::ZERO
        } else {
            Probability::new(self.random.random_range(0.0..=1.0))?
        })
    }

    /// Looks back, for about one message in three, and finds a situation in
    /// which some trace matters. It is often one that was found before, whose
    /// trace may have fallen silent or be gone by now.
    pub fn look_back(
        &mut self,
        alive: &[EngramId],
        found: &[(TraceId, Embedding)],
    ) -> Result<Option<(TraceId, Embedding, Probability)>, SimError> {
        if !self.random.random_ratio(1, 3) {
            return Ok(None);
        }
        let again = found.choose(&mut self.random).cloned();
        let new = alive.choose(&mut self.random).cloned();
        let number = TraceNumber::new(self.random.random_range(0..=6));
        let topic = self.topic();
        let new = match new {
            Some(id) => Some((TraceId::new(id, number), self.embedding(topic)?)),
            None => None,
        };
        let picked = if self.random.random_bool(0.4) {
            again.or(new)
        } else {
            new
        };
        let weight = self.weight()?;
        Ok(picked.map(|(trace, situation)| (trace, situation, weight)))
    }

    /// Decides what a woken trace turned out to be worth. Nobody checks most
    /// of them. A check finds that some did nothing, some were vital and some
    /// missed their chance.
    pub fn verdict(&mut self, probability: Probability) -> Verdict {
        match self.random.random_range(0..10) {
            0 => Verdict::Used(Credit::NONE),
            1 => Verdict::Used(Credit::FULL),
            2 => Verdict::Unused(MissedChance::from(probability)),
            _ => Verdict::Unchecked,
        }
    }

    /// Decides whether a new engram is associated with what was just used.
    pub fn is_alongside(&mut self) -> bool {
        self.random.random_bool(0.5)
    }

    /// Picks a living engram for about one message in `one_in`.
    pub fn pick(&mut self, alive: &[EngramId], one_in: u32) -> Option<EngramId> {
        self.random
            .random_ratio(1, one_in)
            .then(|| alive.choose(&mut self.random).cloned())
            .flatten()
    }
}
