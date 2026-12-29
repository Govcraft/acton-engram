//! The memories that are compared, and what happens to each at every step.

mod engrams;
mod simple;

use std::collections::BTreeSet;

use crate::error::ReplayError;
use crate::recording::{Case, Piece, Recording, Step};
use crate::version::{Kind, Version};

use engrams::Engrams;
use simple::Simple;

/// What came of one cue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Waking {
    /// How many stored details were needed.
    pub needed: u32,
    /// How many of them woke.
    pub found: u32,
    /// How many details woke that weren't needed.
    pub wrong: u32,
    /// What was spent, gists included.
    pub tokens: u32,
    /// How many details the memory still held.
    pub held: u32,
}

/// The details that woke, by place, and what they cost with their gists. A
/// place is there twice if it was stored twice and both woke.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Woke {
    places: Vec<usize>,
    tokens: u32,
}

trait Memory {
    /// Carries out the fading up to this step.
    fn fade(&mut self, step: &Step) -> Result<(), ReplayError>;
    fn wake(&mut self, step: &Step, cue: usize, budget: u32) -> Result<Woke, ReplayError>;
    /// Learns which of the details that just woke were needed.
    fn settle(&mut self, step: &Step, needed: &BTreeSet<usize>) -> Result<(), ReplayError>;
    /// Finds out whether it still has a detail that is told again in the message
    /// `cue`. If it learns from use, this is one.
    fn recognize(
        &mut self,
        step: &Step,
        cue: usize,
        place: usize,
        piece: Piece,
    ) -> Result<bool, ReplayError>;
    /// Stores details that belong together.
    fn form(
        &mut self,
        step: &Step,
        gist: Piece,
        details: &[(usize, Piece)],
    ) -> Result<(), ReplayError>;
    fn held(&self) -> usize;
}

/// Plays one conversation through a new memory, and returns what came of each
/// cue.
///
/// A needed detail that wakes is known to have been used. One that doesn't is
/// news to the memory, so it becomes part of the new engram.
///
/// # Errors
///
/// Returns [`ReplayError`] if a setting is invalid or the memory refuses a
/// call.
pub fn play(
    recording: &Recording,
    case: &Case,
    version: &Version,
    budget: u32,
) -> Result<Vec<Waking>, ReplayError> {
    match version.kind {
        Kind::Engram { .. } => run(case, version, budget, Engrams::new(recording, version)?),
        _ => run(case, version, budget, Simple::new(recording, version)),
    }
}

fn run(
    case: &Case,
    version: &Version,
    budget: u32,
    mut memory: impl Memory,
) -> Result<Vec<Waking>, ReplayError> {
    let mut wakings = Vec::new();
    for step in &case.steps {
        memory.fade(step)?;
        let mut news: Vec<_> = step.fresh.clone();
        if let Some(cue) = step.cue {
            let held = memory.held();
            let woke = memory.wake(step, cue, budget)?;
            let needed: BTreeSet<usize> = step.needed.iter().map(|(place, _)| *place).collect();
            let found: BTreeSet<usize> = woke.places.iter().copied().collect();
            let wrong = woke.places.iter().filter(|place| !needed.contains(place));
            wakings.push(Waking {
                needed: count(needed.len()),
                found: count(needed.intersection(&found).count()),
                wrong: count(wrong.count()),
                tokens: woke.tokens,
                held: count(held),
            });
            if !step.settles {
                continue;
            }
            memory.settle(step, &needed)?;
            let missing = step
                .needed
                .iter()
                .filter(|(place, _)| !found.contains(place));
            let mut again = Vec::new();
            for (place, piece) in missing.copied() {
                if !(version.once && memory.recognize(step, cue, place, piece)?) {
                    again.push((place, piece));
                }
            }
            news.splice(0..0, again);
        }
        if version.whole {
            news = step.needed.iter().chain(&step.fresh).copied().collect();
        }
        if let (Some(mut gist), false) = (step.gist, news.is_empty()) {
            if version.free_gists {
                gist.tokens = 0;
            }
            memory.form(step, gist, &news)?;
        }
    }
    Ok(wakings)
}

fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
