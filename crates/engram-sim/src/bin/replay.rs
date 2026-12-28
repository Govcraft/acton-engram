//! Replays real histories with several settings.
//!
//! The files come from the `replay-files` step of an experiment's script. Every
//! outcome goes to `outcomes.csv`, one line for each person and setting.

use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use acton_engram::{Activity, TokenCount};
use clap::Parser;
use engram_sim::need::{Arm, Checks};
use engram_sim::replay::{History, Setting, play, read};
use rayon::prelude::*;

/// Replay real histories through a memory.
#[derive(Debug, Parser)]
#[command(version)]
struct Options {
    /// The events file. The vectors must be beside it.
    #[arg(long)]
    events: PathBuf,
    /// Where to write the outcomes.
    #[arg(long)]
    out: PathBuf,
    /// Settings as `fade activity:ages of a missed chance`. 1e12 never fades.
    #[arg(long, value_delimiter = ',', required = true, value_parser = arm)]
    arms: Vec<Arm>,
    /// Token budgets.
    #[arg(long, value_delimiter = ',', default_values_t = [120, 50])]
    budgets: Vec<u32>,
    /// The share of answers that are checked.
    #[arg(long, default_value_t = 0.25)]
    checked: f64,
    /// The chance that a check gets a piece wrong.
    #[arg(long, default_value_t = 0.1)]
    wrong: f64,
    /// The slope of the match curve.
    #[arg(long)]
    slope: f64,
    /// The middle of the match curve.
    #[arg(long)]
    middle: f64,
}

fn arm(text: &str) -> Result<Arm, String> {
    let (fade, missed) = text
        .split_once(':')
        .ok_or("write it as fade activity:missed ages, such as 80000:16")?;
    let number = |text: &str| {
        text.parse::<f64>()
            .map_err(|error| format!("{text}: {error}"))
    };
    Ok(Arm {
        fade_activity: Activity::new(number(fade)?).map_err(|error| error.to_string())?,
        missed_ages: number(missed)?,
    })
}

fn main() -> ExitCode {
    match run(&Options::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("replay stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &Options) -> Result<(), Box<dyn Error>> {
    let events = fs::read_to_string(&options.events)?;
    let vectors: Vec<f32> = fs::read(options.events.with_extension("vectors"))?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    let people = read(&events, &vectors)?;
    let settings: Vec<Setting> = options
        .budgets
        .iter()
        .flat_map(|budget| {
            options.arms.iter().map(|arm| Setting {
                arm: *arm,
                checks: Checks {
                    rate: options.checked,
                    wrong: options.wrong,
                },
                budget: TokenCount::new(*budget),
                slope: options.slope,
                middle: options.middle,
            })
        })
        .collect();
    let numbered: Vec<(u64, &History)> = (0..).zip(&people).collect();
    let lines: Vec<String> = numbered
        .into_par_iter()
        .map(|(person, history)| lines(person, history, &settings))
        .collect::<Result<_, _>>()?;
    let header =
        "person,budget,fade_activity,missed_ages,messages,needed,found,held,alive,tokens\n";
    fs::write(&options.out, header.to_owned() + &lines.concat())?;
    Ok(())
}

fn lines(
    person: u64,
    history: &History,
    settings: &[Setting],
) -> Result<String, engram_sim::SimError> {
    let mut lines = String::new();
    for setting in settings {
        let outcome = play(history, person, setting)?;
        let _ = writeln!(
            lines,
            "{person},{},{},{},{},{},{},{},{},{}",
            setting.budget.as_u32(),
            setting.arm.fade_activity,
            setting.arm.missed_ages,
            history.messages.len(),
            outcome.needed,
            outcome.found,
            outcome.held,
            outcome.alive,
            outcome.tokens,
        );
    }
    Ok(lines)
}
