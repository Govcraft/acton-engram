//! Plays many seeds and reports the first one that breaks a rule.

use std::ops::Add;
use std::process::ExitCode;

use acton_engram::{Curve, InvalidCurve};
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
    #[arg(long, default_value_t = 45)]
    days: u32,
    /// The curve that traces and associations fade along. 1 is a plain exponential.
    #[arg(long, default_value = "1", value_parser = parse_curve)]
    curve: Curve,
}

fn parse_curve(text: &str) -> Result<Curve, InvalidCurve> {
    Curve::new(text.parse().unwrap_or(f64::NAN))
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
                "repeat it with: engram-sim --first-seed {seed} --seeds 1 --days {} --curve {}",
                options.days, options.curve
            );
            ExitCode::FAILURE
        }
    }
}

fn simulate(options: &Options) -> Result<String, (u64, Failure)> {
    let first = options.first_seed;
    let stopped = |error: SimError| (first, Failure::from(error));
    let script = Script::standard(options.days)
        .and_then(|script| script.with_curve(options.curve))
        .map_err(stopped)?;
    let tally = (0..options.seeds)
        .into_par_iter()
        .map(|offset| {
            let seed = first.saturating_add(offset);
            check_seed(seed, &script).map_err(|failure| (seed, failure))
        })
        .try_reduce(Tally::default, |a, b| Ok(a.add(b)))?;
    let fingerprint = Fingerprint::of(&play(first, &script).map_err(stopped)?);
    Ok(format!(
        "{} seeds of {} days on curve {} passed\n{tally}\nfingerprint of seed {first}  {fingerprint}",
        options.seeds, options.days, options.curve
    ))
}
