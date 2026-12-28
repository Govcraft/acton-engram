//! Plays many seeds and reports the first one that breaks a rule.

use std::ops::Add;
use std::process::ExitCode;

use clap::Parser;
use engram_sim::{Failure, Fingerprint, Script, SimError, Tally, check_seed, play};
use rayon::prelude::*;

/// Check the acton-engram memory with seeded simulations.
#[derive(Debug, Parser)]
#[command(version)]
struct Options {
    /// How many seeds to play.
    #[arg(long, default_value_t = 1_000)]
    seeds: u64,
    /// The first seed. Use a failing seed here with `--seeds 1` to repeat it.
    #[arg(long, default_value_t = 0)]
    first_seed: u64,
    /// How many simulated days each seed lasts.
    #[arg(long, default_value_t = 90)]
    days: u32,
}

fn main() -> ExitCode {
    let options = Options::parse();
    match simulate(&options) {
        Ok(report) => {
            println!("{report}");
            ExitCode::SUCCESS
        }
        Err((seed, failure)) => {
            eprintln!("seed {seed} failed: {failure}");
            eprintln!(
                "repeat it with: engram-sim --first-seed {seed} --seeds 1 --days {}",
                options.days
            );
            ExitCode::FAILURE
        }
    }
}

fn simulate(options: &Options) -> Result<String, (u64, Failure)> {
    let first = options.first_seed;
    let stopped = |error: SimError| (first, Failure::from(error));
    let script = Script::standard(options.days).map_err(stopped)?;
    let tally = (0..options.seeds)
        .into_par_iter()
        .map(|offset| {
            let seed = first.saturating_add(offset);
            check_seed(seed, &script).map_err(|failure| (seed, failure))
        })
        .try_reduce(Tally::default, |a, b| Ok(a.add(b)))?;
    let fingerprint = Fingerprint::of(&play(first, &script).map_err(stopped)?);
    Ok(format!(
        "{} seeds of {} days passed\n{tally}\nfingerprint of seed {first}  {fingerprint}",
        options.seeds, options.days
    ))
}
