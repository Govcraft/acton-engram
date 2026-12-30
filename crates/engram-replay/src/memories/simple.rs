use std::collections::{BTreeSet, HashMap};

use super::{Memory, Woke};
use crate::choosing::{Candidate, fill};
use crate::error::ReplayError;
use crate::graph::Graph;
use crate::keywords::Keywords;
use crate::recording::{Piece, Recording, Step};
use crate::version::{Kind, Version};

/// How many of the best details each search puts forward, in the recipe.
const PUT_FORWARD: usize = 20;
/// How much a place at the top of a list is worth, in the recipe.
const RANK_OFFSET: f64 = 60.0;
/// The strength at which the recipe stores a detail.
const IMPORTANCE: f64 = 0.6;
/// The strength below which the recipe deletes a detail.
const FLOOR: f64 = 0.05;

/// Memories that keep whole texts in a list: plain search, a graph that never
/// fades, and `SurrealDB`'s recipe.
pub struct Simple<'recording> {
    recording: &'recording Recording,
    version: Version,
    stored: Vec<Stored>,
    graph: Graph,
    keywords: Keywords,
    woken: BTreeSet<usize>,
    /// What just woke and was needed.
    used: Vec<usize>,
}

struct Stored {
    /// Which details it holds: one, all of a message, or none for a gist.
    places: Vec<usize>,
    piece: Piece,
    /// The gist of its engram, if gists are kept.
    gist: Option<usize>,
    last_used: f64,
    deleted: bool,
}

impl<'recording> Simple<'recording> {
    pub fn new(recording: &'recording Recording, version: &Version) -> Self {
        Self {
            recording,
            version: version.clone(),
            stored: Vec::new(),
            graph: Graph::default(),
            keywords: Keywords::default(),
            woken: BTreeSet::new(),
            used: Vec::new(),
        }
    }

    fn alive(&self) -> impl Iterator<Item = (usize, &Stored)> {
        self.stored
            .iter()
            .enumerate()
            .filter(|(_, stored)| !stored.deleted)
    }

    fn matches(&self, cue: usize) -> Vec<f64> {
        let similarity = |stored: &Stored| self.recording.similarity(cue, stored.piece.text);
        self.stored
            .iter()
            .map(|stored| self.version.probability(similarity(stored)))
            .map(|chance| {
                if chance < self.version.least {
                    0.0
                } else {
                    chance
                }
            })
            .collect()
    }

    /// The candidates that are likely enough, the most valuable first.
    fn by_value(&self, chances: &[f64]) -> Vec<Candidate> {
        let gist_of = |gist: usize| Some((gist, self.stored.get(gist)?.piece.tokens));
        self.alive()
            .zip(chances)
            .filter(|(_, chance)| **chance >= self.version.least)
            .map(|((trace, stored), chance)| Candidate {
                trace,
                value: chance / f64::from(stored.piece.tokens.max(1)).powf(self.version.thrift),
                tokens: stored.piece.tokens,
                gist: stored.gist.and_then(gist_of),
            })
            .collect()
    }

    /// Both searches merged by rank, multiplied by strength.
    fn by_recipe(&self, cue: usize, day: f64, half_life: Option<f64>) -> Vec<Candidate> {
        let mut query = self.recording.words(cue).to_vec();
        query.sort_unstable();
        query.dedup();
        let alike = self
            .alive()
            .map(|(trace, stored)| (trace, self.recording.similarity(cue, stored.piece.text)));
        let worded = self
            .alive()
            .map(|(trace, _)| (trace, self.keywords.score(trace, &query)))
            .filter(|(_, score)| *score > 0.0);
        let mut merged: HashMap<usize, f64> = HashMap::new();
        for list in [best(alike.collect()), best(worded.collect())] {
            for (rank, (trace, _)) in (1_u32..).zip(list) {
                *merged.entry(trace).or_default() += 1.0 / (RANK_OFFSET + f64::from(rank));
            }
        }
        merged
            .into_iter()
            .filter_map(|(trace, score)| {
                let stored = self.stored.get(trace)?;
                Some(Candidate {
                    trace,
                    value: score * strength(stored, day, half_life),
                    tokens: stored.piece.tokens,
                    gist: None,
                })
            })
            .filter(|candidate| candidate.value >= self.version.least)
            .collect()
    }

    fn store(&mut self, day: f64, places: Vec<usize>, piece: Piece, gist: Option<usize>) {
        let trace = self.stored.len();
        if matches!(self.version.kind, Kind::Recipe { .. }) {
            self.keywords.add(trace, self.recording.words(piece.text));
        }
        self.stored.push(Stored {
            places,
            piece,
            gist,
            last_used: day,
            deleted: false,
        });
    }
}

fn best(mut list: Vec<(usize, f64)>) -> Vec<(usize, f64)> {
    list.sort_unstable_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.truncate(PUT_FORWARD);
    list
}

fn strength(stored: &Stored, day: f64, half_life: Option<f64>) -> f64 {
    half_life.map_or(IMPORTANCE, |half_life| {
        IMPORTANCE * (-(day - stored.last_used) / half_life).exp2()
    })
}

impl Memory for Simple<'_> {
    fn fade(&mut self, step: &Step) -> Result<(), ReplayError> {
        if let Kind::Recipe { half_life } = self.version.kind {
            for (trace, stored) in self.stored.iter_mut().enumerate() {
                if !stored.deleted && strength(stored, step.day, half_life) < FLOOR {
                    stored.deleted = true;
                    self.keywords.remove(trace);
                }
            }
        }
        Ok(())
    }

    fn wake(&mut self, step: &Step, cue: usize, budget: u32) -> Result<Woke, ReplayError> {
        let candidates = match self.version.kind {
            Kind::Recipe { half_life } => self.by_recipe(cue, step.day, half_life),
            Kind::Graph { go_on } => self.by_value(&self.graph.activate(&self.matches(cue), go_on)),
            Kind::Plain | Kind::Engram { .. } => self.by_value(&self.matches(cue)),
        };
        let (chosen, tokens) = fill(candidates, budget);
        let shown = chosen.iter().filter_map(|trace| self.stored.get(*trace));
        let places = shown.flat_map(|stored| stored.places.clone()).collect();
        self.woken = chosen;
        Ok(Woke { places, tokens })
    }

    fn settle(&mut self, step: &Step, needed: &BTreeSet<usize>) -> Result<(), ReplayError> {
        self.used.clear();
        for trace in &self.woken {
            if let Some(stored) = self.stored.get_mut(*trace) {
                stored.last_used = step.day;
                if stored.places.iter().any(|place| needed.contains(place)) {
                    self.used.push(*trace);
                }
            }
        }
        for a in &self.used {
            for b in &self.used {
                self.graph.link(*a, *b);
            }
        }
        Ok(())
    }

    fn recognize(
        &mut self,
        step: &Step,
        _cue: usize,
        place: usize,
        _piece: Piece,
    ) -> Result<bool, ReplayError> {
        let known = self
            .stored
            .iter_mut()
            .enumerate()
            .find(|(_, stored)| stored.places.contains(&place) && !stored.deleted);
        let Some((trace, stored)) = known else {
            return Ok(false);
        };
        stored.last_used = step.day;
        self.used.push(trace);
        Ok(true)
    }

    fn form(
        &mut self,
        step: &Step,
        gist: Piece,
        details: &[(usize, Piece)],
    ) -> Result<(), ReplayError> {
        if self.version.whole {
            let whole = Piece {
                tokens: details.iter().map(|(_, piece)| piece.tokens).sum(),
                text: step.cue.unwrap_or(gist.text),
                viscosity: gist.viscosity,
            };
            let places = details.iter().map(|(place, _)| *place).collect();
            self.store(step.day, places, whole, None);
            return Ok(());
        }
        if !matches!(self.version.kind, Kind::Graph { .. }) {
            for (place, piece) in details {
                self.store(step.day, vec![*place], *piece, None);
            }
            return Ok(());
        }
        let first = self.stored.len();
        self.store(step.day, Vec::new(), gist, Some(first));
        for (place, piece) in details {
            self.store(step.day, vec![*place], *piece, Some(first));
        }
        for a in first..self.stored.len() {
            for b in first..a {
                self.graph.link(a, b);
            }
        }
        for used in self.used.drain(..) {
            self.graph.link(first, used);
        }
        Ok(())
    }

    fn held(&self) -> usize {
        self.alive().map(|(_, stored)| stored.places.len()).sum()
    }
}
