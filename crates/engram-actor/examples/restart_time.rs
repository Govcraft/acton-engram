//! Measures how fast one memory answers, and how long it takes to come back
//! after a restart.
//!
//! Each turn adds activity, wakes, settles and forms an engram of a gist and
//! four details. Embeddings are made up. Run it with:
//!
//! ```bash
//! cargo run --release -p engram-actor --example restart_time -- 1000 1024
//! ```
//!
//! The first number is how many turns to play, and the second how long an
//! embedding is. A third one makes the journal keep only that many calls, behind
//! a copy of the memory. Without it, the journal keeps every call.

use std::fs;
use std::num::NonZeroUsize;
use std::time::Instant;

use acton_engram::{
    Activity, CreditTotal, Curve, Embedding, EmbeddingLength, FadeSettings, Hops, Matching,
    MemoryText, NewEngram, NewTrace, Probability, Rivals, Rules, Strength, TokenCount, Viscosity,
    WakeSettings,
};
use acton_reactive::prelude::*;
use engram_actor::{Advance, Form, History, Home, MemoryActor, Settings, Settle, Wake};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Placeholders like those of the simulations, and not recommendations.
fn settings(length: usize, calls: usize) -> anyhow::Result<Settings> {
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
        slope: 12.0,
        middle: 0.7,
        rivals: Rivals::NONE,
    };
    let waking = WakeSettings {
        traces: matching,
        situations: matching,
        learned_from_use: Probability::new(0.5)?,
        hops: Hops::new(2)?,
        passed_on: Probability::new(1.0)?,
        ease: 0.5,
        thrift: 1.0,
        least_probability: Probability::new(0.1)?,
        missed_chance: Activity::NONE,
        embedding_length: EmbeddingLength::new(length)?,
    };
    Ok(Settings {
        rules: Rules::new(traces, associations, waking)?,
        most_tickets: NonZeroUsize::new(16).unwrap_or(NonZeroUsize::MIN),
        history: NonZeroUsize::new(calls)
            .map_or(History::Everything, |calls| History::Newest { calls }),
    })
}

/// Makes up embeddings that lie around a few subjects.
struct Subjects {
    random: ChaCha8Rng,
    centers: Vec<Vec<f32>>,
}

impl Subjects {
    fn new(length: usize) -> Self {
        let mut random = ChaCha8Rng::seed_from_u64(1);
        let centers = (0..12)
            .map(|_| {
                (0..length)
                    .map(|_| random.random_range(-1.0..1.0))
                    .collect()
            })
            .collect();
        Self { random, centers }
    }

    fn embedding(&mut self) -> anyhow::Result<Embedding> {
        let center = self.random.random_range(0..self.centers.len());
        let values = self.centers[center]
            .iter()
            .map(|value| value + self.random.random_range(-0.4..0.4))
            .collect();
        Ok(Embedding::new(values)?)
    }

    fn trace(&mut self) -> anyhow::Result<NewTrace> {
        let viscosity = [1.0, 2.0, 4.0, 8.0, 16.0][self.random.random_range(0..5)];
        Ok(NewTrace::new(
            MemoryText::new("a detail of about ten words, as a model would write it")?,
            self.embedding()?,
            TokenCount::new(12),
            Viscosity::new(viscosity)?,
        ))
    }
}

async fn start(app: &mut ActorRuntime, home: &Home) -> ActorHandle {
    let mut actor = app.new_actor::<MemoryActor>();
    MemoryActor::blueprint(home.clone())(&mut actor);
    actor.start().await
}

#[acton_main]
async fn main() -> anyhow::Result<()> {
    let mut numbers = std::env::args().skip(1).map(|number| number.parse());
    let turns: u32 = numbers.next().transpose()?.unwrap_or(1_000);
    let length = numbers.next().transpose()?.unwrap_or(1_024) as usize;
    let calls = numbers.next().transpose()?.unwrap_or(0) as usize;

    let folder = tempfile::tempdir()?;
    let home = Home::new(folder.path().join("memory.jsonl"), settings(length, calls)?);
    let mut subjects = Subjects::new(length);
    let mut app = ActonApp::launch_async().await;
    let memory = start(&mut app, &home).await;

    let mut played = Vec::new();
    let began = Instant::now();
    for _ in 0..turns {
        let turn = Instant::now();
        let by = Activity::new(subjects.random.random_range(20.0..1_000.0))?;
        memory.ask(Advance { by }).await??;
        let cue = subjects.embedding()?;
        let budget = TokenCount::new(120);
        let awake = memory.ask(Wake { cue, budget }).await??;
        memory
            .ask(Settle::unchecked(awake.ticket.clone()))
            .await??;
        let mut engram = NewEngram::new(subjects.trace()?, subjects.trace()?);
        for _ in 0..3 {
            engram = engram.with(subjects.trace()?)?;
        }
        let form = Form::new(engram)?.alongside(awake.ticket);
        memory.ask(form).await??;
        played.push(turn.elapsed());
    }
    let playing = began.elapsed();
    played.sort_unstable();
    memory.stop().await?;

    let bytes = fs::metadata(home.path())?.len();
    let memory = start(&mut app, &home).await;
    let began = Instant::now();
    memory.ask(Advance { by: Activity::NONE }).await??;
    let opening = began.elapsed();

    println!("turns played:         {turns}, with embeddings of {length} numbers");
    println!("time for each turn:   {:?}", playing / turns.max(1));
    println!(
        "slowest turn:        {:.2?}",
        played.last().copied().unwrap_or_default()
    );
    println!("journal:              {} kB", bytes / 1_000);
    println!("time to come back:    {opening:.2?}");
    app.shutdown_all().await
}
