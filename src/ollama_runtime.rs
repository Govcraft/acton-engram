//! Ollama-based evaluation backend.
//!
//! Uses Ollama's HTTP API for answer generation, enabling evaluation
//! with any model Ollama supports (GLM, Qwen, Mistral, etc.) without
//! candle model loading.

use serde::{Deserialize, Serialize};

use crate::evaluation::AnswerBackend;
use crate::evaluation_error::EvaluationError;
use crate::types::PassageId;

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

/// Builds the QA prompt. Every HTTP backend uses this, so runs are comparable.
pub fn build_prompt(mode: PromptMode, context: &str, question: &str) -> String {
    match mode {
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
    }
}

/// Generates an answer using Ollama's chat API.
fn generate_via_ollama(
    config: &OllamaConfig,
    context: &str,
    question: &str,
) -> Result<String, EvaluationError> {
    let prompt = build_prompt(config.prompt_mode, context, question);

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
            num_predict: if config.think {
                config.max_tokens + 2048
            } else {
                config.max_tokens
            },
        },
    };

    let body = serde_json::to_string(&request).map_err(|e| EvaluationError::Generation {
        passage_id: PassageId::from_squad_id("unknown"),
        message: format!("request serialization: {e}"),
    })?;

    let url = format!("{}/api/chat", config.base_url);

    let response = ureq::post(&url)
        .header("Content-Type", "application/json")
        .send(body.as_bytes())
        .map_err(|e| EvaluationError::Generation {
            passage_id: PassageId::from_squad_id("unknown"),
            message: format!("ollama request failed: {e}"),
        })?;

    let resp_body =
        response
            .into_body()
            .read_to_string()
            .map_err(|e| EvaluationError::Generation {
                passage_id: PassageId::from_squad_id("unknown"),
                message: format!("reading response: {e}"),
            })?;

    let chat_resp: ChatResponse =
        serde_json::from_str(&resp_body).map_err(|e| EvaluationError::Generation {
            passage_id: PassageId::from_squad_id("unknown"),
            message: format!("response parse: {e}"),
        })?;

    Ok(chat_resp.message.content.trim().to_owned())
}

impl AnswerBackend for OllamaConfig {
    fn answer(
        &self,
        context: &str,
        question: &str,
        _passage_id: &PassageId,
    ) -> Result<String, EvaluationError> {
        generate_via_ollama(self, context, question)
    }
}
