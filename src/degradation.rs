use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::ops::Range;

use rand::SeedableRng;
use rand::seq::SliceRandom;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::types::{CompressionRatio, DegradedText, PassageId, SalienceScore, TokenIndex};

/// Controls whether gap markers are inserted at removal points.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default, clap::ValueEnum,
)]
pub enum GapMode {
    /// Concatenate survivors directly (original behavior).
    #[default]
    None,
    /// Insert `_` at each contiguous gap (single token, minimal overhead).
    Markers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, clap::ValueEnum)]
pub enum DegradationPolicy {
    /// Remove the least surprising tokens first.
    Salience,
    /// Remove tokens at random.
    Random,
    /// Remove the most surprising tokens first.
    InverseSalience,
    /// Remove whole words, lowest total surprisal first.
    WordSalience,
    /// Remove whole words, lowest surprisal per token first.
    WordMeanSalience,
    /// Remove whole words at random.
    WordRandom,
    /// Remove whole words, most common first. Needs no model.
    WordCommon,
    /// Remove whole words, shortest first. Needs no model.
    WordShort,
}

impl DegradationPolicy {
    /// Whether the policy draws from a seed, and so needs several samples.
    pub fn is_random(self) -> bool {
        matches!(self, Self::Random | Self::WordRandom)
    }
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
pub fn select_salience_removal(tokens: &[TokenSalience], remove_count: usize) -> Vec<TokenIndex> {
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

// --- Whole-word selection ---

/// Groups tokens into whitespace-delimited words, as ranges of token positions.
///
/// A token belongs to the word holding its first non-space byte. A token that
/// is only whitespace joins the word after it, so removing a word also removes
/// the space in front of it. The ranges are in order and cover every token.
pub fn group_tokens_into_words(tokens: &[TokenSalience], passage: &str) -> Vec<Range<usize>> {
    let word_ends = word_end_offsets(passage);
    let last_word = word_ends.len().saturating_sub(1);
    let word_of = |token: &TokenSalience| {
        let span = passage.as_bytes().get(token.char_start..token.char_end);
        let leading = span.map_or(0, |bytes| {
            bytes.iter().take_while(|b| b.is_ascii_whitespace()).count()
        });
        let position = token.char_start + leading;
        word_ends
            .partition_point(|&end| end <= position)
            .min(last_word)
    };

    let mut groups: Vec<Range<usize>> = Vec::new();
    let mut current_word = None;
    for (i, token) in tokens.iter().enumerate() {
        let word = word_of(token);
        match groups.last_mut() {
            Some(group) if current_word == Some(word) => group.end = i + 1,
            _ => groups.push(i..i + 1),
        }
        current_word = Some(word);
    }
    groups
}

/// Byte offset at which each whitespace-delimited word ends.
fn word_end_offsets(passage: &str) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut in_word = false;
    for (offset, c) in passage.char_indices() {
        if in_word && c.is_whitespace() {
            ends.push(offset);
        }
        in_word = !c.is_whitespace();
    }
    if in_word {
        ends.push(passage.len());
    }
    ends
}

/// Removes whole words in the given order until at least `remove_count` tokens
/// are gone. At least one word always survives.
///
/// Reaching the token budget, rather than stopping short of it, means a
/// whole-word policy never keeps more tokens than a token policy at the same
/// ratio, except where only one word is left.
fn remove_words_in_order(
    words: &[Range<usize>],
    order: impl Iterator<Item = usize>,
    remove_count: usize,
) -> Vec<TokenIndex> {
    let mut removed = Vec::new();
    for word in order.take(words.len().saturating_sub(1)) {
        if removed.len() >= remove_count {
            break;
        }
        removed.extend(words[word].clone().map(TokenIndex::new));
    }
    removed
}

/// Selects whole words to remove, lowest score first.
///
/// Ties are broken by position, as in token-level removal.
pub fn select_word_salience_removal(
    tokens: &[TokenSalience],
    words: &[Range<usize>],
    remove_count: usize,
    per_token: bool,
) -> Vec<TokenIndex> {
    let scores: Vec<f64> = words
        .iter()
        .map(|word| {
            let total: f64 = tokens[word.clone()]
                .iter()
                .map(|t| f64::from(t.salience.as_f32()))
                .sum();
            if per_token {
                total / word.len() as f64
            } else {
                total
            }
        })
        .collect();
    let mut order: Vec<usize> = (0..words.len()).collect();
    order.sort_by(|&a, &b| scores[a].total_cmp(&scores[b]).then(a.cmp(&b)));
    remove_words_in_order(words, order.into_iter(), remove_count)
}

/// Lowercases a word and strips the punctuation around it.
fn normalized_word(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// How many distinct passages each word appears in.
#[derive(Debug, Clone, Default)]
pub struct WordCounts(HashMap<String, usize>);

impl WordCounts {
    /// Counts each word once per distinct passage.
    pub fn from_passages<'a>(passages: impl IntoIterator<Item = &'a str>) -> Self {
        let distinct: HashSet<&str> = passages.into_iter().collect();
        let mut counts = HashMap::new();
        for passage in distinct {
            let words: HashSet<String> = passage.split_whitespace().map(normalized_word).collect();
            for word in words {
                *counts.entry(word).or_insert(0) += 1;
            }
        }
        Self(counts)
    }

    fn count(&self, word: &str) -> usize {
        self.0.get(word).copied().unwrap_or(0)
    }
}

/// Selects whole words to remove without a model: the most common first when
/// `counts` is given, otherwise the shortest first.
///
/// Equally common words go shortest first, then by position.
pub fn select_simple_word_removal(
    tokens: &[TokenSalience],
    words: &[Range<usize>],
    remove_count: usize,
    passage: &str,
    counts: Option<&WordCounts>,
) -> Vec<TokenIndex> {
    let keys: Vec<(Reverse<usize>, usize)> = words
        .iter()
        .map(|word| {
            let span = tokens[word.start].char_start..tokens[word.end - 1].char_end;
            let word = normalized_word(passage.get(span).unwrap_or_default());
            let count = counts.map_or(0, |counts| counts.count(&word));
            (Reverse(count), word.chars().count())
        })
        .collect();
    let mut order: Vec<usize> = (0..words.len()).collect();
    order.sort_by_key(|&word| (keys[word], word));
    remove_words_in_order(words, order.into_iter(), remove_count)
}

/// Selects whole words to remove uniformly at random.
pub fn select_word_random_removal(
    words: &[Range<usize>],
    remove_count: usize,
    seed: u64,
) -> Vec<TokenIndex> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut order: Vec<usize> = (0..words.len()).collect();
    order.shuffle(&mut rng);
    remove_words_in_order(words, order.into_iter(), remove_count)
}

/// Rebuilds text by cutting the surviving token spans out of the passage.
///
/// This needs no tokenizer. Bytes left over from a split character become the
/// Unicode replacement character, as they do in a tokenizer's decode.
pub fn reconstruct_text_from_passage(
    tokens: &[TokenSalience],
    remove_indices: &[TokenIndex],
    passage: &str,
    gap_mode: GapMode,
) -> DegradedText {
    let remove_set: HashSet<usize> = remove_indices.iter().map(|i| i.as_usize()).collect();
    let mut bytes: Vec<u8> = Vec::with_capacity(passage.len());
    let mut in_gap = false;
    for (i, token) in tokens.iter().enumerate() {
        if remove_set.contains(&i) {
            if gap_mode == GapMode::Markers && !in_gap {
                bytes.extend_from_slice(b" _ ");
            }
            in_gap = true;
        } else {
            in_gap = false;
            let span = passage.as_bytes().get(token.char_start..token.char_end);
            bytes.extend_from_slice(span.unwrap_or_default());
        }
    }
    DegradedText::new(normalize_whitespace(&String::from_utf8_lossy(&bytes)))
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
        let decoded = tokenizer.decode(&ids, true).map_err(|e| {
            crate::degradation_error::DegradationError::DetokenizationFailed {
                passage_id: crate::types::PassageId::from_squad_id("unknown"),
                message: e.to_string(),
            }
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
pub fn surviving_token_ids(tokens: &[TokenSalience], remove_indices: &[TokenIndex]) -> Vec<u32> {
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

/// Picks the token positions a policy removes at a ratio.
fn select_removal(
    tokens: &[TokenSalience],
    policy: DegradationPolicy,
    ratio: CompressionRatio,
    seed: Option<u64>,
    passage: &str,
    word_counts: &WordCounts,
) -> Vec<TokenIndex> {
    let remove_count = ratio.tokens_to_remove(tokens.len());
    let words = || group_tokens_into_words(tokens, passage);
    match policy {
        DegradationPolicy::Salience => select_salience_removal(tokens, remove_count),
        DegradationPolicy::InverseSalience => select_inverse_salience_removal(tokens, remove_count),
        DegradationPolicy::Random => {
            select_random_removal(tokens.len(), remove_count, seed.unwrap_or(0))
        }
        DegradationPolicy::WordSalience => {
            select_word_salience_removal(tokens, &words(), remove_count, false)
        }
        DegradationPolicy::WordMeanSalience => {
            select_word_salience_removal(tokens, &words(), remove_count, true)
        }
        DegradationPolicy::WordRandom => {
            select_word_random_removal(&words(), remove_count, seed.unwrap_or(0))
        }
        DegradationPolicy::WordCommon => {
            select_simple_word_removal(tokens, &words(), remove_count, passage, Some(word_counts))
        }
        DegradationPolicy::WordShort => {
            select_simple_word_removal(tokens, &words(), remove_count, passage, None)
        }
    }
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
    let passage: String = salience.tokens.iter().map(|t| t.text.as_str()).collect();
    let word_counts = WordCounts::from_passages([passage.as_str()]);
    let remove_indices = select_removal(
        &salience.tokens,
        policy,
        ratio,
        seed,
        &passage,
        &word_counts,
    );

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
        surviving_token_count: salience.tokens.len() - remove_indices.len(),
        degraded_text,
        surviving_token_ids: surviving_ids,
        answer_tokens_survived: answer_survived,
    }
}

/// Configuration for a degradation operation.
pub struct DegradationConfig<'a> {
    pub policy: DegradationPolicy,
    pub ratio: CompressionRatio,
    pub answer_start: usize,
    pub answer_len: usize,
    pub seed: Option<u64>,
    pub gap_mode: GapMode,
    /// Used only by [`DegradationPolicy::WordCommon`].
    pub word_counts: &'a WordCounts,
}

/// Applies degradation using a tokenizer for text reconstruction.
pub fn apply_degradation_with_tokenizer<T: crate::salience::TextTokenizer>(
    salience: &PassageSalience,
    cfg: &DegradationConfig<'_>,
    tokenizer: &T,
    passage: &str,
) -> Result<DegradedPassage, crate::degradation_error::DegradationError> {
    let remove_indices = select_removal(
        &salience.tokens,
        cfg.policy,
        cfg.ratio,
        cfg.seed,
        passage,
        cfg.word_counts,
    );

    let degraded_text =
        reconstruct_text_via_tokenizer(&salience.tokens, &remove_indices, tokenizer, cfg.gap_mode)?;
    let surviving_ids = surviving_token_ids(&salience.tokens, &remove_indices);
    let answer_survived = check_answer_survival(
        &salience.tokens,
        &remove_indices,
        cfg.answer_start,
        cfg.answer_len,
    );

    Ok(DegradedPassage {
        id: salience.id.clone(),
        policy: cfg.policy,
        compression_ratio: cfg.ratio,
        seed: cfg.seed,
        original_token_count: salience.tokens.len(),
        surviving_token_count: salience.tokens.len() - remove_indices.len(),
        degraded_text,
        surviving_token_ids: surviving_ids,
        answer_tokens_survived: answer_survived,
    })
}

/// Applies degradation using only the original passage for reconstruction.
///
/// For backends whose tokenizer is not available locally.
pub fn apply_degradation_to_passage(
    salience: &PassageSalience,
    cfg: &DegradationConfig<'_>,
    passage: &str,
) -> DegradedPassage {
    let tokens = &salience.tokens;
    let removed = select_removal(
        tokens,
        cfg.policy,
        cfg.ratio,
        cfg.seed,
        passage,
        cfg.word_counts,
    );

    DegradedPassage {
        id: salience.id.clone(),
        policy: cfg.policy,
        compression_ratio: cfg.ratio,
        seed: cfg.seed,
        original_token_count: tokens.len(),
        surviving_token_count: tokens.len() - removed.len(),
        degraded_text: reconstruct_text_from_passage(tokens, &removed, passage, cfg.gap_mode),
        surviving_token_ids: surviving_token_ids(tokens, &removed),
        answer_tokens_survived: check_answer_survival(
            tokens,
            &removed,
            cfg.answer_start,
            cfg.answer_len,
        ),
    }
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
        assert!(
            text.as_str().contains("tok1"),
            "should contain surviving token"
        );
    }

    #[test]
    fn reconstruct_contiguous_gap_single_marker() {
        let tokens = make_tokens(&[1.0, 2.0, 3.0, 5.0]);
        // Remove tokens 1 and 2 (contiguous)
        let remove = vec![TokenIndex::new(1), TokenIndex::new(2)];
        let text = reconstruct_text_from_strings(&tokens, &remove, GapMode::Markers);
        let marker_count = text.as_str().matches("_").count();
        assert_eq!(
            marker_count, 1,
            "contiguous gap should produce single marker"
        );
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

    /// Cuts `passage` into the given pieces, each with the given salience.
    fn tokens_from_pieces(pieces: &[(&str, f32)]) -> (String, Vec<TokenSalience>) {
        let mut passage = String::new();
        let mut tokens = Vec::new();
        for (i, &(text, salience)) in pieces.iter().enumerate() {
            let char_start = passage.len();
            passage.push_str(text);
            tokens.push(TokenSalience {
                index: TokenIndex::new(i),
                text: text.to_owned(),
                token_id: i as u32,
                salience: SalienceScore::new(salience).unwrap_or_else(|e| panic!("{e}")),
                char_start,
                char_end: passage.len(),
            });
        }
        (passage, tokens)
    }

    /// Gemma-style pieces: one token per digit, with the space on its own.
    fn dated_passage() -> (String, Vec<TokenSalience>) {
        tokens_from_pieces(&[
            ("The", 9.0),
            (" Norm", 8.0),
            ("ans", 0.1),
            (" won", 3.0),
            (" in", 1.0),
            (" ", 0.2),
            ("1", 0.5),
            ("0", 4.0),
            ("6", 5.0),
            ("6", 0.3),
            (",", 0.4),
        ])
    }

    fn degrade(policy: DegradationPolicy, ratio: f32) -> DegradedPassage {
        let (passage, tokens) = dated_passage();
        let salience = PassageSalience {
            id: PassageId::from_squad_id("test"),
            tokens,
        };
        let cfg = DegradationConfig {
            policy,
            ratio: CompressionRatio::new(ratio).unwrap_or_else(|e| panic!("{e}")),
            answer_start: 19,
            answer_len: 4,
            seed: Some(7),
            gap_mode: GapMode::None,
            word_counts: &WordCounts::from_passages(["The day", "won the", "in the", "in"]),
        };
        apply_degradation_to_passage(&salience, &cfg, &passage)
    }

    #[test]
    fn words_keep_their_pieces_punctuation_and_leading_space() {
        let (passage, tokens) = dated_passage();
        assert_eq!(
            group_tokens_into_words(&tokens, &passage),
            vec![0..1, 1..3, 3..4, 4..5, 5..11]
        );
    }

    #[test]
    fn word_grouping_handles_newlines_and_trailing_space() {
        let (passage, tokens) =
            tokens_from_pieces(&[("a", 1.0), ("\n\n", 1.0), ("b", 1.0), (" ", 1.0)]);
        assert_eq!(group_tokens_into_words(&tokens, &passage), vec![0..1, 1..4]);
    }

    #[test]
    fn token_removal_breaks_a_date_that_word_removal_keeps() {
        let by_token = degrade(DegradationPolicy::Salience, 0.5);
        assert_eq!(by_token.degraded_text.as_str(), "The Norm won06");
        assert!(!by_token.answer_tokens_survived);

        let by_word = degrade(DegradationPolicy::WordSalience, 0.25);
        assert_eq!(by_word.degraded_text.as_str(), "The 1066,");
        assert!(by_word.answer_tokens_survived);
    }

    #[test]
    fn word_removal_reaches_the_token_budget() {
        for policy in [
            DegradationPolicy::WordSalience,
            DegradationPolicy::WordMeanSalience,
            DegradationPolicy::WordRandom,
            DegradationPolicy::WordCommon,
            DegradationPolicy::WordShort,
        ] {
            for ratio in [0.1, 0.25] {
                let by_word = degrade(policy, ratio);
                let by_token = degrade(DegradationPolicy::Salience, ratio);
                assert!(by_word.surviving_token_count <= by_token.surviving_token_count);
                assert!(by_word.surviving_token_count > 0);
            }
        }
    }

    #[test]
    fn word_removal_never_removes_every_word() {
        let degraded = degrade(DegradationPolicy::WordSalience, 0.99);
        assert_eq!(degraded.degraded_text.as_str(), "1066,");
    }

    #[test]
    fn common_words_go_first_and_ties_go_shortest_first() {
        // Counts: the 3, in 2, won 1, Normans 0, 1066 0.
        let text = |ratio| degrade(DegradationPolicy::WordCommon, ratio).degraded_text;
        assert_eq!(text(0.1).as_str(), "Normans won in 1066,");
        assert_eq!(text(0.25).as_str(), "Normans 1066,");
        assert_eq!(text(0.5).as_str(), "Normans");
    }

    #[test]
    fn short_words_go_first() {
        // Removed in order: in, The, won, then 1066 without its comma.
        let text = |ratio| degrade(DegradationPolicy::WordShort, ratio).degraded_text;
        assert_eq!(text(0.1).as_str(), "The Normans won 1066,");
        assert_eq!(text(0.5).as_str(), "Normans");
    }

    #[test]
    fn word_counts_ignore_case_punctuation_and_repeated_passages() {
        let counts = WordCounts::from_passages(["The cat, the hat.", "the dog", "the dog"]);
        assert_eq!(counts.count("the"), 2);
        assert_eq!(counts.count("cat"), 1);
        assert_eq!(counts.count("dog"), 1);
        assert_eq!(counts.count("cow"), 0);
    }

    #[test]
    fn passage_reconstruction_marks_each_gap_once() {
        let (passage, tokens) = dated_passage();
        let removed: Vec<TokenIndex> = [1, 2, 4].map(TokenIndex::new).to_vec();
        let text = reconstruct_text_from_passage(&tokens, &removed, &passage, GapMode::Markers);
        assert_eq!(text.as_str(), "The _ won _ 1066,");
    }
}
