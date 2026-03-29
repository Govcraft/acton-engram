//! Candle-based implementations of [`CausalModel`] and [`TextTokenizer`]
//! for running Llama 3.1 on GPU (or CPU).

use std::collections::HashMap;
use std::path::PathBuf;

use candle_core::{DType, Device, IndexOp, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::llama::{Cache, Llama, LlamaConfig};
use hf_hub::api::sync::Api;
use tokenizers::Tokenizer;

use crate::salience::{CausalModel, EncodingResult, Quantization, TextTokenizer};
use crate::salience_error::SalienceError;

/// Wraps a candle Llama model to implement [`CausalModel`].
///
/// Returns logits at **all input positions** (not just last), which
/// is required for salience scoring. The standard candle Llama `forward`
/// only returns last-position logits, so we replicate the forward pass
/// with a modified final step.
pub struct CandleLlama {
    model: Llama,
    config: candle_transformers::models::llama::Config,
    device: Device,
    dtype: DType,
    cache: Cache,
    /// Tracks the current KV-cache position for autoregressive generation.
    index_pos: usize,
    /// When true, return logits at all positions (for salience scoring).
    /// When false, return logits at the last position only (for generation).
    all_positions: bool,
}

impl CandleLlama {
    /// Loads a Llama model from HuggingFace Hub.
    pub fn load(
        model_id: &str,
        quantization: Quantization,
        device: Device,
        all_positions: bool,
    ) -> Result<Self, SalienceError> {
        let dtype = match quantization {
            Quantization::F16 => DType::F16,
            Quantization::Bf16 => DType::BF16,
            // Q4_0 and Q8_0 not natively supported by candle safetensors loading;
            // use F16 as default inference dtype and let the weights determine precision
            Quantization::Q4_0 | Quantization::Q8_0 => DType::BF16,
        };

        let api = Api::new().map_err(|e| SalienceError::ModelLoad {
            model_id: model_id.to_owned(),
            message: format!("failed to create HF API client: {e}"),
        })?;

        let repo = api.model(model_id.to_owned());

        // Load config
        let config_path = repo.get("config.json").map_err(|e| SalienceError::ModelLoad {
            model_id: model_id.to_owned(),
            message: format!("failed to download config.json: {e}"),
        })?;

        let config_str =
            std::fs::read_to_string(&config_path).map_err(|e| SalienceError::ModelLoad {
                model_id: model_id.to_owned(),
                message: format!("failed to read config.json: {e}"),
            })?;

        let llama_config: LlamaConfig =
            serde_json::from_str(&config_str).map_err(|e| SalienceError::ModelLoad {
                model_id: model_id.to_owned(),
                message: format!("failed to parse config.json: {e}"),
            })?;

        let config = llama_config.into_config(false); // no flash-attn

        // Discover and download weight files
        let weight_paths = discover_weight_files(&repo, model_id)?;

        // Load weights (safe path: read into HashMap<String, Tensor>)
        let tensors = load_safetensors_to_hashmap(&weight_paths, dtype, &device, model_id)?;
        let vb = VarBuilder::from_backend(Box::new(tensors), dtype, device.clone());

        let model = Llama::load(vb, &config).map_err(|e| SalienceError::ModelLoad {
            model_id: model_id.to_owned(),
            message: format!("failed to build model: {e}"),
        })?;

        let cache = Cache::new(true, dtype, &config, &device).map_err(|e| {
            SalienceError::ModelLoad {
                model_id: model_id.to_owned(),
                message: format!("failed to create KV cache: {e}"),
            }
        })?;

        Ok(Self {
            model,
            config,
            device,
            dtype,
            cache,
            index_pos: 0,
            all_positions,
        })
    }

    // Note: candle's Llama `forward` returns only last-position logits.
    // For salience scoring (all_positions=true), we feed tokens one at a time
    // with KV cache, collecting each position's logits. This is O(n) forward
    // passes, each O(1) new compute thanks to KV cache. For SQuAD passages
    // (100-300 tokens), this is fast enough.
}

impl CausalModel for CandleLlama {
    fn forward(&mut self, token_ids: &[u32]) -> Result<Vec<Vec<f32>>, SalienceError> {
        let input = Tensor::new(token_ids, &self.device)
            .and_then(|t| t.unsqueeze(0)) // [1, seq_len]
            .map_err(|e| SalienceError::ForwardPass {
                passage_id: crate::types::PassageId::from_squad_id("unknown"),
                message: format!("tensor creation: {e}"),
            })?;

        let seq_len = token_ids.len();

        if self.all_positions {
            // Salience mode: feed tokens one at a time, collect all logits
            let mut all_logits = Vec::with_capacity(seq_len);

            for pos in 0..seq_len {
                let token_slice = input
                    .i((.., pos..pos + 1))
                    .map_err(|e| SalienceError::ForwardPass {
                        passage_id: crate::types::PassageId::from_squad_id("unknown"),
                        message: format!("slicing at pos {pos}: {e}"),
                    })?;

                let logits = self
                    .model
                    .forward(&token_slice, self.index_pos, &mut self.cache)
                    .map_err(|e| SalienceError::ForwardPass {
                        passage_id: crate::types::PassageId::from_squad_id("unknown"),
                        message: format!("forward at pos {pos}: {e}"),
                    })?;

                self.index_pos += 1;

                let logits_vec: Vec<f32> = logits
                    .squeeze(0)
                    .map_err(|e| SalienceError::ForwardPass {
                        passage_id: crate::types::PassageId::from_squad_id("unknown"),
                        message: format!("squeeze at pos {pos}: {e}"),
                    })?
                    .to_vec1()
                    .map_err(|e| SalienceError::ForwardPass {
                        passage_id: crate::types::PassageId::from_squad_id("unknown"),
                        message: format!("to_vec1 at pos {pos}: {e}"),
                    })?;

                all_logits.push(logits_vec);
            }

            Ok(all_logits)
        } else {
            // Generation mode: process full input, return last-position logits
            let logits = self
                .model
                .forward(&input, self.index_pos, &mut self.cache)
                .map_err(|e| SalienceError::ForwardPass {
                    passage_id: crate::types::PassageId::from_squad_id("unknown"),
                    message: format!("forward pass: {e}"),
                })?;

            self.index_pos += seq_len;

            let logits_vec: Vec<f32> = logits
                .squeeze(0)
                .map_err(|e| SalienceError::ForwardPass {
                    passage_id: crate::types::PassageId::from_squad_id("unknown"),
                    message: format!("squeeze: {e}"),
                })?
                .to_vec1()
                .map_err(|e| SalienceError::ForwardPass {
                    passage_id: crate::types::PassageId::from_squad_id("unknown"),
                    message: format!("to_vec1: {e}"),
                })?;

            Ok(vec![logits_vec])
        }
    }

    fn reset(&mut self) {
        self.index_pos = 0;
        // Recreate cache to clear KV state
        if let Ok(cache) = Cache::new(true, self.dtype, &self.config, &self.device) {
            self.cache = cache;
        }
    }
}

/// Wraps HuggingFace tokenizers crate to implement [`TextTokenizer`].
pub struct HfTokenizer {
    inner: Tokenizer,
    bos_id: Option<u32>,
    eos_id: Option<u32>,
}

impl HfTokenizer {
    /// Loads tokenizer from a HuggingFace model repository.
    pub fn load(model_id: &str) -> Result<Self, SalienceError> {
        let api = Api::new().map_err(|e| SalienceError::TokenizerLoad {
            message: format!("failed to create HF API client: {e}"),
        })?;

        let repo = api.model(model_id.to_owned());
        let tokenizer_path =
            repo.get("tokenizer.json")
                .map_err(|e| SalienceError::TokenizerLoad {
                    message: format!("failed to download tokenizer.json: {e}"),
                })?;

        let tokenizer = Tokenizer::from_file(&tokenizer_path).map_err(|e| {
            SalienceError::TokenizerLoad {
                message: format!("failed to load tokenizer: {e}"),
            }
        })?;

        // Detect BOS/EOS from tokenizer's added_tokens
        let bos_id = tokenizer
            .get_added_vocabulary()
            .get_vocab()
            .get("<|begin_of_text|>")
            .copied();
        let eos_id = tokenizer
            .get_added_vocabulary()
            .get_vocab()
            .get("<|eot_id|>")
            .copied();

        Ok(Self {
            inner: tokenizer,
            bos_id,
            eos_id,
        })
    }

    /// Creates from an already-loaded tokenizer with explicit BOS/EOS IDs.
    pub fn from_tokenizer(tokenizer: Tokenizer, bos_id: Option<u32>, eos_id: Option<u32>) -> Self {
        Self {
            inner: tokenizer,
            bos_id,
            eos_id,
        }
    }
}

impl TextTokenizer for HfTokenizer {
    fn encode(&self, text: &str) -> Result<EncodingResult, SalienceError> {
        let encoding = self
            .inner
            .encode(text, false)
            .map_err(|e| SalienceError::TokenizerLoad {
                message: format!("encoding failed: {e}"),
            })?;

        let ids = encoding.get_ids().to_vec();
        let tokens = encoding.get_tokens().to_vec();
        let offsets = encoding.get_offsets().to_vec();

        Ok((ids, tokens, offsets))
    }

    fn decode(&self, ids: &[u32], skip_special: bool) -> Result<String, SalienceError> {
        self.inner
            .decode(ids, skip_special)
            .map_err(|e| SalienceError::TokenizerLoad {
                message: format!("decoding failed: {e}"),
            })
    }

    fn bos_token_id(&self) -> Option<u32> {
        self.bos_id
    }

    fn eos_token_id(&self) -> Option<u32> {
        self.eos_id
    }
}

/// Loads safetensors files into a `HashMap<String, Tensor>` (safe, no mmap).
///
/// Loads one shard at a time: reads bytes, deserializes, copies tensors to
/// device, then drops the raw bytes before loading the next shard. Peak host
/// RAM is one shard (~4 GB for a 4-shard 8B model) plus the accumulated
/// device tensors.
fn load_safetensors_to_hashmap(
    paths: &[PathBuf],
    dtype: DType,
    device: &Device,
    model_id: &str,
) -> Result<HashMap<String, Tensor>, SalienceError> {
    let mut tensors = HashMap::new();

    for (shard_idx, path) in paths.iter().enumerate() {
        tracing::info!(
            "Loading shard {}/{}: {}",
            shard_idx + 1,
            paths.len(),
            path.display()
        );

        // Scope ensures `data` and `st` are dropped before next shard
        let shard_tensors = {
            let data = std::fs::read(path).map_err(|e| SalienceError::ModelLoad {
                model_id: model_id.to_owned(),
                message: format!("failed to read {}: {e}", path.display()),
            })?;

            let st = safetensors::SafeTensors::deserialize(&data).map_err(|e| {
                SalienceError::ModelLoad {
                    model_id: model_id.to_owned(),
                    message: format!("failed to deserialize {}: {e}", path.display()),
                }
            })?;

            let mut shard = Vec::new();
            for (name, _view) in st.tensors() {
                let tensor = st.tensor(&name).map_err(|e| SalienceError::ModelLoad {
                    model_id: model_id.to_owned(),
                    message: format!("failed to read tensor {name}: {e}"),
                })?;

                let candle_tensor = Tensor::from_raw_buffer(
                    tensor.data(),
                    candle_dtype(tensor.dtype()),
                    tensor.shape(),
                    device,
                )
                .and_then(|t| t.to_dtype(dtype))
                .map_err(|e| SalienceError::ModelLoad {
                    model_id: model_id.to_owned(),
                    message: format!("failed to create tensor {name}: {e}"),
                })?;

                shard.push((name, candle_tensor));
            }
            shard
            // `data` and `st` dropped here — frees the raw shard bytes
        };

        for (name, tensor) in shard_tensors {
            tensors.insert(name, tensor);
        }
    }

    Ok(tensors)
}

/// Converts a safetensors dtype to a candle DType.
fn candle_dtype(st_dtype: safetensors::Dtype) -> DType {
    match st_dtype {
        safetensors::Dtype::F16 => DType::F16,
        safetensors::Dtype::BF16 => DType::BF16,
        safetensors::Dtype::F32 => DType::F32,
        safetensors::Dtype::F64 => DType::F64,
        safetensors::Dtype::I32 => DType::I32,
        safetensors::Dtype::I64 => DType::I64,
        safetensors::Dtype::U8 => DType::U8,
        safetensors::Dtype::U32 => DType::U32,
        _ => DType::F32, // fallback
    }
}

/// Discovers safetensors weight files from a HuggingFace model repo.
///
/// Handles both single-file (`model.safetensors`) and sharded
/// (`model-00001-of-00004.safetensors`) layouts.
fn discover_weight_files(
    repo: &hf_hub::api::sync::ApiRepo,
    model_id: &str,
) -> Result<Vec<PathBuf>, SalienceError> {
    // Try single file first
    if let Ok(path) = repo.get("model.safetensors") {
        return Ok(vec![path]);
    }

    // Try sharded: read the index to find shard filenames
    let index_path =
        repo.get("model.safetensors.index.json")
            .map_err(|e| SalienceError::ModelLoad {
                model_id: model_id.to_owned(),
                message: format!("no model.safetensors or index found: {e}"),
            })?;

    let index_str =
        std::fs::read_to_string(&index_path).map_err(|e| SalienceError::ModelLoad {
            model_id: model_id.to_owned(),
            message: format!("failed to read safetensors index: {e}"),
        })?;

    #[derive(serde::Deserialize)]
    struct SafetensorsIndex {
        weight_map: std::collections::HashMap<String, String>,
    }

    let index: SafetensorsIndex =
        serde_json::from_str(&index_str).map_err(|e| SalienceError::ModelLoad {
            model_id: model_id.to_owned(),
            message: format!("failed to parse safetensors index: {e}"),
        })?;

    // Collect unique shard filenames
    let mut shard_names: Vec<String> = index.weight_map.into_values().collect();
    shard_names.sort();
    shard_names.dedup();

    let mut paths = Vec::with_capacity(shard_names.len());
    for shard in &shard_names {
        let path = repo.get(shard).map_err(|e| SalienceError::ModelLoad {
            model_id: model_id.to_owned(),
            message: format!("failed to download shard {shard}: {e}"),
        })?;
        paths.push(path);
    }

    if paths.is_empty() {
        return Err(SalienceError::ModelLoad {
            model_id: model_id.to_owned(),
            message: "no weight files found".to_string(),
        });
    }

    Ok(paths)
}

/// Selects the compute device based on available hardware.
pub fn select_device() -> Result<Device, SalienceError> {
    #[cfg(feature = "cuda")]
    {
        match Device::new_cuda(0) {
            Ok(device) => return Ok(device),
            Err(e) => {
                tracing::warn!("CUDA unavailable, falling back to CPU: {e}");
            }
        }
    }

    Ok(Device::Cpu)
}
