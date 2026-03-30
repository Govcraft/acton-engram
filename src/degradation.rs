use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use rand::seq::SliceRandom;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::types::{
    CompressionRatio, DegradedText, PassageId, SalienceScore, TokenIndex,
};

/// Controls whether gap markers are inserted at removal points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default, clap::ValueEnum)]
pub enum GapMode {
    /// Concatenate survivors directly (original behavior).
    #[default]
    None,
    /// Insert `_` at each contiguous gap (single token, minimal overhead).
    Markers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DegradationPolicy {
    Salience,
    Random,
    InverseSalience,
}

/// A single scored token within a passage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenSalience {
    pub index: TokenIndex,
    pub text: String,
    pub token_id: u32,
    pub salience: SalienceScore,
    pub char_start: usize,
    pub char_end: usize,
}

/// All salience data for a single passage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PassageSalience {
    pub id: PassageId,
    pub tokens: Vec<TokenSalience>,
}

/// A degraded version of a passage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DegradedPassage {
    pub id: PassageId,
    pub policy: DegradationPolicy,
    pub compression_ratio: CompressionRatio,
    pub seed: Option<u64>,
    pub original_token_count: usize,
    pub surviving_token_count: usize,
    pub degraded_text: DegradedText,
    pub surviving_token_ids: Vec<u32>,
    pub answer_tokens_survived: bool,
}

// --- Pure selection functions ---

/// Returns indices of tokens to remove by ascending salience (lowest first).
///
/// Ties broken by token index (earlier tokens removed first for determinism).
pub fn select_salience_removal(
    tokens: &[TokenSalience],
    remove_count: usize,
) -> Vec<TokenIndex> {
    let mut indexed: Vec<(usize, &TokenSalience)> = tokens.iter().enumerate().collect();
    indexed.sort_by(|(idx_a, a), (idx_b, b)| {
        a.salience
            .total_cmp(&b.salience)
            .then_with(|| idx_a.cmp(idx_b))
    });
    indexed
        .iter()
        .take(remove_count)
        .map(|(i, _)| TokenIndex::new(*i))
        .collect()
}

/// Returns indices of tokens to remove by descending salience (highest first).
pub fn select_inverse_salience_removal(
    tokens: &[TokenSalience],
    remove_count: usize,
) -> Vec<TokenIndex> {
    let mut indexed: Vec<(usize, &TokenSalience)> = tokens.iter().enumerate().collect();
    indexed.sort_by(|(idx_a, a), (idx_b, b)| {
        b.salience
            .total_cmp(&a.salience)
            .then_with(|| idx_a.cmp(idx_b))
    });
    indexed
        .iter()
        .take(remove_count)
        .map(|(i, _)| TokenIndex::new(*i))
        .collect()
}

/// Returns indices of tokens to remove uniformly at random.
///
/// Uses ChaCha8Rng seeded with `seed` for deterministic reproducibility.
pub fn select_random_removal(
    token_count: usize,
    remove_count: usize,
    seed: u64,
) -> Vec<TokenIndex> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut indices: Vec<usize> = (0..token_count).collect();
    indices.shuffle(&mut rng);
    indices
        .into_iter()
        .take(remove_count)
        .map(TokenIndex::new)
        .collect()
}

/// Generates a deterministic seed for a specific passage + seed_index combination.
pub fn passage_seed(passage_id: &PassageId, seed_index: u64) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    passage_id.to_string().hash(&mut hasher);
    seed_index.hash(&mut hasher);
    hasher.finish()
}

/// Reconstructs text from surviving tokens.
///
/// With `GapMode::None`: concatenates survivors directly.
/// With `GapMode::Markers`: inserts `[...]` at each contiguous gap.
pub fn reconstruct_text_from_strings(
    tokens: &[TokenSalience],
    remove_indices: &[TokenIndex],
    gap_mode: GapMode,
) -> DegradedText {
    let remove_set: HashSet<usize> = remove_indices.iter().map(|i| i.as_usize()).collect();

    let mut parts: Vec<String> = Vec::new();
    let mut in_gap = false;

    for (i, token) in tokens.iter().enumerate() {
        if remove_set.contains(&i) {
            if gap_mode == GapMode::Markers && !in_gap {
                parts.push("_".to_owned());
            }
            in_gap = true;
        } else {
            in_gap = false;
            parts.push(token.text.clone());
        }
    }

    DegradedText::new(normalize_whitespace(&parts.join("")))
}

/// Reconstructs text using a tokenizer's decode on surviving token IDs.
///
/// With `GapMode::None`: decodes surviving IDs directly.
/// With `GapMode::Markers`: decodes contiguous runs of survivors and
/// interleaves `[...]` at gap boundaries.
pub fn reconstruct_text_via_tokenizer<T: crate::salience::TextTokenizer>(
    tokens: &[TokenSalience],
    remove_indices: &[TokenIndex],
    tokenizer: &T,
    gap_mode: GapMode,
) -> Result<DegradedText, crate::degradation_error::DegradationError> {
    let remove_set: HashSet<usize> = remove_indices.iter().map(|i| i.as_usize()).collect();

    if gap_mode == GapMode::None {
        let ids = surviving_token_ids(tokens, remove_indices);
        let decoded = tokenizer
            .decode(&ids, true)
            .map_err(|e| crate::degradation_error::DegradationError::DetokenizationFailed {
                passage_id: crate::types::PassageId::from_squad_id("unknown"),
                message: e.to_string(),
            })?;
        return Ok(DegradedText::new(normalize_whitespace(&decoded)));
    }

    // Markers mode: decode contiguous runs, interleave [...] at gaps
    let mut parts: Vec<String> = Vec::new();
    let mut run_ids: Vec<u32> = Vec::new();
    let mut in_gap = false;

    for (i, token) in tokens.iter().enumerate() {
        if remove_set.contains(&i) {
            if !in_gap {
                // Flush any accumulated run
                if !run_ids.is_empty() {
                    let decoded = tokenizer.decode(&run_ids, true).map_err(|e| {
                        crate::degradation_error::DegradationError::DetokenizationFailed {
                            passage_id: crate::types::PassageId::from_squad_id("unknown"),
                            message: e.to_string(),
                        }
                    })?;
                    parts.push(decoded);
                    run_ids.clear();
                }
                parts.push("_".to_owned());
            }
            in_gap = true;
        } else {
            in_gap = false;
            run_ids.push(token.token_id);
        }
    }

    // Flush final run
    if !run_ids.is_empty() {
        let decoded = tokenizer.decode(&run_ids, true).map_err(|e| {
            crate::degradation_error::DegradationError::DetokenizationFailed {
                passage_id: crate::types::PassageId::from_squad_id("unknown"),
                message: e.to_string(),
            }
        })?;
        parts.push(decoded);
    }

    Ok(DegradedText::new(normalize_whitespace(&parts.join(" "))))
}

/// Returns surviving token IDs after removal.
pub fn surviving_token_ids(
    tokens: &[TokenSalience],
    remove_indices: &[TokenIndex],
) -> Vec<u32> {
    let remove_set: HashSet<usize> = remove_indices.iter().map(|i| i.as_usize()).collect();
    tokens
        .iter()
        .enumerate()
        .filter(|(i, _)| !remove_set.contains(i))
        .map(|(_, t)| t.token_id)
        .collect()
}

/// Normalizes whitespace: collapse multiple spaces, trim.
pub fn normalize_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Checks whether the ground-truth answer tokens survived degradation.
///
/// Uses tokenizer-provided character offsets for overlap detection.
pub fn check_answer_survival(
    tokens: &[TokenSalience],
    remove_indices: &[TokenIndex],
    answer_start: usize,
    answer_len: usize,
) -> bool {
    let remove_set: HashSet<usize> = remove_indices.iter().map(|i| i.as_usize()).collect();
    let answer_end = answer_start + answer_len;

    for (idx, token) in tokens.iter().enumerate() {
        // Check if this token overlaps with the answer span
        if token.char_start < answer_end
            && token.char_end > answer_start
            && remove_set.contains(&idx)
        {
            return false;
        }
    }
    true
}

/// Applies a single degradation policy at a single compression ratio.
pub fn apply_degradation(
    salience: &PassageSalience,
    policy: DegradationPolicy,
    ratio: CompressionRatio,
    answer_start: usize,
    answer_len: usize,
    seed: Option<u64>,
    gap_mode: GapMode,
) -> DegradedPassage {
    let remove_count = ratio.tokens_to_remove(salience.tokens.len());

    let remove_indices = match policy {
        DegradationPolicy::Salience => {
            select_salience_removal(&salience.tokens, remove_count)
        }
        DegradationPolicy::InverseSalience => {
            select_inverse_salience_removal(&salience.tokens, remove_count)
        }
        DegradationPolicy::Random => {
            select_random_removal(salience.tokens.len(), remove_count, seed.unwrap_or(0))
        }
    };

    let degraded_text = reconstruct_text_from_strings(&salience.tokens, &remove_indices, gap_mode);
    let surviving_ids = surviving_token_ids(&salience.tokens, &remove_indices);
    let answer_survived =
        check_answer_survival(&salience.tokens, &remove_indices, answer_start, answer_len);

    DegradedPassage {
        id: salience.id.clone(),
        policy,
        compression_ratio: ratio,
        seed,
        original_token_count: salience.tokens.len(),
        surviving_token_count: salience.tokens.len() - remove_count,
        degraded_text,
        surviving_token_ids: surviving_ids,
        answer_tokens_survived: answer_survived,
    }
}

/// Configuration for a degradation operation.
pub struct DegradationConfig {
    pub policy: DegradationPolicy,
    pub ratio: CompressionRatio,
    pub answer_start: usize,
    pub answer_len: usize,
    pub seed: Option<u64>,
    pub gap_mode: GapMode,
}

/// Applies degradation using a tokenizer for text reconstruction.
pub fn apply_degradation_with_tokenizer<T: crate::salience::TextTokenizer>(
    salience: &PassageSalience,
    cfg: &DegradationConfig,
    tokenizer: &T,
) -> Result<DegradedPassage, crate::degradation_error::DegradationError> {
    let remove_count = cfg.ratio.tokens_to_remove(salience.tokens.len());

    let remove_indices = match cfg.policy {
        DegradationPolicy::Salience => {
            select_salience_removal(&salience.tokens, remove_count)
        }
        DegradationPolicy::InverseSalience => {
            select_inverse_salience_removal(&salience.tokens, remove_count)
        }
        DegradationPolicy::Random => {
            select_random_removal(salience.tokens.len(), remove_count, cfg.seed.unwrap_or(0))
        }
    };

    let degraded_text =
        reconstruct_text_via_tokenizer(&salience.tokens, &remove_indices, tokenizer, cfg.gap_mode)?;
    let surviving_ids = surviving_token_ids(&salience.tokens, &remove_indices);
    let answer_survived =
        check_answer_survival(&salience.tokens, &remove_indices, cfg.answer_start, cfg.answer_len);

    Ok(DegradedPassage {
        id: salience.id.clone(),
        policy: cfg.policy,
        compression_ratio: cfg.ratio,
        seed: cfg.seed,
        original_token_count: salience.tokens.len(),
        surviving_token_count: salience.tokens.len() - remove_count,
        degraded_text,
        surviving_token_ids: surviving_ids,
        answer_tokens_survived: answer_survived,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_tokens(saliences: &[f32]) -> Vec<TokenSalience> {
        saliences
            .iter()
            .enumerate()
            .map(|(i, &s)| TokenSalience {
                index: TokenIndex::new(i),
                text: format!("tok{i}"),
                token_id: i as u32,
                salience: SalienceScore::new(s).unwrap_or_else(|e| panic!("{e}")),
                char_start: i * 4,
                char_end: (i + 1) * 4,
            })
            .collect()
    }

    #[test]
    fn salience_removal_picks_lowest() {
        let tokens = make_tokens(&[1.0, 3.0, 2.0, 5.0]);
        let removed = select_salience_removal(&tokens, 2);
        let indices: Vec<usize> = removed.iter().map(|i| i.as_usize()).collect();
        // Lowest salience: 1.0 (idx 0), 2.0 (idx 2)
        assert!(indices.contains(&0));
        assert!(indices.contains(&2));
    }

    #[test]
    fn inverse_salience_removal_picks_highest() {
        let tokens = make_tokens(&[1.0, 3.0, 2.0, 5.0]);
        let removed = select_inverse_salience_removal(&tokens, 2);
        let indices: Vec<usize> = removed.iter().map(|i| i.as_usize()).collect();
        // Highest salience: 5.0 (idx 3), 3.0 (idx 1)
        assert!(indices.contains(&3));
        assert!(indices.contains(&1));
    }

    #[test]
    fn random_removal_is_deterministic() {
        let r1 = select_random_removal(10, 5, 42);
        let r2 = select_random_removal(10, 5, 42);
        assert_eq!(r1, r2);
    }

    #[test]
    fn random_removal_different_seeds_differ() {
        let r1 = select_random_removal(100, 50, 42);
        let r2 = select_random_removal(100, 50, 99);
        assert_ne!(r1, r2);
    }

    #[test]
    fn normalize_whitespace_collapses() {
        assert_eq!(normalize_whitespace("  hello   world  "), "hello world");
    }

    #[test]
    fn normalize_whitespace_idempotent() {
        let text = "  hello   world  ";
        let once = normalize_whitespace(text);
        let twice = normalize_whitespace(&once);
        assert_eq!(once, twice);
    }

    #[test]
    fn answer_survival_survives_when_not_removed() {
        let tokens = make_tokens(&[1.0, 3.0, 2.0, 5.0]);
        // Remove tokens 0 and 2 (indices with lowest salience)
        let remove = vec![TokenIndex::new(0), TokenIndex::new(2)];
        // Answer at char_start=4, len=4 -> covers token 1 (char 4..8)
        assert!(check_answer_survival(&tokens, &remove, 4, 4));
    }

    #[test]
    fn answer_survival_fails_when_removed() {
        let tokens = make_tokens(&[1.0, 3.0, 2.0, 5.0]);
        // Remove token 1
        let remove = vec![TokenIndex::new(1)];
        // Answer at char_start=4, len=4 -> covers token 1 (char 4..8)
        assert!(!check_answer_survival(&tokens, &remove, 4, 4));
    }

    #[test]
    fn passage_seed_is_deterministic() {
        let id = PassageId::from_squad_id("test");
        assert_eq!(passage_seed(&id, 0), passage_seed(&id, 0));
    }

    #[test]
    fn passage_seed_differs_by_index() {
        let id = PassageId::from_squad_id("test");
        assert_ne!(passage_seed(&id, 0), passage_seed(&id, 1));
    }

    #[test]
    fn surviving_token_count_invariant() {
        let tokens = make_tokens(&[1.0, 3.0, 2.0, 5.0]);
        let remove = select_salience_removal(&tokens, 2);
        let survivors = surviving_token_ids(&tokens, &remove);
        assert_eq!(tokens.len() - remove.len(), survivors.len());
    }

    #[test]
    fn reconstruct_text_concatenates_survivors() {
        let tokens = make_tokens(&[1.0, 3.0, 2.0, 5.0]);
        // Remove tokens 0 and 2
        let remove = vec![TokenIndex::new(0), TokenIndex::new(2)];
        let text = reconstruct_text_from_strings(&tokens, &remove, GapMode::None);
        assert_eq!(text.as_str(), "tok1tok3");
    }

    #[test]
    fn reconstruct_with_gap_markers() {
        let tokens = make_tokens(&[1.0, 3.0, 2.0, 5.0]);
        // Remove tokens 0 and 2 (non-contiguous gaps)
        let remove = vec![TokenIndex::new(0), TokenIndex::new(2)];
        let text = reconstruct_text_from_strings(&tokens, &remove, GapMode::Markers);
        assert!(text.as_str().contains("_"), "should contain gap marker");
        assert!(text.as_str().contains("tok1"), "should contain surviving token");
    }

    #[test]
    fn reconstruct_contiguous_gap_single_marker() {
        let tokens = make_tokens(&[1.0, 2.0, 3.0, 5.0]);
        // Remove tokens 1 and 2 (contiguous)
        let remove = vec![TokenIndex::new(1), TokenIndex::new(2)];
        let text = reconstruct_text_from_strings(&tokens, &remove, GapMode::Markers);
        let marker_count = text.as_str().matches("_").count();
        assert_eq!(marker_count, 1, "contiguous gap should produce single marker");
    }

    #[test]
    fn apply_degradation_produces_correct_counts() {
        let tokens = make_tokens(&[1.0, 3.0, 2.0, 5.0]);
        let salience = PassageSalience {
            id: PassageId::from_squad_id("test"),
            tokens,
        };
        let result = apply_degradation(
            &salience,
            DegradationPolicy::Salience,
            CompressionRatio::FIFTY_PERCENT,
            4,
            4,
            None,
            GapMode::None,
        );
        assert_eq!(result.original_token_count, 4);
        assert_eq!(result.surviving_token_count, 2);
    }
}
