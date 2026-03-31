//! Ollama-based evaluation backend.
//!
//! Uses Ollama's HTTP API for answer generation, enabling evaluation
//! with any model Ollama supports (GLM, Qwen, Mistral, etc.) without
//! candle model loading.

use serde::{Deserialize, Serialize};

use crate::corpus::SquadTriple;
use crate::degradation::{DegradationPolicy, DegradedPassage};
use crate::evaluation::EvaluationResult;
use crate::evaluation_error::EvaluationError;

/// Prompt mode for evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptMode {
    #[default]
    Standard,
    InstructionOnly,
    Markers,
    /// Markers + tells model what kind of content was removed/preserved.
    Reconstruction,
}

/// Configuration for Ollama-based evaluation.
pub struct OllamaConfig {
    pub model: String,
    pub base_url: String,
    pub max_tokens: usize,
    pub temperature: f32,
    pub prompt_mode: PromptMode,
    /// Enable model thinking/reasoning before answering.
    pub think: bool,
}

impl OllamaConfig {
    pub fn new(model: String) -> Self {
        Self {
            model,
            base_url: "http://localhost:11434".to_owned(),
            max_tokens: 20,
            temperature: 0.0,
            prompt_mode: PromptMode::Standard,
            think: false,
        }
    }
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    stream: bool,
    think: bool,
    options: ChatOptions,
}

#[derive(Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Serialize)]
struct ChatOptions {
    temperature: f32,
    num_predict: usize,
}

#[derive(Deserialize)]
struct ChatResponse {
    message: ResponseMessage,
}

#[derive(Deserialize)]
struct ResponseMessage {
    content: String,
}

/// Generates an answer using Ollama's chat API.
fn generate_via_ollama(
    config: &OllamaConfig,
    context: &str,
    question: &str,
) -> Result<String, EvaluationError> {
    let prompt = match config.prompt_mode {
        PromptMode::Standard => format!(
            "Given the following context, answer the question with a short answer.\n\n\
             Context: {context}\n\n\
             Question: {question}\n\n\
             Answer:"
        ),
        PromptMode::InstructionOnly => format!(
            "The following context has been partially degraded. Some content may be \
             missing. Reconstruct what you can and answer the question with a short answer.\n\n\
             Context: {context}\n\n\
             Question: {question}\n\n\
             Answer:"
        ),
        PromptMode::Markers => format!(
            "The following context has been partially degraded. Underscores (_) mark \
             positions where content has been lost. Reconstruct what you can from the \
             surviving text and answer the question with a short answer.\n\n\
             Context: {context}\n\n\
             Question: {question}\n\n\
             Answer:"
        ),
        PromptMode::Reconstruction => format!(
            "The following text is a degraded memory trace. Underscores (_) mark positions \
             where content has been lost through decay. The decay process preferentially \
             removed predictable, low-information tokens (articles, prepositions, common \
             continuations). The surviving tokens are the high-information skeleton — proper \
             nouns, numbers, specific terms, and surprising words were preferentially preserved.\n\n\
             Reconstruct the full meaning from this skeleton, then answer the question with \
             a short answer.\n\n\
             Memory trace: {context}\n\n\
             Question: {question}\n\n\
             Answer:"
        ),
    };

    let request = ChatRequest {
        model: config.model.clone(),
        messages: vec![ChatMessage {
            role: "user".to_owned(),
            content: prompt,
        }],
        stream: false,
        think: config.think,
        options: ChatOptions {
            temperature: config.temperature,
            num_predict: if config.think { config.max_tokens + 2048 } else { config.max_tokens },
        },
    };

    let body = serde_json::to_string(&request).map_err(|e| EvaluationError::Generation {
        passage_id: crate::types::PassageId::from_squad_id("unknown"),
        message: format!("request serialization: {e}"),
    })?;

    let url = format!("{}/api/chat", config.base_url);

    let response = ureq::post(&url)
        .header("Content-Type", "application/json")
        .send(body.as_bytes())
        .map_err(|e| EvaluationError::Generation {
            passage_id: crate::types::PassageId::from_squad_id("unknown"),
            message: format!("ollama request failed: {e}"),
        })?;

    let resp_body = response
        .into_body()
        .read_to_string()
        .map_err(|e| EvaluationError::Generation {
            passage_id: crate::types::PassageId::from_squad_id("unknown"),
            message: format!("reading response: {e}"),
        })?;

    let chat_resp: ChatResponse =
        serde_json::from_str(&resp_body).map_err(|e| EvaluationError::Generation {
            passage_id: crate::types::PassageId::from_squad_id("unknown"),
            message: format!("response parse: {e}"),
        })?;

    Ok(chat_resp.message.content.trim().to_owned())
}

/// Evaluates a single degraded passage using Ollama.
pub fn evaluate_single_ollama(
    config: &OllamaConfig,
    degraded: &DegradedPassage,
    triple: &SquadTriple,
) -> Result<EvaluationResult, EvaluationError> {
    let predicted = generate_via_ollama(config, degraded.degraded_text.as_str(), &triple.question)?;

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

/// Evaluates a baseline (undegraded) passage using Ollama.
pub fn evaluate_baseline_ollama(
    config: &OllamaConfig,
    triple: &SquadTriple,
) -> Result<EvaluationResult, EvaluationError> {
    let predicted = generate_via_ollama(config, triple.passage.as_str(), &triple.question)?;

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
