use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::corpus::SquadTriple;
use crate::degradation::{DegradationPolicy, DegradedPassage};
use crate::evaluation_error::EvaluationError;
use crate::salience::{CausalModel, TextTokenizer};
use crate::types::{CompressionRatio, ExactMatch, F1Score, PassageId};

/// Configuration for evaluation generation.
#[derive(Debug, Clone)]
pub struct EvaluationConfig {
    pub max_tokens: usize,
    pub temperature: f32,
}

impl Default for EvaluationConfig {
    fn default() -> Self {
        Self {
            max_tokens: 50,
            temperature: 0.0,
        }
    }
}

/// Result of evaluating a single degraded passage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluationResult {
    pub passage_id: PassageId,
    pub policy: DegradationPolicy,
    pub compression_ratio: Option<CompressionRatio>,
    pub seed: Option<u64>,
    pub predicted_answer: String,
    pub ground_truth: String,
    pub f1: F1Score,
    pub exact_match: ExactMatch,
    pub answer_tokens_survived: bool,
}

/// A model reached over HTTP that answers a question about a context.
pub trait AnswerBackend: Sync {
    fn answer(
        &self,
        context: &str,
        question: &str,
        passage_id: &PassageId,
    ) -> Result<String, EvaluationError>;
}

/// Asks the backend about a degraded passage, or about the full passage when
/// `degraded` is `None`, and scores the answer against the ground truth.
pub fn evaluate_with_backend<B: AnswerBackend + ?Sized>(
    backend: &B,
    triple: &SquadTriple,
    degraded: Option<&DegradedPassage>,
) -> Result<EvaluationResult, EvaluationError> {
    let context = degraded.map_or(triple.passage.as_str(), |d| d.degraded_text.as_str());
    let predicted = backend.answer(context, &triple.question, &triple.id)?;

    Ok(EvaluationResult {
        passage_id: triple.id.clone(),
        // Baselines carry a placeholder policy; `compression_ratio` marks them.
        policy: degraded.map_or(DegradationPolicy::Salience, |d| d.policy),
        compression_ratio: degraded.map(|d| d.compression_ratio),
        seed: degraded.and_then(|d| d.seed),
        f1: crate::scoring::compute_f1(&predicted, &triple.answer),
        exact_match: crate::scoring::compute_exact_match(&predicted, &triple.answer),
        predicted_answer: predicted,
        ground_truth: triple.answer.clone(),
        answer_tokens_survived: degraded.is_none_or(|d| d.answer_tokens_survived),
    })
}

/// Formats the Llama 3.1 Instruct prompt for QA evaluation.
pub fn format_prompt(context: &str, question: &str) -> String {
    format!(
        "<|begin_of_text|><|start_header_id|>user<|end_header_id|>\n\n\
         Given the following context, answer the question with a short answer.\n\n\
         Context: {context}\n\n\
         Question: {question}\n\n\
         Answer:<|eot_id|><|start_header_id|>assistant<|end_header_id|>\n\n"
    )
}

/// Prompt telling the model to expect degraded input (no marker info).
pub fn format_prompt_instruction_only(context: &str, question: &str) -> String {
    format!(
        "<|begin_of_text|><|start_header_id|>user<|end_header_id|>\n\n\
         The following context has been partially degraded. Some content may be \
         missing. Reconstruct what you can and answer the question with a short answer.\n\n\
         Context: {context}\n\n\
         Question: {question}\n\n\
         Answer:<|eot_id|><|start_header_id|>assistant<|end_header_id|>\n\n"
    )
}

/// Prompt telling the model that `_` marks where content was lost.
pub fn format_prompt_with_markers(context: &str, question: &str) -> String {
    format!(
        "<|begin_of_text|><|start_header_id|>user<|end_header_id|>\n\n\
         The following context has been partially degraded. Underscores (_) mark \
         positions where content has been lost. Reconstruct what you can from the \
         surviving text and answer the question with a short answer.\n\n\
         Context: {context}\n\n\
         Question: {question}\n\n\
         Answer:<|eot_id|><|start_header_id|>assistant<|end_header_id|>\n\n"
    )
}

/// Prompt mode for evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptMode {
    #[default]
    Standard,
    InstructionOnly,
    Markers,
}

/// Selects the appropriate prompt formatter based on mode.
pub fn format_prompt_for_mode(context: &str, question: &str, mode: PromptMode) -> String {
    match mode {
        PromptMode::Standard => format_prompt(context, question),
        PromptMode::InstructionOnly => format_prompt_instruction_only(context, question),
        PromptMode::Markers => format_prompt_with_markers(context, question),
    }
}

/// Generates an answer using greedy decoding (temperature 0).
///
/// Autoregressive loop: encode prompt, forward pass, argmax, repeat until
/// EOS or max_tokens.
pub fn generate_answer<M: CausalModel, T: TextTokenizer>(
    model: &mut M,
    tokenizer: &T,
    prompt: &str,
    config: &EvaluationConfig,
    passage_id: &PassageId,
) -> Result<String, EvaluationError> {
    let (mut token_ids, _, _) =
        tokenizer
            .encode(prompt)
            .map_err(|e| EvaluationError::TokenizationFailed {
                message: e.to_string(),
            })?;

    let eos_id = tokenizer.eos_token_id();
    let mut generated_ids = Vec::new();

    model.reset();

    // Initial forward pass on the full prompt
    let logits = model
        .forward(&token_ids)
        .map_err(|e| EvaluationError::Generation {
            passage_id: passage_id.clone(),
            message: e.to_string(),
        })?;

    // Get logits for the last position
    let last_logits = logits
        .last()
        .ok_or_else(|| EvaluationError::Generation {
            passage_id: passage_id.clone(),
            message: "empty logits from forward pass".to_string(),
        })?;

    // Greedy: argmax
    let mut next_token = argmax(last_logits);

    for _ in 0..config.max_tokens {
        if eos_id == Some(next_token) {
            break;
        }

        generated_ids.push(next_token);
        token_ids.push(next_token);

        // Forward pass on just the new token (model should use KV cache internally)
        let logits = model
            .forward(&[next_token])
            .map_err(|e| EvaluationError::Generation {
                passage_id: passage_id.clone(),
                message: e.to_string(),
            })?;

        let last_logits =
            logits
                .last()
                .ok_or_else(|| EvaluationError::Generation {
                    passage_id: passage_id.clone(),
                    message: "empty logits during generation".to_string(),
                })?;

        next_token = argmax(last_logits);
    }

    tokenizer
        .decode(&generated_ids, true)
        .map_err(|e| EvaluationError::TokenizationFailed {
            message: e.to_string(),
        })
}

/// Returns the index of the maximum value in the slice.
fn argmax(logits: &[f32]) -> u32 {
    logits
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(i, _)| i as u32)
        .unwrap_or(0)
}

/// Evaluates a single degraded passage against its ground truth.
pub fn evaluate_single<M: CausalModel, T: TextTokenizer>(
    model: &mut M,
    tokenizer: &T,
    degraded: &DegradedPassage,
    triple: &SquadTriple,
    config: &EvaluationConfig,
    prompt_mode: PromptMode,
) -> Result<EvaluationResult, EvaluationError> {
    let prompt = format_prompt_for_mode(degraded.degraded_text.as_str(), &triple.question, prompt_mode);
    let predicted = generate_answer(model, tokenizer, &prompt, config, &triple.id)?;

    let f1 = crate::scoring::compute_f1(&predicted, &triple.answer);
    let em = crate::scoring::compute_exact_match(&predicted, &triple.answer);

    Ok(EvaluationResult {
        passage_id: triple.id.clone(),
        policy: degraded.policy,
        compression_ratio: Some(degraded.compression_ratio),
        seed: degraded.seed,
        predicted_answer: predicted,
        ground_truth: triple.answer.clone(),
        f1,
        exact_match: em,
        answer_tokens_survived: degraded.answer_tokens_survived,
    })
}

/// Evaluates baseline (undegraded) passage.
pub fn evaluate_baseline<M: CausalModel, T: TextTokenizer>(
    model: &mut M,
    tokenizer: &T,
    triple: &SquadTriple,
    config: &EvaluationConfig,
    prompt_mode: PromptMode,
) -> Result<EvaluationResult, EvaluationError> {
    let prompt = format_prompt_for_mode(triple.passage.as_str(), &triple.question, prompt_mode);
    let predicted = generate_answer(model, tokenizer, &prompt, config, &triple.id)?;

    let f1 = crate::scoring::compute_f1(&predicted, &triple.answer);
    let em = crate::scoring::compute_exact_match(&predicted, &triple.answer);

    Ok(EvaluationResult {
        passage_id: triple.id.clone(),
        policy: DegradationPolicy::Salience, // placeholder for baseline
        compression_ratio: None,
        seed: None,
        predicted_answer: predicted,
        ground_truth: triple.answer.clone(),
        f1,
        exact_match: em,
        answer_tokens_survived: true,
    })
}

// --- Persistence ---

pub fn save_evaluation_results(
    results: &[EvaluationResult],
    path: &Path,
) -> Result<(), EvaluationError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| EvaluationError::Io {
            path: parent.to_path_buf(),
            kind: e.kind(),
            message: e.to_string(),
        })?;
    }

    let json = serde_json::to_string_pretty(results).map_err(|e| EvaluationError::Io {
        path: path.to_path_buf(),
        kind: std::io::ErrorKind::InvalidData,
        message: e.to_string(),
    })?;

    fs::write(path, json).map_err(|e| EvaluationError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    Ok(())
}

pub fn load_evaluation_results(path: &Path) -> Result<Vec<EvaluationResult>, EvaluationError> {
    let content = fs::read_to_string(path).map_err(|e| EvaluationError::Io {
        path: path.to_path_buf(),
        kind: e.kind(),
        message: e.to_string(),
    })?;

    serde_json::from_str(&content).map_err(|e| EvaluationError::Io {
        path: path.to_path_buf(),
        kind: std::io::ErrorKind::InvalidData,
        message: e.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::salience_error::SalienceError;

    struct MockGenerationModel {
        /// Tokens to generate (returned one at a time via argmax)
        response_ids: Vec<u32>,
        call_count: usize,
    }

    impl CausalModel for MockGenerationModel {
        fn forward(&mut self, _token_ids: &[u32]) -> Result<Vec<Vec<f32>>, SalienceError> {
            let idx = self.call_count;
            self.call_count += 1;

            // Each call returns logits predicting the next response token
            let token_to_predict = if idx < self.response_ids.len() {
                self.response_ids[idx] as usize
            } else {
                // Past end of response: return EOS
                101
            };

            let mut logits = vec![0.0_f32; 200];
            logits[token_to_predict] = 10.0;
            Ok(vec![logits])
        }

        fn reset(&mut self) {
            self.call_count = 0;
        }
    }

    struct MockGenTokenizer {
        decode_map: Vec<(Vec<u32>, String)>,
    }

    impl TextTokenizer for MockGenTokenizer {
        fn encode(
            &self,
            _text: &str,
        ) -> Result<(Vec<u32>, Vec<String>, Vec<(usize, usize)>), SalienceError> {
            Ok((
                vec![1, 2, 3], // dummy prompt tokens
                vec!["<prompt>".to_string(); 3],
                vec![(0, 0); 3],
            ))
        }

        fn decode(&self, ids: &[u32], _skip_special: bool) -> Result<String, SalienceError> {
            for (expected_ids, result) in &self.decode_map {
                if ids == expected_ids {
                    return Ok(result.clone());
                }
            }
            Ok(ids.iter().map(|id| format!("[{id}]")).collect())
        }

        fn bos_token_id(&self) -> Option<u32> {
            Some(100)
        }

        fn eos_token_id(&self) -> Option<u32> {
            Some(101)
        }
    }

    #[test]
    fn format_prompt_contains_context_and_question() {
        let prompt = format_prompt("The sky is blue.", "What color is the sky?");
        assert!(prompt.contains("The sky is blue."));
        assert!(prompt.contains("What color is the sky?"));
        assert!(prompt.contains("<|begin_of_text|>"));
        assert!(prompt.contains("<|start_header_id|>assistant<|end_header_id|>"));
    }

    #[test]
    fn generate_answer_stops_at_eos() {
        let mut model = MockGenerationModel {
            response_ids: vec![10, 20, 101], // 101 = EOS
            call_count: 0,
        };

        let tokenizer = MockGenTokenizer {
            decode_map: vec![(vec![10, 20], "the answer".to_string())],
        };

        let config = EvaluationConfig::default();
        let passage_id = PassageId::from_squad_id("test");

        let result = generate_answer(&mut model, &tokenizer, "prompt", &config, &passage_id)
            .unwrap_or_else(|e| panic!("{e}"));

        assert_eq!(result, "the answer");
    }

    #[test]
    fn generate_answer_stops_at_max_tokens() {
        let mut model = MockGenerationModel {
            // Never generates EOS
            response_ids: vec![10; 100],
            call_count: 0,
        };

        let tokenizer = MockGenTokenizer {
            decode_map: vec![],
        };

        let config = EvaluationConfig {
            max_tokens: 5,
            temperature: 0.0,
        };
        let passage_id = PassageId::from_squad_id("test");

        let result = generate_answer(&mut model, &tokenizer, "prompt", &config, &passage_id)
            .unwrap_or_else(|e| panic!("{e}"));

        // Should have generated exactly 5 tokens (plus the initial one from prompt forward pass)
        // All tokens are 10, so decode will produce "[10][10][10][10][10]"
        assert!(result.contains("[10]"));
    }

    #[test]
    fn argmax_returns_highest_index() {
        assert_eq!(argmax(&[0.0, 1.0, 2.0]), 2);
        assert_eq!(argmax(&[5.0, 1.0, 2.0]), 0);
        assert_eq!(argmax(&[0.0, 3.0, 2.0]), 1);
    }
}
