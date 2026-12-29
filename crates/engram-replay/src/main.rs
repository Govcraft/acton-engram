//! Replays a recording through several versions, and writes one row for each
//! conversation, version and budget.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::Write as _;
use std::io::{BufRead as _, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use engram_replay::{Recording, ReplayError, Version, Waking, converse, play};
use rayon::prelude::*;

/// Replay recorded conversations through different memories.
#[derive(Debug, Parser)]
#[command(version)]
struct Options {
    /// The steps, embeddings and word numbers of the recording, in that order.
    #[arg(long, num_args = 3, required = true)]
    recording: Vec<PathBuf>,
    /// The most tokens for one waking. Repeat it for more budgets.
    #[arg(long, required = true)]
    budget: Vec<u32>,
    /// A name, a kind and settings, such as "within engram slope=5.9
    /// middle=1.3 hops=1". Repeat it for more versions.
    #[arg(long, required = true)]
    version_of: Vec<Version>,
    /// Where to write the rows.
    #[arg(long, required_unless_present = "ask")]
    out: Option<PathBuf>,
    /// Ask about every waking instead, with one version and one budget. Prints
    /// the conversation, the text of the cue and the places of what woke, and
    /// reads "used" with places, or "again" with another budget.
    #[arg(long, conflicts_with = "out")]
    ask: bool,
}

fn main() -> ExitCode {
    match replay(&Options::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn replay(options: &Options) -> Result<(), Box<dyn Error>> {
    let [events, vectors, words] = options.recording.as_slice() else {
        return Err("name three files after --recording".into());
    };
    let vectors = std::fs::read(vectors)?
        .as_chunks()
        .0
        .iter()
        .map(|bytes| f32::from_le_bytes(*bytes))
        .collect();
    let recording = Recording::read(
        &std::fs::read_to_string(events)?,
        vectors,
        &std::fs::read_to_string(words)?,
    )?;
    let Some(out) = &options.out else {
        return ask(options, &recording);
    };
    let mut jobs: Vec<_> = (0..recording.cases.len())
        .flat_map(|case| {
            options
                .version_of
                .iter()
                .map(move |version| (case, version))
        })
        .flat_map(|(case, version)| {
            options
                .budget
                .iter()
                .map(move |budget| (case, version, budget))
        })
        .enumerate()
        .collect();
    // One person can have as many messages as fifty others. Starting with them,
    // and handing out one job at a time, keeps every core busy until the end.
    let steps = |case: usize| recording.cases.get(case).map_or(0, |case| case.steps.len());
    jobs.sort_by_key(|(_, (case, ..))| Reverse(steps(*case)));
    let rows = jobs
        .par_iter()
        .with_max_len(1)
        .filter_map(|(place, (number, version, budget))| {
            let case = recording.cases.get(*number)?;
            Some(play(&recording, case, version, **budget).map(|wakings| {
                let start = format!("{},{budget},{number},{}", version.name, case.group);
                (*place, row(start, &wakings))
            }))
        })
        .collect::<Result<BTreeMap<_, _>, ReplayError>>()?;
    let header =
        "version,budget,case,group,wakings,asked,share,needed,found,wrong,tokens,held,any\n";
    std::fs::write(
        out,
        header.to_owned() + &rows.into_values().collect::<String>(),
    )?;
    Ok(())
}

fn ask(options: &Options, recording: &Recording) -> Result<(), Box<dyn Error>> {
    let ([version], [budget]) = (options.version_of.as_slice(), options.budget.as_slice()) else {
        return Err("name one version and one budget with --ask".into());
    };
    let mut replies = std::io::stdin().lock().lines();
    let mut shown = std::io::stdout().lock();
    for (number, case) in recording.cases.iter().enumerate() {
        converse(recording, case, version, *budget, |cue, places| {
            write!(shown, "{number} {cue}")?;
            for place in places {
                write!(shown, " {place}")?;
            }
            writeln!(shown)?;
            shown.flush()?;
            let nobody = || std::io::Error::from(std::io::ErrorKind::UnexpectedEof);
            Ok(replies.next().ok_or_else(nobody)??.parse()?)
        })?;
    }
    Ok(())
}

/// Adds the wakings of one conversation up. `share` is the sum of the shares
/// that were found, over the `asked` wakings that needed something. `any` counts
/// those that found at least one needed detail.
fn row(mut row: String, wakings: &[Waking]) -> String {
    let total = |of: fn(&Waking) -> u32| wakings.iter().map(|w| u64::from(of(w))).sum::<u64>();
    let share = |w: &Waking| f64::from(w.found) / f64::from(w.needed);
    let asked = || wakings.iter().filter(|w| w.needed > 0);
    // Writing to a string can't fail.
    let _ = writeln!(
        row,
        ",{},{},{:.6},{},{},{},{},{},{}",
        wakings.len(),
        asked().count(),
        asked().map(share).sum::<f64>(),
        total(|w| w.needed),
        total(|w| w.found),
        total(|w| w.wrong),
        total(|w| w.tokens),
        total(|w| w.held),
        asked().filter(|w| w.found > 0).count(),
    );
    row
}
