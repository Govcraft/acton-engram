//! Keyword search with BM25, for `SurrealDB`'s recipe.

use std::collections::HashMap;

const K1: f64 = 1.2;
const B: f64 = 0.75;

/// The words of every text in one memory.
#[derive(Debug, Default)]
pub struct Keywords {
    /// For each text, how often it has each word, and its length.
    texts: HashMap<usize, (HashMap<u32, f64>, f64)>,
    having: HashMap<u32, f64>,
    length: f64,
}

impl Keywords {
    pub fn add(&mut self, trace: usize, words: &[u32]) {
        let mut counts = HashMap::new();
        for word in words {
            *counts.entry(*word).or_insert(0.0) += 1.0;
        }
        for word in counts.keys() {
            *self.having.entry(*word).or_insert(0.0) += 1.0;
        }
        let length = counts.values().sum();
        self.length += length;
        self.texts.insert(trace, (counts, length));
    }

    pub fn remove(&mut self, trace: usize) {
        if let Some((counts, length)) = self.texts.remove(&trace) {
            self.length -= length;
            for word in counts.keys() {
                self.having.entry(*word).and_modify(|count| *count -= 1.0);
            }
        }
    }

    /// The score of one text for a query without repeated words. It is 0 if
    /// they share no word.
    #[expect(clippy::cast_precision_loss, reason = "far fewer texts than 2^52")]
    pub fn score(&self, trace: usize, query: &[u32]) -> f64 {
        let Some((counts, length)) = self.texts.get(&trace) else {
            return 0.0;
        };
        let texts = self.texts.len() as f64;
        let relative = length * texts / self.length;
        query
            .iter()
            .filter_map(|word| Some((counts.get(word)?, self.having.get(word)?)))
            .map(|(uses, having)| {
                let rarity = ((texts - having + 0.5) / (having + 0.5)).ln_1p();
                rarity * uses * (K1 + 1.0) / K1.mul_add(B.mul_add(relative, 1.0 - B), *uses)
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::Keywords;

    #[test]
    fn rare_words_count_for_more_and_removed_texts_for_nothing() {
        let mut keywords = Keywords::default();
        keywords.add(0, &[1, 2]);
        keywords.add(1, &[1, 3]);
        keywords.add(2, &[1, 4]);
        assert!(keywords.score(0, &[2]) > keywords.score(0, &[1]));
        assert!(keywords.score(0, &[9]) <= 0.0);
        // One text left, of average length: ln(1 + 0.5 / 1.5) for its one word.
        keywords.remove(1);
        keywords.remove(2);
        let expected = (0.5_f64 / 1.5).ln_1p();
        assert!((keywords.score(0, &[2]) - expected).abs() < 1e-12);
    }
}
