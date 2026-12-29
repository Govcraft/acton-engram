//! A graph of associations that never fades, searched as `HippoRAG` does.

use std::collections::BTreeSet;

/// How many times activation is passed on. With the highest chance to go on
/// that is tried, 0.85, less than 1% of it is still moving after this.
const ROUNDS: usize = 30;

/// Links between traces, all equally strong.
#[derive(Debug, Default)]
pub struct Graph {
    links: Vec<BTreeSet<usize>>,
}

impl Graph {
    pub fn link(&mut self, a: usize, b: usize) {
        if a != b {
            let most = a.max(b) + 1;
            if self.links.len() < most {
                self.links.resize_with(most, BTreeSet::new);
            }
            for (from, to) in [(a, b), (b, a)] {
                if let Some(links) = self.links.get_mut(from) {
                    links.insert(to);
                }
            }
        }
    }

    /// Personalized `PageRank`. Activation starts at the traces that match, and
    /// at each step goes on along a link with the chance `go_on`, or else starts
    /// again. The result is scaled so that a trace without links keeps its
    /// match.
    pub fn activate(&self, matches: &[f64], go_on: f64) -> Vec<f64> {
        let mut now = matches.to_vec();
        for _ in 0..ROUNDS {
            let mut next = matches.to_vec();
            for (from, amount) in now.iter().enumerate() {
                let Some(links) = self.links.get(from).filter(|links| !links.is_empty()) else {
                    continue;
                };
                #[expect(clippy::cast_precision_loss, reason = "far fewer links than 2^52")]
                let share = go_on * amount / links.len() as f64;
                for to in links {
                    if let Some(next) = next.get_mut(*to) {
                        *next += share;
                    }
                }
            }
            now = next;
        }
        now
    }
}

#[cfg(test)]
mod tests {
    use super::Graph;

    #[test]
    fn activation_reaches_linked_traces_and_leaves_the_rest_alone() {
        let mut graph = Graph::default();
        graph.link(0, 1);
        let active = graph.activate(&[0.9, 0.0, 0.3], 0.5);
        // For two linked traces, a = 0.9 + b / 2 and b = a / 2.
        let [a, b, c] = active[..] else {
            panic!("expected three traces, not {active:?}");
        };
        assert!((a - 1.2).abs() < 1e-6 && (b - 0.6).abs() < 1e-6, "{a} {b}");
        assert!((c - 0.3).abs() < 1e-12);
    }
}
