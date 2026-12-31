//! How a cue wakes part of a memory. Nothing in the memory changes.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::engram::{Engram, Living};
use crate::matching;
use crate::now::Now;
use crate::rules::Rules;
use crate::selection::{self, Candidate};
use crate::situations::{SituationNumber, Situations};
use crate::spreading::{self, Edge};
use crate::store::Store;
use crate::types::{Embedding, EngramId, Hops, Probability, TokenCount, TraceNumber};
use crate::woken::WokenEngram;

/// An engram that is alive, and where its traces start in the list of
/// activations.
struct Place<'memory> {
    id: &'memory EngramId,
    engram: &'memory Engram,
    start: usize,
}

/// An engram whose traces with words know how likely they are to be needed.
struct Reached<'memory> {
    id: &'memory EngramId,
    engram: &'memory Engram,
    gist: Living<'memory>,
    details: Vec<Living<'memory>>,
}

/// The traces that matter in each situation: their places in the list of
/// activations, and how much.
type Mattering = BTreeMap<SituationNumber, Vec<(usize, Probability)>>;

/// Wakes the traces most likely to be needed for `cue` that fit in `budget`.
pub fn wake(
    store: &Store,
    now: Now,
    cue: &Embedding,
    budget: TokenCount,
    rules: &Rules,
) -> Vec<WokenEngram> {
    let mut places = Vec::new();
    let mut similarities = Vec::new();
    let mut mattering = Mattering::new();
    for (id, engram) in store.engrams().filter(|(_, engram)| engram.is_alive(now)) {
        places.push(Place {
            id,
            engram,
            start: similarities.len(),
        });
        for own in engram.cues() {
            let trace = similarities.len();
            similarities.push(cue.similarity(own.own()));
            for (situation, weight) in own.situations() {
                mattering
                    .entry(situation)
                    .or_default()
                    .push((trace, weight));
            }
        }
    }
    let mut matches: Vec<_> = matching::probabilities(&similarities, &rules.waking().traces)
        .into_iter()
        .map(Probability::as_f64)
        .collect();
    remind(&mut matches, store.situations(), &mattering, cue, rules);
    let hops = rules.waking().hops;
    let edges = if hops == Hops::NONE {
        Vec::new()
    } else {
        edges(store, &places, now, rules)
    };
    let awake = spreading::spread(matches, &edges, hops, rules.waking().passed_on);
    let reached: Vec<_> = places
        .iter()
        .map(|place| {
            let awake = awake.get(place.start..).unwrap_or_default();
            Reached {
                id: place.id,
                engram: place.engram,
                gist: place.engram.living_gist(now, awake, rules),
                details: place.engram.living_details(now, awake, rules),
            }
        })
        .collect();
    let candidates = reached
        .iter()
        .flat_map(Reached::candidates)
        .filter(|candidate| candidate.probability >= rules.waking().least_probability)
        .collect();
    let chosen = selection::within_budget(candidates, budget, rules.waking().thrift);
    reached
        .iter()
        .filter_map(|reached| {
            let chosen = chosen.get(reached.id)?;
            Some(reached.show(now, |number| chosen.contains(&number)))
        })
        .collect()
}

/// Wakes traces that matter in a situation like the cue.
///
/// Situations are judged against each other, as traces are, and each of them
/// counts once however many traces matter in it. Each one is a reason to wake of
/// its own, and reasons add up as independent chances do.
fn remind(
    awake: &mut [f64],
    situations: &Situations,
    mattering: &Mattering,
    cue: &Embedding,
    rules: &Rules,
) {
    let (similarities, mattering): (Vec<_>, Vec<_>) = mattering
        .iter()
        .filter_map(|(number, traces)| {
            let situation = situations.get(*number)?;
            Some((cue.similarity(situation), traces))
        })
        .unzip();
    let likely = matching::probabilities(&similarities, &rules.waking().situations);
    for (traces, likely) in mattering.into_iter().zip(likely) {
        for (trace, weight) in traces {
            if let Some(awake) = awake.get_mut(*trace) {
                let reason = likely.as_f64() * weight.as_f64();
                // Written so that a reason of 0 changes nothing at all.
                *awake += (1.0 - *awake) * reason;
            }
        }
    }
}

/// Lists the associations between traces of living engrams.
fn edges(store: &Store, places: &[Place<'_>], now: Now, rules: &Rules) -> Vec<Edge> {
    let rules = rules.associations();
    let starts: BTreeMap<_, _> = places.iter().map(|place| (place.id, place.start)).collect();
    let within = places.iter().flat_map(|place| {
        place
            .engram
            .within()
            .at(now.activity, rules)
            .map(|(pair, weight)| Edge {
                ends: (
                    place.start + offset(*pair.first()),
                    place.start + offset(*pair.second()),
                ),
                weight,
            })
    });
    let across = store
        .across()
        .at(now.activity, rules)
        .filter_map(|(pair, weight)| {
            let (a, b) = (pair.first(), pair.second());
            Some(Edge {
                ends: (
                    starts.get(a.engram())? + offset(a.number()),
                    starts.get(b.engram())? + offset(b.number()),
                ),
                weight,
            })
        });
    within.chain(across).collect()
}

fn offset(number: TraceNumber) -> usize {
    usize::from(number.as_u16())
}

impl<'memory> Reached<'memory> {
    /// Lists its traces with words. The gist waits until details have had their
    /// choice, because it says less for its tokens. When it is all that is left
    /// of the engram, it doesn't wait.
    fn candidates(&self) -> impl Iterator<Item = Candidate<'memory>> {
        core::iter::once(&self.gist)
            .chain(&self.details)
            .map(|living| Candidate {
                engram: self.id,
                number: living.number(),
                probability: living.probability(),
                tokens: living.tokens(),
                waits: living.number() == TraceNumber::GIST && !self.details.is_empty(),
            })
    }

    /// Copies the chosen traces out of the memory.
    fn show(&self, now: Now, chosen: impl Fn(TraceNumber) -> bool) -> WokenEngram {
        let (shown, left_out): (Vec<&Living<'_>>, Vec<&Living<'_>>) = self
            .details
            .iter()
            .partition(|detail| chosen(detail.number()));
        // A gist that costs nothing takes nothing from the budget, so it comes with
        // every detail, however unlikely it is to be needed by itself.
        let comes_along = !shown.is_empty() && self.gist.tokens() == TokenCount::ZERO;
        let gist = Some(&self.gist).filter(|gist| comes_along || chosen(gist.number()));
        WokenEngram {
            id: self.id.clone(),
            formed_at: self.engram.formed_at(),
            gist: gist.map(|gist| gist.show(self.id)),
            silent: self.engram.silent(now),
            left_out: u16::try_from(left_out.len()).unwrap_or(u16::MAX),
            tokens: gist
                .iter()
                .chain(&shown)
                .fold(TokenCount::ZERO, |total, trace| {
                    total.saturating_add(trace.tokens())
                }),
            details: shown.iter().map(|detail| detail.show(self.id)).collect(),
        }
    }
}
