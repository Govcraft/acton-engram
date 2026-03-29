use std::collections::HashMap;

use crate::types::{ExactMatch, F1Score};

/// Normalizes an answer string for scoring comparison.
///
/// Steps match the official SQuAD evaluation script:
/// 1. Convert to lowercase
/// 2. Remove punctuation (replace with space)
/// 3. Remove articles: "a", "an", "the"
/// 4. Collapse whitespace and trim
pub fn normalize_answer(answer: &str) -> String {
    // Step 1: lowercase
    let lowered = answer.to_lowercase();

    // Step 2: remove punctuation (replace with space)
    let no_punct: String = lowered
        .chars()
        .map(|c| if c.is_ascii_punctuation() { ' ' } else { c })
        .collect();

    // Step 3: remove articles
    let words: Vec<&str> = no_punct.split_whitespace().collect();
    let no_articles: Vec<&str> = words
        .into_iter()
        .filter(|w| !matches!(*w, "a" | "an" | "the"))
        .collect();

    // Step 4: collapse whitespace and trim
    no_articles.join(" ")
}

/// Tokenizes a normalized answer into word tokens for F1 computation.
pub fn tokenize_answer(normalized: &str) -> Vec<&str> {
    normalized.split_whitespace().collect()
}

/// Computes token-level F1 score between predicted and ground truth answers.
///
/// Both answers are normalized before comparison.
/// Uses multiset intersection (duplicate tokens count).
pub fn compute_f1(predicted: &str, ground_truth: &str) -> F1Score {
    let pred_normalized = normalize_answer(predicted);
    let truth_normalized = normalize_answer(ground_truth);
    let pred_tokens = tokenize_answer(&pred_normalized);
    let truth_tokens = tokenize_answer(&truth_normalized);

    if pred_tokens.is_empty() && truth_tokens.is_empty() {
        return F1Score::zero();
    }
    if pred_tokens.is_empty() || truth_tokens.is_empty() {
        return F1Score::zero();
    }

    // Count occurrences (multiset intersection)
    let mut pred_counts: HashMap<&str, usize> = HashMap::new();
    for t in &pred_tokens {
        *pred_counts.entry(t).or_insert(0) += 1;
    }
    let mut truth_counts: HashMap<&str, usize> = HashMap::new();
    for t in &truth_tokens {
        *truth_counts.entry(t).or_insert(0) += 1;
    }

    let common: usize = pred_counts
        .iter()
        .map(|(token, &count)| count.min(*truth_counts.get(token).unwrap_or(&0)))
        .sum();

    if common == 0 {
        return F1Score::zero();
    }

    let precision = common as f64 / pred_tokens.len() as f64;
    let recall = common as f64 / truth_tokens.len() as f64;

    let f1 = 2.0 * precision * recall / (precision + recall);
    F1Score::new(f1).unwrap_or(F1Score::zero())
}

/// Computes exact match after normalization.
pub fn compute_exact_match(predicted: &str, ground_truth: &str) -> ExactMatch {
    ExactMatch::new(normalize_answer(predicted) == normalize_answer(ground_truth))
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- normalize_answer tests ---

    #[test]
    fn normalize_lowercases() {
        assert_eq!(normalize_answer("HELLO"), "hello");
    }

    #[test]
    fn normalize_removes_punctuation() {
        assert_eq!(normalize_answer("Houston, Texas"), "houston texas");
    }

    #[test]
    fn normalize_removes_articles() {
        assert_eq!(normalize_answer("the quick brown fox"), "quick brown fox");
        assert_eq!(normalize_answer("a cat"), "cat");
        assert_eq!(normalize_answer("an apple"), "apple");
    }

    #[test]
    fn normalize_collapses_whitespace() {
        assert_eq!(normalize_answer("  hello   world  "), "hello world");
    }

    #[test]
    fn normalize_empty_string() {
        assert_eq!(normalize_answer(""), "");
    }

    #[test]
    fn normalize_all_articles() {
        assert_eq!(normalize_answer("the a an"), "");
    }

    // --- compute_f1 tests ---

    #[test]
    fn f1_exact_match() {
        let f1 = compute_f1("1923", "1923");
        assert!((f1.as_f64() - 1.0).abs() < 1e-10);
    }

    #[test]
    fn f1_partial_match() {
        // "in 1923" vs "1923"
        // pred tokens: ["in", "1923"], truth tokens: ["1923"]
        // common: 1, precision: 1/2, recall: 1/1
        // f1 = 2 * 0.5 * 1.0 / 1.5 = 2/3
        let f1 = compute_f1("in 1923", "1923");
        assert!((f1.as_f64() - 2.0 / 3.0).abs() < 1e-10);
    }

    #[test]
    fn f1_no_match() {
        let f1 = compute_f1("xyz", "abc");
        assert_eq!(f1.as_f64(), 0.0);
    }

    #[test]
    fn f1_empty_predicted() {
        let f1 = compute_f1("", "answer");
        assert_eq!(f1.as_f64(), 0.0);
    }

    #[test]
    fn f1_empty_ground_truth() {
        let f1 = compute_f1("answer", "");
        assert_eq!(f1.as_f64(), 0.0);
    }

    #[test]
    fn f1_both_empty() {
        let f1 = compute_f1("", "");
        assert_eq!(f1.as_f64(), 0.0);
    }

    #[test]
    fn f1_case_insensitive() {
        let f1 = compute_f1("ANSWER", "answer");
        assert!((f1.as_f64() - 1.0).abs() < 1e-10);
    }

    #[test]
    fn f1_punctuation_stripped() {
        let f1 = compute_f1("Houston, Texas", "Houston Texas");
        assert!((f1.as_f64() - 1.0).abs() < 1e-10);
    }

    #[test]
    fn f1_articles_stripped() {
        let f1 = compute_f1("the quick brown fox", "quick brown fox");
        assert!((f1.as_f64() - 1.0).abs() < 1e-10);
    }

    #[test]
    fn f1_partial_overlap() {
        // "a b c" vs "b c d"
        // After normalization, articles "a" removed: pred=["b","c"], truth=["b","c","d"]
        // common: 2, precision: 2/2=1.0, recall: 2/3
        // f1 = 2 * 1.0 * (2/3) / (1.0 + 2/3) = (4/3) / (5/3) = 4/5 = 0.8
        let f1 = compute_f1("a b c", "b c d");
        assert!((f1.as_f64() - 0.8).abs() < 1e-10);
    }

    #[test]
    fn f1_multiset_intersection() {
        // "cat cat dog" vs "cat dog dog"
        // pred_counts: cat=2, dog=1
        // truth_counts: cat=1, dog=2
        // common: min(2,1) + min(1,2) = 1 + 1 = 2
        // precision: 2/3, recall: 2/3
        // f1 = 2 * (2/3) * (2/3) / (4/3) = (8/9) / (4/3) = 2/3
        let f1 = compute_f1("cat cat dog", "cat dog dog");
        assert!((f1.as_f64() - 2.0 / 3.0).abs() < 1e-10);
    }

    // --- compute_exact_match tests ---

    #[test]
    fn em_exact() {
        assert!(compute_exact_match("1923", "1923").is_match());
    }

    #[test]
    fn em_case_insensitive() {
        assert!(compute_exact_match("ANSWER", "answer").is_match());
    }

    #[test]
    fn em_no_match() {
        assert!(!compute_exact_match("1923", "1924").is_match());
    }

    #[test]
    fn em_articles_stripped() {
        assert!(compute_exact_match("the cat", "cat").is_match());
    }

    #[test]
    fn em_both_empty() {
        assert!(compute_exact_match("", "").is_match());
    }
}

#[cfg(test)]
mod proptests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn f1_always_in_range(pred in "\\PC{0,100}", truth in "\\PC{0,100}") {
            let f1 = compute_f1(&pred, &truth);
            prop_assert!(f1.as_f64() >= 0.0);
            prop_assert!(f1.as_f64() <= 1.0);
        }

        #[test]
        fn f1_identical_strings_is_one_or_zero(s in "\\PC{1,100}") {
            let f1 = compute_f1(&s, &s);
            let normalized = normalize_answer(&s);
            if normalized.is_empty() {
                prop_assert_eq!(f1.as_f64(), 0.0);
            } else {
                prop_assert!((f1.as_f64() - 1.0).abs() < 1e-10);
            }
        }

        #[test]
        fn em_identical_strings_always_match(s in "\\PC{0,100}") {
            prop_assert!(compute_exact_match(&s, &s).is_match());
        }
    }
}
