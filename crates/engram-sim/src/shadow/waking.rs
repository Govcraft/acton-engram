//! Works out how likely each trace is to be needed, in another way than the
//! memory does.
//!
//! The memory pushes waking along a list of associations, hop by hop. This
//! follows the routes back from each trace instead, and asks where they lead.

use std::collections::BTreeMap;

use acton_engram::{Embedding, Now, Rules, TraceId};

use super::Shadow;

/// The traces of every living engram, by place.
struct Routes {
    matches: Vec<f64>,
    neighbors: Vec<Vec<(usize, f64)>>,
    /// The best route to each trace that has been worked out so far, for each
    /// number of hops.
    known: Vec<Vec<Option<f64>>>,
}

impl Routes {
    /// Returns the best route to the trace at `place` that crosses at most
    /// `hops` associations.
    fn best(&mut self, place: usize, hops: usize) -> f64 {
        let own = self.matches[place];
        if hops == 0 {
            return own;
        }
        if let Some(known) = self.known[hops - 1][place] {
            return known;
        }
        let mut best = own;
        for number in 0..self.neighbors[place].len() {
            let (from, weight) = self.neighbors[place][number];
            best = best.max(weight * self.best(from, hops - 1));
        }
        self.known[hops - 1][place] = Some(best);
        best
    }
}

/// Returns the probability of every trace of every living engram, the silent
/// ones included.
pub fn probabilities<'shadow>(
    shadow: &'shadow Shadow<'_>,
    now: Now,
    cue: &Embedding,
) -> BTreeMap<&'shadow TraceId, f64> {
    let rules = &shadow.script.rules;
    let cue = unit(cue);
    let traces: Vec<_> = shadow
        .engrams
        .values()
        .filter(|engram| engram.is_alive(now))
        .flat_map(|engram| &engram.traces)
        .collect();
    let places: BTreeMap<_, _> = traces
        .iter()
        .enumerate()
        .map(|(place, trace)| (&trace.id, place))
        .collect();
    let mut neighbors = vec![Vec::new(); traces.len()];
    for ((a, b), link) in shadow.links.iter().filter(|(_, link)| !link.is_faint(now)) {
        if let (Some(a), Some(b)) = (places.get(a), places.get(b)) {
            let weight = link.strength(now, rules.associations());
            neighbors[*a].push((*b, weight));
            neighbors[*b].push((*a, weight));
        }
    }
    let hops = usize::from(rules.waking().hops.as_u8());
    let mut routes = Routes {
        matches: traces
            .iter()
            .map(|trace| {
                let similarities = trace.cues.iter().map(|own| dot(&cue, own));
                chance(similarities.fold(-1.0, f64::max), rules)
            })
            .collect(),
        neighbors,
        known: vec![vec![None; traces.len()]; hops],
    };
    traces
        .iter()
        .enumerate()
        .map(|(place, trace)| {
            let awake = routes.best(place, hops);
            let strength = trace
                .life
                .as_ref()
                .map_or(1.0, |life| life.strength(now, rules.traces()));
            // The odds against, divided by what strength does for them.
            let against = (1.0 - awake) / awake / strength.powf(rules.waking().ease);
            (&trace.id, 1.0 / (1.0 + against))
        })
        .collect()
}

fn chance(similarity: f64, rules: &Rules) -> f64 {
    let waking = rules.waking();
    f64::midpoint(
        1.0,
        (waking.slope * (similarity - waking.middle) / 2.0).tanh(),
    )
}

/// Scales an embedding to length 1.
pub fn unit(embedding: &Embedding) -> Vec<f64> {
    let values: Vec<f64> = embedding
        .as_slice()
        .iter()
        .copied()
        .map(f64::from)
        .collect();
    let length = values.iter().map(|value| value * value).sum::<f64>().sqrt();
    values.into_iter().map(|value| value / length).collect()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
