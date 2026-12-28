//! Tests whether missed chances help a memory find what a question needs.
//!
//! One setting is chosen for each arm on the tuning seeds, over all patterns
//! together. The chosen settings then play the test seeds, which nothing was
//! chosen on. Every score goes to `scores.csv` and the comparison to
//! `summary.md`.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use acton_engram::{Activity, InvalidActivity, TokenCount};
use clap::Parser;
use engram_sim::SimError;
use engram_sim::need::{Arm, Checks, Conversation, Estimate, Pattern, Score, score};
use rayon::prelude::*;

/// Fade activities to choose from, in tokens. A piece lasts far longer than the
/// conversation at the last one, so there it is as if nothing ever aged.
const FADE_ACTIVITIES: [f64; 5] = [20_000.0, 40_000.0, 80_000.0, 320_000.0, 1e12];

/// What a full missed chance counts as, in ages.
const MISSED_AGES: [f64; 4] = [1.0, 4.0, 8.0, 16.0];

const BUDGETS: [u32; 2] = [120, 50];

/// Compare a memory with and without missed chances.
#[derive(Debug, Parser)]
#[command(version)]
struct Options {
    /// How many seeds to choose settings on.
    #[arg(long, default_value_t = 20)]
    tuning_seeds: u64,
    /// How many other seeds to compare the chosen settings on.
    #[arg(long, default_value_t = 100)]
    test_seeds: u64,
    /// The first test seed. Tuning seeds start at 0.
    #[arg(long, default_value_t = 1_000_000)]
    first_test_seed: u64,
    /// The share of answers that are checked.
    #[arg(long, default_value_t = 0.25)]
    checked: f64,
    /// The chance that a check gets a piece wrong.
    #[arg(long, default_value_t = 0.1)]
    wrong: f64,
    /// An existing folder for the results.
    #[arg(long)]
    out: PathBuf,
}

/// The error for a comparison that couldn't be finished.
#[derive(Debug)]
enum Stopped {
    Simulation(SimError),
    Files(io::Error),
    TooFewSeeds,
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Simulation(error) => write!(f, "{error}"),
            Self::Files(error) => write!(f, "can't write the results: {error}"),
            Self::TooFewSeeds => f.write_str("use at least 1 tuning seed and 2 test seeds"),
        }
    }
}

impl From<SimError> for Stopped {
    fn from(error: SimError) -> Self {
        Self::Simulation(error)
    }
}

impl From<InvalidActivity> for Stopped {
    fn from(error: InvalidActivity) -> Self {
        Self::Simulation(error.into())
    }
}

impl From<io::Error> for Stopped {
    fn from(error: io::Error) -> Self {
        Self::Files(error)
    }
}

/// One conversation played with one arm.
#[derive(Debug, Clone, Copy)]
struct Row {
    budget: u32,
    pattern: Pattern,
    seed: u64,
    arm: Arm,
    score: Score,
}

fn main() -> ExitCode {
    match compare(&Options::parse()) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("missed-chances stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

fn compare(options: &Options) -> Result<String, Stopped> {
    let arms = arms()?;
    let checks = Checks {
        rate: options.checked,
        wrong: options.wrong,
    };
    let mut csv = String::from(
        "phase,budget,pattern,seed,fade_activity,missed_ages,questions,found,\
         critical_questions,critical_found,messages,alive,tokens\n",
    );
    let mut summary = String::new();
    for budget in BUDGETS {
        let tuning = play(0..options.tuning_seeds, &arms, checks, budget)?;
        write_rows(&mut csv, "tuning", &tuning);
        let choose = |allowed: fn(&Arm) -> bool| {
            arms.iter()
                .copied()
                .filter(allowed)
                .max_by(|a, b| mean_found(&tuning, *a).total_cmp(&mean_found(&tuning, *b)))
                .ok_or(Stopped::TooFewSeeds)
        };
        let never = Arm {
            fade_activity: Activity::new(1e12)?,
            missed_ages: 0.0,
        };
        let chosen = [
            never,
            choose(|arm| arm.missed_ages <= 0.0)?,
            choose(|arm| arm.missed_ages > 0.0)?,
        ];
        let first = options.first_test_seed;
        // The tuning can pick the arm that never fades. Playing it twice would
        // count its scores twice.
        let mut different = chosen.to_vec();
        different.dedup();
        let test = play(
            first..first + options.test_seeds,
            &different,
            checks,
            budget,
        )?;
        write_rows(&mut csv, "test", &test);
        summarize(&mut summary, budget, &chosen, &test).ok_or(Stopped::TooFewSeeds)?;
    }
    fs::write(options.out.join("scores.csv"), csv)?;
    fs::write(options.out.join("summary.md"), &summary)?;
    Ok(summary)
}

fn arms() -> Result<Vec<Arm>, InvalidActivity> {
    FADE_ACTIVITIES
        .iter()
        .flat_map(|fade_activity| {
            std::iter::once(&0.0)
                .chain(&MISSED_AGES)
                .map(move |missed_ages| {
                    Ok(Arm {
                        fade_activity: Activity::new(*fade_activity)?,
                        missed_ages: *missed_ages,
                    })
                })
        })
        .collect()
}

/// Plays every pattern and seed with every arm. The rows come in a fixed order.
fn play(
    seeds: std::ops::Range<u64>,
    arms: &[Arm],
    checks: Checks,
    budget: u32,
) -> Result<Vec<Row>, SimError> {
    let games: Vec<_> = Pattern::ALL
        .into_iter()
        .flat_map(|pattern| seeds.clone().map(move |seed| (pattern, seed)))
        .collect();
    let rows: Vec<Vec<Row>> = games
        .into_par_iter()
        .map(|(pattern, seed)| {
            let conversation = Conversation::new(seed, pattern)?;
            arms.iter()
                .map(|arm| {
                    let budget_tokens = TokenCount::new(budget);
                    Ok(Row {
                        budget,
                        pattern,
                        seed,
                        arm: *arm,
                        score: score(&conversation, seed, *arm, checks, budget_tokens)?,
                    })
                })
                .collect()
        })
        .collect::<Result<_, SimError>>()?;
    Ok(rows.into_iter().flatten().collect())
}

/// The mean percentage of questions that found their piece. Every pattern has
/// the same number of seeds, so each counts the same.
fn mean_found(rows: &[Row], arm: Arm) -> f64 {
    let values = rows.iter().filter(|row| row.arm == arm);
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), row| {
        (sum + row.score.found_percent(), count + 1.0)
    });
    sum / f64::max(count, 1.0)
}

/// The difference between two arms for each seed, in percentage points. Over
/// several patterns, a seed's differences are averaged first.
fn differences(
    rows: &[Row],
    patterns: &[Pattern],
    (arm, against): (Arm, Arm),
    value: fn(&Score) -> f64,
) -> Vec<f64> {
    let mut by_seed = std::collections::BTreeMap::<u64, Vec<f64>>::new();
    for row in rows.iter().filter(|row| patterns.contains(&row.pattern)) {
        let sign = f64::from(i8::from(row.arm == arm) - i8::from(row.arm == against));
        by_seed
            .entry(row.seed)
            .or_default()
            .push(sign * value(&row.score));
    }
    let patterns = f64::from(u32::try_from(patterns.len()).unwrap_or(u32::MAX));
    by_seed
        .into_values()
        .map(|values| values.iter().sum::<f64>() / patterns)
        .collect()
}

fn summarize(out: &mut String, budget: u32, chosen: &[Arm; 3], rows: &[Row]) -> Option<()> {
    let [never, tokens, missed] = *chosen;
    let name = |arm: Arm| {
        format!(
            "fade activity {}, missed chance {} ages",
            arm.fade_activity, arm.missed_ages
        )
    };
    let gain = |patterns: &[Pattern], against, value| {
        Estimate::of(&differences(rows, patterns, (missed, against), value))
    };
    let _ = writeln!(out, "## Budget of {budget} tokens\n");
    let _ = writeln!(out, "- Without missed chances: {}", name(tokens));
    let _ = writeln!(out, "- With missed chances: {}\n", name(missed));
    let _ = writeln!(
        out,
        "| Pattern | Never fades | Without | With | With − without | With − never fades |\n\
         |---|---|---|---|---|---|"
    );
    for pattern in Pattern::ALL {
        let here: Vec<Row> = rows
            .iter()
            .copied()
            .filter(|row| row.pattern == pattern)
            .collect();
        let _ = writeln!(
            out,
            "| {pattern} | {:.1}% | {:.1}% | {:.1}% | {} | {} |",
            mean_found(&here, never),
            mean_found(&here, tokens),
            mean_found(&here, missed),
            gain(&[pattern], tokens, Score::found_percent)?,
            gain(&[pattern], never, Score::found_percent)?,
        );
    }
    let _ = writeln!(
        out,
        "| **all** | {:.1}% | {:.1}% | {:.1}% | {} | {} |\n",
        mean_found(rows, never),
        mean_found(rows, tokens),
        mean_found(rows, missed),
        gain(&Pattern::ALL, tokens, Score::found_percent)?,
        gain(&Pattern::ALL, never, Score::found_percent)?,
    );
    let _ = writeln!(
        out,
        "Critical pieces found, with − without: {}\n",
        gain(&[Pattern::Critical], tokens, Score::critical_percent)?
    );
    Some(())
}

fn write_rows(csv: &mut String, phase: &str, rows: &[Row]) {
    for row in rows {
        let score = row.score;
        let _ = writeln!(
            csv,
            "{phase},{},{},{},{},{},{},{},{},{},{},{},{}",
            row.budget,
            row.pattern,
            row.seed,
            row.arm.fade_activity,
            row.arm.missed_ages,
            score.questions,
            score.found,
            score.critical_questions,
            score.critical_found,
            score.messages,
            score.alive,
            score.tokens,
        );
    }
}
