//! Ollama-based evaluation backend.
//!
//! Uses Ollama's HTTP API for answer generation, enabling evaluation
//! with any model Ollama supports (GLM, Qwen, Mistral, etc.) without
//! candle model loading.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::evaluation::AnswerBackend;
use crate::evaluation_error::EvaluationError;
use crate::run_record::ModelRecord;
use crate::run_record_error::RunRecordError;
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

/// Describes the model the server will answer with: its manifest digest, the
/// server version, the quantization and the template.
///
/// # Errors
///
/// Returns [`RunRecordError::Server`] if the server cannot describe the model,
/// which also means the run could not have used it.
pub fn describe_ollama(config: &OllamaConfig) -> Result<ModelRecord, RunRecordError> {
    let base = config.base_url.trim_end_matches('/');
    let server_error = |path: &str, message: String| RunRecordError::Server {
        url: format!("{base}{path}"),
        message,
    };
    let read =
        |response: ureq::http::Response<ureq::Body>, path: &str| -> Result<Value, RunRecordError> {
            let body = response
                .into_body()
                .read_to_string()
                .map_err(|e| server_error(path, e.to_string()))?;
            serde_json::from_str(&body).map_err(|e| server_error(path, e.to_string()))
        };

    let show = ureq::post(&format!("{base}/api/show"))
        .header("Content-Type", "application/json")
        .send(json!({ "model": config.model }).to_string().as_bytes())
        .map_err(|e| server_error("/api/show", e.to_string()))
        .and_then(|response| read(response, "/api/show"))?;
    // The version and the digest help, but their absence is recorded as unknown
    // rather than stopping the run.
    let version = ureq::get(&format!("{base}/api/version"))
        .call()
        .ok()
        .and_then(|response| read(response, "/api/version").ok());
    let tags = ureq::get(&format!("{base}/api/tags"))
        .call()
        .ok()
        .and_then(|response| read(response, "/api/tags").ok());

    let field = |name: &str| show.get(name).cloned().unwrap_or(Value::Null);
    Ok(ModelRecord::Ollama {
        base_url: base.to_owned(),
        name: config.model.clone(),
        digest: tags
            .as_ref()
            .and_then(|tags| find_ollama_tag(tags, &config.model))
            .and_then(|tag| tag.get("digest"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        server_version: version
            .as_ref()
            .and_then(|v| v.get("version"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        details: field("details"),
        parameters: field("parameters"),
        template: field("template"),
        modified_at: field("modified_at"),
        general: ollama_general_info(&field("model_info")),
    })
}

/// The entry for `name` in an `/api/tags` listing. A name without a tag
/// means `:latest`, as Ollama resolves it.
#[must_use]
pub fn find_ollama_tag<'a>(tags: &'a Value, name: &str) -> Option<&'a Value> {
    let wanted = if name.contains(':') {
        name.to_owned()
    } else {
        format!("{name}:latest")
    };
    tags.get("models")?.as_array()?.iter().find(|model| {
        ["name", "model"]
            .iter()
            .any(|key| model.get(key).and_then(Value::as_str) == Some(wanted.as_str()))
    })
}

/// The `general.*` keys of a model's metadata: architecture, name, size label
/// and the like, without the large tokenizer tables.
#[must_use]
pub fn ollama_general_info(model_info: &Value) -> Value {
    model_info.as_object().map_or(Value::Null, |info| {
        Value::Object(
            info.iter()
                .filter(|(key, _)| key.starts_with("general."))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect::<Map<_, _>>(),
        )
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn tags() -> Value {
        json!({"models": [
            {"name": "glm-4.7-flash:latest", "model": "glm-4.7-flash:latest", "digest": "aaa"},
            {"name": "qwen3.5:9b", "model": "qwen3.5:9b", "digest": "bbb"}
        ]})
    }

    #[test]
    fn an_untagged_name_finds_the_latest_tag() {
        let tags = tags();
        let found = find_ollama_tag(&tags, "glm-4.7-flash").and_then(|t| t.get("digest"));
        assert_eq!(found, Some(&json!("aaa")));
    }

    #[test]
    fn a_tagged_name_must_match_exactly() {
        let tags = tags();
        assert_eq!(
            find_ollama_tag(&tags, "qwen3.5:9b").and_then(|t| t.get("digest")),
            Some(&json!("bbb"))
        );
        assert!(find_ollama_tag(&tags, "qwen3.5").is_none());
        assert!(find_ollama_tag(&json!({}), "qwen3.5:9b").is_none());
    }

    #[test]
    fn only_general_metadata_is_kept() {
        let info = json!({
            "general.architecture": "glm4",
            "general.file_type": 15,
            "tokenizer.ggml.tokens": ["a", "b"]
        });
        assert_eq!(
            ollama_general_info(&info),
            json!({"general.architecture": "glm4", "general.file_type": 15})
        );
        assert_eq!(ollama_general_info(&Value::Null), Value::Null);
    }
}
