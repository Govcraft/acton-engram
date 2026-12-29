//! Works out how likely each trace is to be needed, in another way than the
//! memory does.
//!
//! The memory pushes waking along a list of associations, hop by hop. This
//! asks each trace instead who could have left it asleep, back along its
//! associations.

use std::collections::BTreeMap;

use acton_engram::{Embedding, Matching, Now, Rivals, Rules, TraceId};

use super::{Shadow, ShadowTrace};

/// The traces of every living engram, by place.
struct Neighborhood {
    matches: Vec<f64>,
    neighbors: Vec<Vec<(usize, f64)>>,
    /// The most that a trace passes on in all.
    passed_on: f64,
    /// How likely each trace is to stay asleep, as far as it has been worked
    /// out, for each number of hops.
    known: Vec<Vec<Option<f64>>>,
}

impl Neighborhood {
    /// Returns how likely the trace at `place` is to stay asleep when waking
    /// crosses at most `hops` associations.
    fn asleep(&mut self, place: usize, hops: usize) -> f64 {
        let own = 1.0 - self.matches[place];
        if hops == 0 {
            return own;
        }
        if let Some(known) = self.known[hops - 1][place] {
            return known;
        }
        let mut asleep = own;
        for number in 0..self.neighbors[place].len() {
            let (from, weight) = self.neighbors[place][number];
            let weights: f64 = self.neighbors[from].iter().map(|(_, weight)| weight).sum();
            let passes = weight.min(self.passed_on * (weight / weights));
            asleep *= passes.mul_add(self.asleep(from, hops - 1) - 1.0, 1.0);
        }
        self.known[hops - 1][place] = Some(asleep);
        asleep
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
    let similarities: Vec<_> = traces.iter().map(|trace| dot(&cue, &trace.cue)).collect();
    let reminded = reminded(&traces, &cue, rules);
    let judged_by = field(&similarities, &rules.waking().traces.rivals);
    let mut neighborhood = Neighborhood {
        matches: similarities
            .into_iter()
            .zip(reminded)
            .map(|(similarity, asleep)| {
                (chance(similarity, judged_by, &rules.waking().traces) - 1.0).mul_add(asleep, 1.0)
            })
            .collect(),
        neighbors,
        passed_on: rules.waking().passed_on.as_f64(),
        known: vec![vec![None; traces.len()]; hops],
    };
    traces
        .iter()
        .enumerate()
        .map(|(place, trace)| {
            let asleep = neighborhood.asleep(place, hops);
            let strength = trace
                .life
                .as_ref()
                .map_or(1.0, |life| life.strength(now, rules.traces()));
            // The odds against, divided by what strength does for them.
            let against = asleep / (1.0 - asleep) / strength.powf(rules.waking().ease);
            (&trace.id, 1.0 / (1.0 + against))
        })
        .collect()
}

/// Returns how likely each trace is to stay asleep, going only by the situations
/// it matters in.
fn reminded(traces: &[&ShadowTrace], cue: &[f64], rules: &Rules) -> Vec<f64> {
    let similar = |(situation, _): &(Embedding, f64)| dot(cue, &unit(situation));
    // Each situation once, however many traces matter in it.
    let distinct: BTreeMap<Vec<u32>, f64> = traces
        .iter()
        .flat_map(|trace| &trace.situations)
        .map(|one| {
            let numbers = one.0.as_slice().iter().map(|number| number.to_bits());
            (numbers.collect(), similar(one))
        })
        .collect();
    let all: Vec<_> = distinct.into_values().collect();
    let judged_by = field(&all, &rules.waking().situations.rivals);
    traces
        .iter()
        .map(|trace| {
            let asleep = trace.situations.iter().map(|one| {
                one.1.mul_add(
                    -chance(similar(one), judged_by, &rules.waking().situations),
                    1.0,
                )
            });
            asleep.product()
        })
        .collect()
}

fn chance(similarity: f64, (mean, spread): (f64, f64), scale: &Matching) -> f64 {
    // The similarity at which the chance is even, and how steep it is there.
    let (even, steep) = (scale.middle.mul_add(spread, mean), scale.slope / spread);
    f64::midpoint(1.0, (steep * (similarity - even) / 2.0).tanh())
}

/// Returns the mean and the spread of the rivals. A rival that is missing gives
/// its share of both to the usual values.
fn field(similarities: &[f64], rivals: &Rivals) -> (f64, f64) {
    if rivals.most == 0 {
        return (rivals.usual, rivals.usual_spread);
    }
    let mut ordered = similarities.to_vec();
    ordered.sort_by(f64::total_cmp);
    let best: Vec<_> = ordered
        .into_iter()
        .rev()
        .take(usize::from(rivals.most))
        .collect();
    let (mut count, mut sum, mut apart) = (0.0, 0.0, 0.0);
    for (place, one) in best.iter().enumerate() {
        count += 1.0;
        sum += one;
        for other in &best[..place] {
            apart = (one - other).mul_add(one - other, apart);
        }
    }
    let missing = f64::from(rivals.most) - count;
    // The variance by how far apart each two of them are, without the mean.
    let own = if count > 0.0 {
        apart.sqrt() / count
    } else {
        0.0
    };
    let share = |total: f64| total / f64::from(rivals.most);
    let spread = share(missing.mul_add(rivals.usual_spread, own * count));
    (
        share(missing.mul_add(rivals.usual, sum)),
        spread.max(rivals.usual_spread / 10.0),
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
