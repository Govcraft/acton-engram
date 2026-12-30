//! The memories that are compared, and what happens to each at every step.

mod engrams;
mod simple;

use std::collections::BTreeSet;
use std::str::FromStr;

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

impl FromStr for Reply {
    type Err = std::io::Error;

    /// Reads `again` and a number of tokens, or `used` and any number of places.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut words = text.split_whitespace();
        let reply = match words.next() {
            Some("again") => match (words.next().map(str::parse), words.next()) {
                (Some(Ok(tokens)), None) => Some(Self::Again(tokens)),
                _ => None,
            },
            Some("used") => words
                .map(|place| place.parse().ok())
                .collect::<Option<_>>()
                .map(Self::Used),
            _ => None,
        };
        reply.ok_or_else(|| {
            let message =
                format!("can't read the reply {text:?}; write \"used 3 17\" or \"again 90\"");
            std::io::Error::new(std::io::ErrorKind::InvalidData, message)
        })
    }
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

/// What whoever saw the details that woke says about them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// Wake on the same cue again, with this many tokens.
    Again(u32),
    /// The places of the details that were used.
    Used(BTreeSet<usize>),
}

/// Asks somebody about every waking in one conversation, instead of taking what
/// was needed from the recording.
///
/// `ask` gets the text of the cue and the places of what woke. A step that
/// settles credits what it says was used. Nothing is stored for being missed.
///
/// # Errors
///
/// Returns [`ReplayError`] if a setting is invalid, the memory refuses a call,
/// or `ask` fails.
pub fn converse(
    recording: &Recording,
    case: &Case,
    version: &Version,
    budget: u32,
    ask: impl FnMut(usize, &[usize]) -> Result<Reply, ReplayError>,
) -> Result<(), ReplayError> {
    match version.kind {
        Kind::Engram { .. } => talk(
            case,
            version,
            budget,
            Engrams::new(recording, case, version)?,
            ask,
        ),
        _ => talk(case, version, budget, Simple::new(recording, version), ask),
    }
}

fn talk(
    case: &Case,
    version: &Version,
    budget: u32,
    mut memory: impl Memory,
    mut ask: impl FnMut(usize, &[usize]) -> Result<Reply, ReplayError>,
) -> Result<(), ReplayError> {
    for step in &case.steps {
        memory.fade(step)?;
        if let Some(cue) = step.cue {
            let mut tokens = budget;
            let used = loop {
                let woke = memory.wake(step, cue, tokens)?;
                match ask(cue, &woke.places)? {
                    Reply::Again(other) => tokens = other,
                    Reply::Used(places) => break places,
                }
            };
            if step.settles {
                memory.settle(step, &used)?;
            }
        }
        if let (Some(gist), false) = (step.gist, step.fresh.is_empty()) {
            memory.form(step, version.gist(gist), &step.fresh)?;
        }
    }
    Ok(())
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
        Kind::Engram { .. } => run(
            case,
            version,
            budget,
            Engrams::new(recording, case, version)?,
        ),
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
        if let (Some(gist), false) = (step.gist, news.is_empty()) {
            memory.form(step, version.gist(gist), &news)?;
        }
    }
    Ok(wakings)
}

fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
