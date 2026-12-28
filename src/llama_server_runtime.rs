//! llama.cpp `llama-server` backend for salience scoring and QA evaluation.
//!
//! `llama-server` does not return probabilities for prompt tokens, only for
//! tokens it generates. Salience is therefore measured by forcing: for each
//! position the passage prefix is submitted, a logit bias makes the server
//! emit the real next token, and the reported log-probability is that token's.
//! The server computes that value from the raw logits, before the bias is
//! applied, so it is the model's own surprisal. Consecutive prefixes share the
//! server's prompt cache, which keeps this to about one token of work per step.

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::degradation::{PassageSalience, TokenSalience};
use crate::evaluation::AnswerBackend;
use crate::evaluation_error::EvaluationError;
use crate::ollama_runtime::{PromptMode, build_prompt};
use crate::run_record::ModelRecord;
use crate::run_record_error::RunRecordError;
use crate::salience_error::SalienceError;
use crate::types::{PassageId, PassageText, SalienceScore, TokenIndex};

/// User turn that puts an instruction-tuned model in the position of writing
/// the passage. Scored as bare text, Gemma 4 assigns near-random
/// probabilities (about 9 nats per token against 2 for Llama 3.1).
pub const SCORING_INSTRUCTION: &str = "Write a paragraph from a Wikipedia article.";

/// Large enough to outrank every other token, so the target is always emitted.
const FORCING_BIAS: f32 = 1000.0;

/// Prefix on `--model` that selects this backend, followed by the server URL.
pub const MODEL_PREFIX: &str = "llama-server:";

/// Client for one `llama-server` instance.
pub struct LlamaServer {
    base_url: String,
    agent: ureq::Agent,
    pub max_tokens: usize,
    pub prompt_mode: PromptMode,
}

/// A token as cut from the source text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenPiece {
    pub id: u32,
    pub bytes: Vec<u8>,
}

#[derive(Deserialize)]
struct TokenizeResponse {
    tokens: Vec<RawPiece>,
}

#[derive(Deserialize)]
struct RawPiece {
    id: u32,
    piece: PieceContent,
}

/// The server sends a piece as text, or as bytes when it is not valid UTF-8.
#[derive(Deserialize)]
#[serde(untagged)]
enum PieceContent {
    Text(String),
    Bytes(Vec<u8>),
}

#[derive(Deserialize)]
struct TokenIdsResponse {
    tokens: Vec<u32>,
}

#[derive(Deserialize)]
struct TemplateResponse {
    prompt: String,
}

#[derive(Deserialize)]
struct CompletionResponse {
    completion_probabilities: Vec<TokenProbability>,
}

#[derive(Deserialize)]
struct TokenProbability {
    id: u32,
    logprob: f32,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatMessage {
    content: Option<String>,
}

impl LlamaServer {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            agent: ureq::Agent::new_with_defaults(),
            max_tokens: 20,
            prompt_mode: PromptMode::Standard,
        }
    }

    fn post<T: DeserializeOwned>(&self, path: &str, body: &Value) -> Result<T, String> {
        let response = self
            .agent
            .post(format!("{}{path}", self.base_url))
            .header("Content-Type", "application/json")
            .send(body.to_string().as_bytes())
            .map_err(|e| format!("{path} request failed: {e}"))?;
        parse_body(path, response)
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        let response = self
            .agent
            .get(format!("{}{path}", self.base_url))
            .call()
            .map_err(|e| format!("{path} request failed: {e}"))?;
        parse_body(path, response)
    }

    /// Splits text into tokens without adding special tokens.
    fn tokenize(&self, text: &str) -> Result<Vec<TokenPiece>, String> {
        let response: TokenizeResponse = self.post(
            "/tokenize",
            &json!({"content": text, "add_special": false, "with_pieces": true}),
        )?;
        Ok(response
            .tokens
            .into_iter()
            .map(|t| TokenPiece {
                id: t.id,
                bytes: match t.piece {
                    PieceContent::Text(s) => s.into_bytes(),
                    PieceContent::Bytes(b) => b,
                },
            })
            .collect())
    }

    /// Token IDs of the chat turn that precedes a scored passage.
    pub fn scoring_prefix(&self) -> Result<Vec<u32>, SalienceError> {
        let load = |message| SalienceError::TokenizerLoad { message };
        let template: TemplateResponse = self
            .post(
                "/apply-template",
                &json!({"messages": [{"role": "user", "content": SCORING_INSTRUCTION}]}),
            )
            .map_err(load)?;
        let response: TokenIdsResponse = self
            .post(
                "/tokenize",
                &json!({"content": template.prompt, "add_special": true, "parse_special": true}),
            )
            .map_err(load)?;
        Ok(response.tokens)
    }

    /// Log-probability the model gives `target` directly after `prefix`.
    fn forced_logprob(&self, prefix: &[u32], target: u32) -> Result<f32, String> {
        let response: CompletionResponse = self.post(
            "/completion",
            &json!({
                "prompt": prefix,
                "n_predict": 1,
                "n_probs": 1,
                "temperature": 0.0,
                "samplers": ["temperature"],
                "logit_bias": [[target, FORCING_BIAS]],
                "cache_prompt": true,
            }),
        )?;
        extract_forced_logprob(&response.completion_probabilities, target)
    }

    /// Scores every token of a passage by its surprisal, as if the model were
    /// writing it after `prefix`. The first token keeps the maximum score, as
    /// in the candle backend.
    pub fn score_passage(
        &self,
        prefix: &[u32],
        passage: &PassageText,
        passage_id: &PassageId,
    ) -> Result<PassageSalience, SalienceError> {
        let failed = |message| SalienceError::ForwardPass {
            passage_id: passage_id.clone(),
            message,
        };
        let pieces = self.tokenize(passage.as_str()).map_err(failed)?;
        let spans = piece_spans(&pieces, passage.as_str()).map_err(failed)?;

        let mut sequence = prefix.to_vec();
        let mut tokens = Vec::with_capacity(pieces.len());
        for (i, (piece, (start, end))) in pieces.iter().zip(spans).enumerate() {
            let salience = if i == 0 {
                SalienceScore::maximum()
            } else {
                let logprob = self.forced_logprob(&sequence, piece.id).map_err(failed)?;
                SalienceScore::new((-logprob).max(0.0)).map_err(|e| {
                    SalienceError::LogitExtraction {
                        passage_id: passage_id.clone(),
                        token_index: TokenIndex::new(i),
                        message: e.to_string(),
                    }
                })?
            };
            tokens.push(TokenSalience {
                index: TokenIndex::new(i),
                text: String::from_utf8_lossy(&piece.bytes).into_owned(),
                token_id: piece.id,
                salience,
                char_start: start,
                char_end: end,
            });
            sequence.push(piece.id);
        }

        Ok(PassageSalience {
            id: passage_id.clone(),
            tokens,
        })
    }

    /// Describes the loaded model and the server settings that can change
    /// outputs, so results can be traced to an exact build.
    ///
    /// # Errors
    ///
    /// Returns [`RunRecordError::Server`] if the server does not answer `/props`.
    pub fn describe(&self) -> Result<ModelRecord, RunRecordError> {
        let props = self
            .get("/props")
            .map_err(|message| RunRecordError::Server {
                url: format!("{}/props", self.base_url),
                message,
            })?;
        let field = |name: &str| props.get(name).cloned().unwrap_or(Value::Null);
        Ok(ModelRecord::LlamaServer {
            base_url: self.base_url.clone(),
            model_path: field("model_path"),
            model_alias: field("model_alias"),
            quantization: field("model_ftype"),
            build: field("build_info"),
            generation_settings: field("default_generation_settings"),
            total_slots: field("total_slots"),
            chat_template: field("chat_template"),
            lora_adapters: self.get("/lora-adapters").unwrap_or(Value::Null),
        })
    }
}

impl AnswerBackend for LlamaServer {
    fn answer(
        &self,
        context: &str,
        question: &str,
        passage_id: &PassageId,
    ) -> Result<String, EvaluationError> {
        let failed = |message| EvaluationError::Generation {
            passage_id: passage_id.clone(),
            message,
        };
        let response: ChatResponse = self
            .post(
                "/v1/chat/completions",
                &json!({
                    "messages": [{
                        "role": "user",
                        "content": build_prompt(self.prompt_mode, context, question),
                    }],
                    "max_tokens": self.max_tokens,
                    "temperature": 0.0,
                }),
            )
            .map_err(failed)?;
        response
            .choices
            .into_iter()
            .next()
            .and_then(|c| c.message.content)
            .map(|content| content.trim().to_owned())
            .ok_or_else(|| failed("response had no answer".to_owned()))
    }
}

fn parse_body<T: DeserializeOwned>(
    path: &str,
    response: ureq::http::Response<ureq::Body>,
) -> Result<T, String> {
    let body = response
        .into_body()
        .read_to_string()
        .map_err(|e| format!("{path} read failed: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("{path} parse failed: {e}"))
}

/// Takes the log-probability of the forced token, checking it was emitted.
fn extract_forced_logprob(probabilities: &[TokenProbability], target: u32) -> Result<f32, String> {
    match probabilities.first() {
        Some(p) if p.id == target => Ok(p.logprob),
        Some(p) => Err(format!("forced token {target} but server emitted {}", p.id)),
        None => Err("server returned no token probabilities".to_owned()),
    }
}

/// Byte span of each piece in `text`. Fails if the pieces do not spell it out.
fn piece_spans(pieces: &[TokenPiece], text: &str) -> Result<Vec<(usize, usize)>, String> {
    let mut position = 0;
    let mut spans = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let end = position + piece.bytes.len();
        if text.as_bytes().get(position..end) != Some(piece.bytes.as_slice()) {
            return Err(format!(
                "token {} does not match the text at byte {position}",
                piece.id
            ));
        }
        spans.push((position, end));
        position = end;
    }
    if position == text.len() {
        Ok(spans)
    } else {
        Err(format!("tokens cover {position} of {} bytes", text.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(id: u32, bytes: &[u8]) -> TokenPiece {
        TokenPiece {
            id,
            bytes: bytes.to_vec(),
        }
    }

    #[test]
    fn spans_cover_text_including_split_characters() {
        // "é" is two bytes and may be split across two tokens.
        let pieces = [
            piece(1, b"caf"),
            piece(2, &[0xc3]),
            piece(3, &[0xa9]),
            piece(4, b" x"),
        ];
        assert_eq!(
            piece_spans(&pieces, "café x"),
            Ok(vec![(0, 3), (3, 4), (4, 5), (5, 7)])
        );
    }

    #[test]
    fn spans_reject_mismatched_or_incomplete_pieces() {
        assert!(piece_spans(&[piece(1, b"dog")], "cat").is_err());
        assert!(piece_spans(&[piece(1, b"ca")], "cat").is_err());
        assert!(piece_spans(&[piece(1, b"cats")], "cat").is_err());
    }

    #[test]
    fn forced_logprob_requires_the_target_token() {
        let probabilities = [TokenProbability {
            id: 7,
            logprob: -2.5,
        }];
        assert_eq!(extract_forced_logprob(&probabilities, 7), Ok(-2.5));
        assert!(extract_forced_logprob(&probabilities, 8).is_err());
        assert!(extract_forced_logprob(&[], 7).is_err());
    }

    #[test]
    fn tokenize_response_accepts_text_and_byte_pieces() {
        let parsed: Result<TokenizeResponse, _> =
            serde_json::from_str(r#"{"tokens":[{"id":1,"piece":"a"},{"id":2,"piece":[195]}]}"#);
        assert!(parsed.is_ok_and(|r| r.tokens.len() == 2));
    }
}
