use std::fs;
use std::path::Path;

use crate::degradation::{PassageSalience, TokenSalience};
use crate::salience_error::SalienceError;
use crate::types::{PassageId, PassageText, SalienceScore, TokenIndex};

/// Result of tokenizer encoding: (token_ids, token_strings, char_offsets).
pub type EncodingResult = (Vec<u32>, Vec<String>, Vec<(usize, usize)>);

/// Abstraction over a causal language model for salience scoring.
///
/// This trait allows the salience scoring logic to be tested with
/// mock models that don't require a GPU.
pub trait CausalModel {
    /// Runs a forward pass on the given token IDs.
    /// Returns logits of shape (seq_len, vocab_size).
    fn forward(&mut self, token_ids: &[u32]) -> Result<Vec<Vec<f32>>, SalienceError>;

    /// Resets any internal state (e.g., KV cache) between passages.
    fn reset(&mut self);
}

/// Abstraction over a tokenizer.
pub trait TextTokenizer {
    /// Tokenizes text into token IDs, token strings, and character offsets.
    fn encode(
        &self,
        text: &str,
    ) -> Result<EncodingResult, SalienceError>;

    /// Decodes token IDs back to text.
    fn decode(&self, ids: &[u32], skip_special: bool) -> Result<String, SalienceError>;

    /// Returns the BOS token ID, if any.
    fn bos_token_id(&self) -> Option<u32>;

    /// Returns the EOS token ID, if any.
    fn eos_token_id(&self) -> Option<u32>;
}

/// Numerically stable log-softmax computation.
fn log_softmax(logits: &[f32]) -> Vec<f32> {
    let max = logits
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    let sum_exp: f32 = logits.iter().map(|&x| (x - max).exp()).sum();
    let log_sum_exp = max + sum_exp.ln();
    logits.iter().map(|&x| x - log_sum_exp).collect()
}

/// Computes per-token salience scores for a passage.
///
/// CRITICAL OFF-BY-ONE: In a causal model, logits at position i-1
/// predict token i. We extract log_softmax(logits[i-1])[token_id[i]]
/// as the log-probability of token i. Salience = -log_prob.
///
/// First content token gets SalienceScore::maximum() because it
/// has no conditioning context. BOS/EOS tokens are excluded.
pub fn compute_salience<M: CausalModel, T: TextTokenizer>(
    model: &mut M,
    tokenizer: &T,
    passage: &PassageText,
    passage_id: &PassageId,
) -> Result<Vec<TokenSalience>, SalienceError> {
    let (token_ids, token_strings, offsets) = tokenizer.encode(passage.as_str())?;

    let bos = tokenizer.bos_token_id();
    let eos = tokenizer.eos_token_id();

    // Determine content range (exclude BOS/EOS)
    let start = if bos.is_some() && token_ids.first() == bos.as_ref() {
        1
    } else {
        0
    };
    let end = if eos.is_some() && token_ids.last() == eos.as_ref() {
        token_ids.len() - 1
    } else {
        token_ids.len()
    };
    let content_range = start..end;

    // Forward pass on full sequence (including BOS if present)
    model.reset();
    let logits = model.forward(&token_ids)?;

    // Compute log-softmax for each position
    let log_probs: Vec<Vec<f32>> = logits.iter().map(|row| log_softmax(row)).collect();

    let mut result = Vec::with_capacity(content_range.len());

    for (content_idx, seq_idx) in content_range.enumerate() {
        let salience = if content_idx == 0 {
            // First content token: no context, assign maximum
            SalienceScore::maximum()
        } else {
            // CRITICAL: logits at position (seq_idx - 1) predict token at seq_idx
            let log_prob = log_probs[seq_idx - 1][token_ids[seq_idx] as usize];
            let neg_log_prob = -log_prob;
            SalienceScore::new(neg_log_prob).map_err(|_| SalienceError::LogitExtraction {
                passage_id: passage_id.clone(),
                token_index: TokenIndex::new(content_idx),
                message: format!("invalid salience value: {neg_log_prob}"),
            })?
        };

        result.push(TokenSalience {
            index: TokenIndex::new(content_idx),
            text: token_strings[seq_idx].clone(),
            token_id: token_ids[seq_idx],
            salience,
            char_start: offsets[seq_idx].0,
            char_end: offsets[seq_idx].1,
        });
    }

    Ok(result)
}

/// Quantization levels for model loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Quantization {
    Q4_0,
    Q8_0,
    F16,
    Bf16,
}

// --- Persistence ---

/// Saves salience results to a JSON file.
pub fn save_salience_results(
    results: &[PassageSalience],
    path: &Path,
) -> Result<(), SalienceError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| SalienceError::Io {
            path: parent.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    let json =
        serde_json::to_string_pretty(results).map_err(|e| SalienceError::Io {
            path: path.to_path_buf(),
            kind: std::io::ErrorKind::InvalidData,
            message: e.to_string(),
        })?;

    fs::write(path, json).map_err(|e| SalienceError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    Ok(())
}

/// Loads salience results from a JSON file.
pub fn load_salience_results(path: &Path) -> Result<Vec<PassageSalience>, SalienceError> {
    let content = fs::read_to_string(path).map_err(|e| SalienceError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    serde_json::from_str(&content).map_err(|e| SalienceError::Io {
        path: path.to_path_buf(),
        kind: std::io::ErrorKind::InvalidData,
        message: e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockModel {
        logits: Vec<Vec<f32>>,
    }

    impl CausalModel for MockModel {
        fn forward(&mut self, _token_ids: &[u32]) -> Result<Vec<Vec<f32>>, SalienceError> {
            Ok(self.logits.clone())
        }

        fn reset(&mut self) {}
    }

    struct MockTokenizer {
        tokens: Vec<(u32, String, (usize, usize))>,
        bos: Option<u32>,
        eos: Option<u32>,
    }

    impl TextTokenizer for MockTokenizer {
        fn encode(
            &self,
            _text: &str,
        ) -> Result<EncodingResult, SalienceError> {
            Ok((
                self.tokens.iter().map(|(id, _, _)| *id).collect(),
                self.tokens.iter().map(|(_, s, _)| s.clone()).collect(),
                self.tokens.iter().map(|(_, _, o)| *o).collect(),
            ))
        }

        fn decode(&self, _ids: &[u32], _skip_special: bool) -> Result<String, SalienceError> {
            Ok(String::new())
        }

        fn bos_token_id(&self) -> Option<u32> {
            self.bos
        }

        fn eos_token_id(&self) -> Option<u32> {
            self.eos
        }
    }

    #[test]
    fn salience_offbyone_verification() {
        // Token sequence: [A(0), B(1), C(2)] — no BOS/EOS
        //
        // Logits[0] = [0.0, 10.0, 0.0] -> strongly predicts token 1 (B)
        // Logits[1] = [10.0, 0.0, 0.0] -> does NOT predict token 2 (C)
        //
        // Expected salience:
        //   Token 0 (A): SalienceScore::maximum() (first token)
        //   Token 1 (B): LOW (logits[0] predicts it with high prob)
        //   Token 2 (C): HIGH (logits[1] does not predict it)
        //
        // If off-by-one is wrong (using logits[i] instead of logits[i-1]):
        //   Token 1 would use logits[1] which does NOT predict B -> HIGH (wrong!)
        //   Token 2 would be out of bounds or get wrong value

        let mut model = MockModel {
            logits: vec![
                vec![0.0, 10.0, 0.0], // position 0: predicts token 1
                vec![10.0, 0.0, 0.0], // position 1: does NOT predict token 2
            ],
        };

        let tokenizer = MockTokenizer {
            tokens: vec![
                (0, "A".to_string(), (0, 1)),
                (1, "B".to_string(), (1, 2)),
                (2, "C".to_string(), (2, 3)),
            ],
            bos: None,
            eos: None,
        };

        let passage = PassageText::new("ABC".to_string()).unwrap_or_else(|e| panic!("{e}"));
        let passage_id = PassageId::from_squad_id("offbyone_test");

        let result =
            compute_salience(&mut model, &tokenizer, &passage, &passage_id)
                .unwrap_or_else(|e| panic!("{e}"));

        assert_eq!(result.len(), 3);

        // Token 0: maximum salience (first token)
        assert_eq!(result[0].salience.as_f32(), f32::MAX);

        // Token 1 (B): LOW salience (logits[0] predicts it)
        // Token 2 (C): HIGH salience (logits[1] doesn't predict it)
        assert!(
            result[1].salience.as_f32() < result[2].salience.as_f32(),
            "Token B should have lower salience than token C. B={}, C={}",
            result[1].salience.as_f32(),
            result[2].salience.as_f32()
        );
    }

    #[test]
    fn salience_with_bos_eos() {
        // Sequence: [BOS(100), A(0), B(1), EOS(101)]
        // Content range: 1..3 (A and B only)
        //
        // Logits: 4 positions (for 4 tokens)
        // logits[0] (BOS position) = predicts A
        // logits[1] (A position) = predicts B
        // logits[2] (B position) = doesn't matter for our content

        let mut model = MockModel {
            logits: vec![
                vec![10.0, 0.0, 0.0], // pos 0 (BOS): predicts token 0 (A)
                vec![0.0, 10.0, 0.0], // pos 1 (A): predicts token 1 (B)
                vec![0.0, 0.0, 10.0], // pos 2 (B): irrelevant for salience
                vec![0.0, 0.0, 0.0],  // pos 3 (EOS): irrelevant
            ],
        };

        let tokenizer = MockTokenizer {
            tokens: vec![
                (100, "<bos>".to_string(), (0, 0)),
                (0, "A".to_string(), (0, 1)),
                (1, "B".to_string(), (1, 2)),
                (101, "<eos>".to_string(), (2, 2)),
            ],
            bos: Some(100),
            eos: Some(101),
        };

        let passage = PassageText::new("AB".to_string()).unwrap_or_else(|e| panic!("{e}"));
        let passage_id = PassageId::from_squad_id("bos_eos_test");

        let result =
            compute_salience(&mut model, &tokenizer, &passage, &passage_id)
                .unwrap_or_else(|e| panic!("{e}"));

        // Should only have 2 content tokens (A and B), no BOS/EOS
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].text, "A");
        assert_eq!(result[1].text, "B");

        // A is first content token -> maximum
        assert_eq!(result[0].salience.as_f32(), f32::MAX);

        // B: logits[1] (A's position) predicts token 1 (B) -> low salience
        assert!(result[1].salience.as_f32() < 1.0);
    }

    #[test]
    fn log_softmax_produces_valid_log_probs() {
        let logits = vec![1.0, 2.0, 3.0];
        let result = log_softmax(&logits);

        // All log probs should be <= 0
        for &lp in &result {
            assert!(lp <= 0.0);
        }

        // exp(log_probs) should sum to ~1.0
        let sum: f32 = result.iter().map(|&lp| lp.exp()).sum();
        assert!((sum - 1.0).abs() < 1e-5);

        // Highest logit should have highest (least negative) log prob
        assert!(result[2] > result[1]);
        assert!(result[1] > result[0]);
    }
}
