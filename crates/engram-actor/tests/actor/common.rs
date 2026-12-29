use std::collections::VecDeque;
use std::error::Error;
use std::fmt::Debug;
use std::fs;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use acton_engram::{
    Activity, CreditTotal, Curve, Embedding, EmbeddingLength, FadeSettings, Hops, Matching,
    MemoryText, NewEngram, NewTrace, Probability, RandomBytes, Rivals, Rules, Strength, Time,
    TokenCount, Viscosity, WakeSettings,
};
use acton_reactive::prelude::*;
use engram_actor::{
    History, Home, MemoryActor, NoRandomness, Randomness, Refused, Settings, WallClock,
};
use tempfile::TempDir;

pub type Failure = Box<dyn Error + Send + Sync>;
pub type TestResult = Result<(), Failure>;

/// 1 January 2027, when every test begins.
pub const START: u64 = 1_798_761_600_000;

/// A clock that only moves when a test moves it.
#[derive(Debug, Clone)]
pub struct Clock(Arc<AtomicU64>);

impl Clock {
    pub fn new() -> Self {
        Self(Arc::new(AtomicU64::new(START)))
    }

    pub fn set(&self, unix_millis: u64) {
        self.0.store(unix_millis, Ordering::SeqCst);
    }
}

impl WallClock for Clock {
    fn time(&self) -> Time {
        Time::from_unix_millis(self.0.load(Ordering::SeqCst)).unwrap_or(Time::MAX)
    }
}

/// Bytes that a test can choose. Without a choice, they count up.
#[derive(Debug, Clone, Default)]
pub struct Bytes {
    next: Arc<Mutex<VecDeque<RandomBytes>>>,
    drawn: Arc<AtomicU64>,
}

impl Bytes {
    pub fn choose(&self, next: RandomBytes) {
        self.next
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(next);
    }
}

impl Randomness for Bytes {
    fn draw(&self) -> Result<RandomBytes, NoRandomness> {
        let chosen = self
            .next
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front();
        Ok(chosen.unwrap_or_else(|| {
            let count = self.drawn.fetch_add(1, Ordering::SeqCst).to_be_bytes();
            let mut bytes = [0; RandomBytes::LEN];
            for (byte, counted) in bytes.iter_mut().rev().zip(count.iter().rev()) {
                *byte = *counted;
            }
            RandomBytes::new(bytes)
        }))
    }
}

/// A folder with one memory in it, and the clock and bytes it lives by.
pub struct Place {
    folder: TempDir,
    pub settings: Settings,
    pub clock: Clock,
    pub bytes: Bytes,
}

impl Place {
    pub fn new(settings: Settings) -> Result<Self, Failure> {
        Ok(Self {
            folder: tempfile::tempdir()?,
            settings,
            clock: Clock::new(),
            bytes: Bytes::default(),
        })
    }

    pub fn path(&self) -> PathBuf {
        self.folder.path().join("memory.jsonl")
    }

    pub fn journal(&self) -> Result<String, Failure> {
        Ok(fs::read_to_string(self.path())?)
    }

    pub fn home(&self) -> Home {
        Home::new(self.path(), self.settings.clone())
            .with_clock(self.clock.clone())
            .with_randomness(self.bytes.clone())
    }

    pub async fn start(&self, app: &mut ActorRuntime) -> ActorHandle {
        start(app, self.home()).await
    }
}

pub async fn start(app: &mut ActorRuntime, home: Home) -> ActorHandle {
    let mut actor = app.new_actor::<MemoryActor>();
    MemoryActor::blueprint(home)(&mut actor);
    actor.start().await
}

/// Sends a message and expects it to be carried out.
pub async fn tell<M, T>(actor: &ActorHandle, message: M) -> Result<T, Failure>
where
    M: Request<Response = Result<T, Refused>>,
    T: Clone + Debug + Send + Sync + 'static,
{
    Ok(actor.ask(message).await??)
}

/// Sends a message and expects it to be refused.
pub async fn refused<M, T>(actor: &ActorHandle, message: M) -> Result<Refused, Failure>
where
    M: Request<Response = Result<T, Refused>>,
    T: Clone + Debug + Send + Sync + 'static,
{
    match actor.ask(message).await? {
        Err(refused) => Ok(refused),
        Ok(answer) => Err(format!("expected a refusal and got {answer:?}").into()),
    }
}

/// Settings under which a trace of viscosity 1 lasts about 15 units.
pub fn settings(most_tickets: usize) -> Result<Settings, Failure> {
    let traces = FadeSettings {
        fade_activity: Activity::new(5.0)?,
        curve: Curve::EXPONENTIAL,
        formed: Strength::ONE,
        floor: Strength::new(0.05)?,
        boost: Strength::new(0.5)?,
        boost_halves_at: CreditTotal::new(5.0)?,
        ceiling: Strength::new(1.5)?,
    };
    let associations = FadeSettings {
        formed: Strength::new(0.5)?,
        ceiling: Strength::ONE,
        ..traces
    };
    let matching = Matching {
        slope: 12.0,
        middle: 0.7,
        rivals: Rivals::NONE,
    };
    let waking = WakeSettings {
        traces: matching,
        situations: matching,
        learned_from_use: Probability::new(0.5)?,
        hops: Hops::new(1)?,
        passed_on: Probability::new(1.0)?,
        ease: 0.5,
        thrift: 1.0,
        least_probability: Probability::new(0.1)?,
        missed_chance: Activity::new(2.5)?,
        embedding_length: EmbeddingLength::new(2)?,
    };
    Ok(Settings {
        rules: Rules::new(traces, associations, waking)?,
        most_tickets: NonZeroUsize::new(most_tickets).ok_or("keep at least one ticket")?,
        history: History::Everything,
    })
}

/// The same settings, for a journal that keeps this many calls.
pub fn newest(most_tickets: usize, calls: usize) -> Result<Settings, Failure> {
    let calls = NonZeroUsize::new(calls).ok_or("keep at least one call")?;
    Ok(Settings {
        history: History::Newest { calls },
        ..settings(most_tickets)?
    })
}

pub fn cue(x: f32, y: f32) -> Result<Embedding, Failure> {
    Ok(Embedding::new(vec![x, y])?)
}

pub fn trace(text: &str, cue: Embedding, viscosity: f64) -> Result<NewTrace, Failure> {
    Ok(NewTrace::new(
        MemoryText::new(text)?,
        cue,
        TokenCount::new(6),
        Viscosity::new(viscosity)?,
    ))
}

/// A dinner, an allergy that lasts, and weather that is soon forgotten.
pub fn dinner() -> Result<NewEngram, Failure> {
    Ok(NewEngram::new(
        trace("Dinner at the Thai place on 5th", cue(1.0, 0.1)?, 8.0)?,
        trace("Ana is allergic to peanuts", cue(0.1, 1.0)?, 16.0)?,
    )
    .with(trace("it rained all evening", cue(0.7, 0.7)?, 1.0)?)?)
}
