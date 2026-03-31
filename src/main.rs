use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand};
use serde::de::DeserializeOwned;

use engram_experiment_1::corpus;
use engram_experiment_1::error::EngineError;
use engram_experiment_1::salience::Quantization;

/// Loads all items from a JSONL checkpoint file.
fn load_jsonl<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, EngineError> {
    let content = std::fs::read_to_string(path).map_err(|e| EngineError::Cli {
        message: format!("failed to read {}: {e}", path.display()),
    })?;
    content
        .lines()
        .filter(|l| !l.is_empty())
        .map(|line| {
            serde_json::from_str(line).map_err(|e| EngineError::Cli {
                message: format!("JSONL parse error: {e}"),
            })
        })
        .collect()
}

/// Consolidates a JSONL checkpoint into a pretty-printed JSON array.
fn consolidate_jsonl<T: DeserializeOwned + serde::Serialize>(
    jsonl_path: &Path,
    json_path: &Path,
) -> Result<(), EngineError> {
    let items: Vec<T> = load_jsonl(jsonl_path)?;
    if let Some(parent) = json_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let json = serde_json::to_string_pretty(&items).map_err(|e| EngineError::Cli {
        message: format!("JSON serialization failed: {e}"),
    })?;
    std::fs::write(json_path, json).map_err(|e| EngineError::Cli {
        message: format!("failed to write {}: {e}", json_path.display()),
    })?;
    eprintln!(
        "Consolidated {} items: {} -> {}",
        items.len(),
        jsonl_path.display(),
        json_path.display()
    );
    Ok(())
}

#[derive(Parser)]
#[command(
    name = "engram-exp1",
    version,
    about = "Engram Experiment 1: Salience-ordered degradation of memory traces"
)]
struct Cli {
    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Download SQuAD 2.0 and prepare the evaluation corpus
    Prepare(PrepareArgs),

    /// Score per-token salience using the language model (GPU)
    Salience(SalienceArgs),

    /// Generate degraded passage variants
    Degrade(DegradeArgs),

    /// Evaluate degraded passages with the language model (GPU)
    Evaluate(EvaluateArgs),

    /// Compute statistics and generate analysis outputs
    Analyze(AnalyzeArgs),
}

#[derive(Args)]
struct PrepareArgs {
    /// Number of passage-question triples to sample
    #[arg(long, default_value_t = 1000)]
    sample_size: usize,

    /// Random seed for corpus sampling
    #[arg(long, default_value_t = 42)]
    seed: u64,

    /// Path to raw SQuAD JSON (downloads if not present)
    #[arg(long, default_value = "data/squad/train-v2.0.json")]
    squad_path: PathBuf,

    /// Output path for processed triples
    #[arg(long, default_value = "data/processed/corpus.json")]
    output: PathBuf,

    /// Force overwrite of existing output
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
struct SalienceArgs {
    /// HuggingFace model ID
    #[arg(long, default_value = "meta-llama/Llama-3.1-8B-Instruct")]
    model: String,

    /// Quantization level
    #[arg(long, value_enum, default_value_t = Quantization::Q8_0)]
    quantization: Quantization,

    /// Input corpus path
    #[arg(long, default_value = "data/processed/corpus.json")]
    corpus: PathBuf,

    /// Output path for salience scores
    #[arg(long, default_value = "results/salience_scores/salience.json")]
    output: PathBuf,

    /// Batch size for GPU inference
    #[arg(long, default_value_t = 8)]
    batch_size: usize,

    /// Force overwrite of existing output
    #[arg(long)]
    force: bool,

    /// Print color-coded salience scores for first N passages and exit
    #[arg(long)]
    sanity_check: Option<usize>,
}

#[derive(Args)]
struct DegradeArgs {
    /// HuggingFace model ID (for tokenizer-based text reconstruction)
    #[arg(long, default_value = "meta-llama/Llama-3.1-8B-Instruct")]
    model: String,

    /// Compression ratios (comma-separated)
    #[arg(long, default_value = "0.1,0.25,0.5,0.75,0.9", value_delimiter = ',')]
    ratios: Vec<f32>,

    /// Number of random seeds per passage for random policy
    #[arg(long, default_value_t = 3)]
    random_seeds: usize,

    /// Input corpus path
    #[arg(long, default_value = "data/processed/corpus.json")]
    corpus: PathBuf,

    /// Input salience scores path
    #[arg(long, default_value = "results/salience_scores/salience.json")]
    salience: PathBuf,

    /// Output path for degraded passages
    #[arg(long, default_value = "results/degraded/degraded.json")]
    output: PathBuf,

    /// Gap marker mode: none (concatenate) or markers (insert _ at gaps)
    #[arg(long, value_enum, default_value_t = engram_experiment_1::degradation::GapMode::None)]
    gap_mode: engram_experiment_1::degradation::GapMode,

    /// Force overwrite of existing output
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
struct EvaluateArgs {
    /// HuggingFace model ID
    #[arg(long, default_value = "meta-llama/Llama-3.1-8B-Instruct")]
    model: String,

    /// Quantization level
    #[arg(long, value_enum, default_value_t = Quantization::Q8_0)]
    quantization: Quantization,

    /// Input corpus path
    #[arg(long, default_value = "data/processed/corpus.json")]
    corpus: PathBuf,

    /// Input degraded passages path
    #[arg(long, default_value = "results/degraded/degraded.json")]
    degraded: PathBuf,

    /// Output path for evaluation results
    #[arg(long, default_value = "results/evaluations/evaluations.json")]
    output: PathBuf,

    /// Max tokens to generate per answer
    #[arg(long, default_value_t = 20)]
    max_tokens: usize,

    /// Batch size for GPU inference
    #[arg(long, default_value_t = 4)]
    batch_size: usize,

    /// Prompt mode
    #[arg(long, value_enum, default_value_t = PromptMode::Standard)]
    prompt_mode: PromptMode,

    /// Enable model thinking/reasoning before answering (Ollama models only)
    #[arg(long)]
    think: bool,

    /// Number of parallel Ollama requests (default 1, try 4-8 for thinking mode)
    #[arg(long, default_value_t = 1)]
    parallel: usize,

    /// Force overwrite of existing output
    #[arg(long)]
    force: bool,
}

/// Controls the evaluation prompt template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum PromptMode {
    /// Original prompt, no mention of degradation.
    Standard,
    /// Tells the model the context may be degraded (no marker info).
    InstructionOnly,
    /// Tells the model _ marks where content was lost.
    Markers,
    /// Full reconstruction-aware: markers + explains what was removed/preserved.
    Reconstruction,
}

#[derive(Args)]
struct AnalyzeArgs {
    /// Input evaluations path
    #[arg(long, default_value = "results/evaluations/evaluations.json")]
    evaluations: PathBuf,

    /// Output directory for analysis results
    #[arg(long, default_value = "results/analysis")]
    output: PathBuf,

    /// Force overwrite of existing output
    #[arg(long)]
    force: bool,
}

const SQUAD_URL: &str = "https://rajpurkar.github.io/SQuAD-explorer/dataset/train-v2.0.json";

fn run_prepare(args: PrepareArgs) -> Result<(), EngineError> {
    if args.output.exists() && !args.force {
        eprintln!(
            "Output already exists: {}. Use --force to overwrite.",
            args.output.display()
        );
        return Ok(());
    }

    eprintln!("Downloading SQuAD 2.0 (if not present)...");
    corpus::download_squad(SQUAD_URL, &args.squad_path)?;

    eprintln!("Loading and parsing SQuAD...");
    let triples = corpus::load_squad_json(&args.squad_path)?;
    eprintln!("Found {} answerable questions", triples.len());

    eprintln!("Sampling {} triples (seed={})...", args.sample_size, args.seed);
    let sampled = corpus::sample_corpus(&triples, args.sample_size, args.seed)?;

    eprintln!("Saving to {}...", args.output.display());
    corpus::save_processed(&sampled, &args.output)?;

    eprintln!("Done. {} triples saved.", sampled.len());
    Ok(())
}

fn run_salience(args: SalienceArgs) -> Result<(), EngineError> {
    use engram_experiment_1::candle_runtime::{self, CandleLlama, HfTokenizer};
    use engram_experiment_1::degradation::PassageSalience;
    use engram_experiment_1::salience;
    use indicatif::{ProgressBar, ProgressStyle};
    use std::collections::HashSet;
    use std::io::Write;

    let checkpoint = args.output.with_extension("jsonl");

    // Resume: load completed passage IDs from checkpoint
    let mut completed: HashSet<String> = HashSet::new();
    if !args.force {
        if let Ok(content) = std::fs::read_to_string(&checkpoint) {
            for line in content.lines() {
                if let Ok(ps) = serde_json::from_str::<PassageSalience>(line) {
                    completed.insert(ps.id.to_string());
                }
            }
            if !completed.is_empty() {
                eprintln!("Resuming: {} passages already scored", completed.len());
            }
        }
    } else if checkpoint.exists() {
        std::fs::remove_file(&checkpoint).ok();
    }

    eprintln!("Loading corpus from {}...", args.corpus.display());
    let triples = corpus::load_processed(&args.corpus)?;
    let remaining: Vec<_> = triples
        .iter()
        .filter(|t| !completed.contains(&t.id.to_string()))
        .collect();
    eprintln!(
        "Loaded {} passages ({} remaining)",
        triples.len(),
        remaining.len()
    );

    if remaining.is_empty() {
        eprintln!("All passages already scored. Consolidating output...");
        consolidate_jsonl::<PassageSalience>(&checkpoint, &args.output)?;
        return Ok(());
    }

    eprintln!("Selecting device...");
    let device = candle_runtime::select_device().map_err(EngineError::from)?;
    eprintln!("Using device: {:?}", device);

    eprintln!(
        "Loading model {} ({:?})...",
        args.model, args.quantization
    );
    let mut model =
        CandleLlama::load(&args.model, args.quantization, device, true)
            .map_err(EngineError::from)?;
    eprintln!("Model loaded.");

    eprintln!("Loading tokenizer...");
    let tokenizer = HfTokenizer::load(&args.model).map_err(EngineError::from)?;
    eprintln!("Tokenizer loaded.");

    // Open checkpoint file in append mode
    if let Some(parent) = checkpoint.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let mut ckpt_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&checkpoint)
        .map_err(|e| EngineError::Cli {
            message: format!("failed to open checkpoint {}: {e}", checkpoint.display()),
        })?;

    let pb = ProgressBar::new(remaining.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})")
            .unwrap_or(ProgressStyle::default_bar())
            .progress_chars("#>-"),
    );

    for triple in &remaining {
        let tokens = salience::compute_salience(
            &mut model,
            &tokenizer,
            &triple.passage,
            &triple.id,
        )
        .map_err(EngineError::from)?;

        let result = PassageSalience {
            id: triple.id.clone(),
            tokens,
        };

        // Append to checkpoint immediately
        let line = serde_json::to_string(&result).map_err(|e| EngineError::Cli {
            message: format!("JSON serialization failed: {e}"),
        })?;
        writeln!(ckpt_file, "{line}").map_err(|e| EngineError::Cli {
            message: format!("checkpoint write failed: {e}"),
        })?;
        ckpt_file.flush().map_err(|e| EngineError::Cli {
            message: format!("checkpoint flush failed: {e}"),
        })?;

        pb.inc(1);
    }

    pb.finish_with_message("done");

    // Sanity check on all results (reload from checkpoint)
    if let Some(n) = args.sanity_check {
        let all = load_jsonl::<PassageSalience>(&checkpoint)?;
        print_salience_sanity_check(&all, n);
    }

    // Consolidate checkpoint JSONL into final pretty JSON
    consolidate_jsonl::<PassageSalience>(&checkpoint, &args.output)?;
    eprintln!(
        "Done. Saved to {}",
        args.output.display()
    );

    Ok(())
}

fn run_degrade(args: DegradeArgs) -> Result<(), EngineError> {
    use engram_experiment_1::candle_runtime::HfTokenizer;
    use engram_experiment_1::degradation::{
        self, DegradationPolicy, DegradedPassage,
    };
    use engram_experiment_1::salience;
    use engram_experiment_1::types::CompressionRatio;

    if args.output.exists() && !args.force {
        eprintln!(
            "Output already exists: {}. Use --force to overwrite.",
            args.output.display()
        );
        return Ok(());
    }

    eprintln!("Loading corpus...");
    let triples = corpus::load_processed(&args.corpus)?;

    eprintln!("Loading salience scores...");
    let salience_data = salience::load_salience_results(&args.salience)?;

    eprintln!("Loading tokenizer for text reconstruction...");
    let tokenizer = HfTokenizer::load(&args.model).map_err(EngineError::from)?;

    let ratios: Vec<CompressionRatio> = args
        .ratios
        .iter()
        .filter_map(|&r| CompressionRatio::new(r).ok())
        .collect();

    let policies = [
        DegradationPolicy::Salience,
        DegradationPolicy::Random,
        DegradationPolicy::InverseSalience,
    ];

    eprintln!(
        "Degrading {} passages x {} ratios x {} policies...",
        triples.len(),
        ratios.len(),
        policies.len()
    );

    let mut all_degraded: Vec<DegradedPassage> = Vec::new();

    for (i, sal) in salience_data.iter().enumerate() {
        let triple = &triples[i];

        for &policy in &policies {
            for &ratio in &ratios {
                if policy == DegradationPolicy::Random {
                    for seed_idx in 0..args.random_seeds as u64 {
                        let seed = degradation::passage_seed(&sal.id, seed_idx);
                        let cfg = degradation::DegradationConfig {
                            policy,
                            ratio,
                            answer_start: triple.answer_start,
                            answer_len: triple.answer.len(),
                            seed: Some(seed),
                            gap_mode: args.gap_mode,
                        };
                        let degraded = degradation::apply_degradation_with_tokenizer(
                            sal, &cfg, &tokenizer,
                        )
                        .map_err(EngineError::from)?;
                        all_degraded.push(degraded);
                    }
                } else {
                    let cfg = degradation::DegradationConfig {
                        policy,
                        ratio,
                        answer_start: triple.answer_start,
                        answer_len: triple.answer.len(),
                        seed: None,
                        gap_mode: args.gap_mode,
                    };
                    let degraded = degradation::apply_degradation_with_tokenizer(
                        sal, &cfg, &tokenizer,
                    )
                    .map_err(EngineError::from)?;
                    all_degraded.push(degraded);
                }
            }
        }
    }

    eprintln!("Generated {} degraded passages.", all_degraded.len());

    if let Some(parent) = args.output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| EngineError::Cli {
            message: format!("failed to create output dir: {e}"),
        })?;
    }

    let json = serde_json::to_string_pretty(&all_degraded).map_err(|e| EngineError::Cli {
        message: format!("JSON serialization failed: {e}"),
    })?;
    std::fs::write(&args.output, json).map_err(|e| EngineError::Cli {
        message: format!("failed to write {}: {e}", args.output.display()),
    })?;

    eprintln!("Saved to {}", args.output.display());
    Ok(())
}

/// Builds a unique key for an evaluation result to track completion.
fn eval_key(
    passage_id: &str,
    policy: &engram_experiment_1::degradation::DegradationPolicy,
    ratio: Option<engram_experiment_1::types::CompressionRatio>,
    seed: Option<u64>,
) -> String {
    format!(
        "{}|{:?}|{}|{}",
        passage_id,
        policy,
        ratio.map_or("baseline".to_owned(), |r| format!("{:.2}", r.as_f32())),
        seed.map_or("none".to_owned(), |s| s.to_string()),
    )
}

fn run_evaluate(args: EvaluateArgs) -> Result<(), EngineError> {
    if args.model.starts_with("ollama:") {
        return run_evaluate_ollama(args);
    }

    use engram_experiment_1::candle_runtime::{self, CandleLlama, HfTokenizer};
    use engram_experiment_1::degradation::DegradedPassage;
    use engram_experiment_1::evaluation::{
        self, EvaluationConfig, EvaluationResult,
    };
    use indicatif::{ProgressBar, ProgressStyle};
    use std::collections::HashSet;
    use std::io::Write;

    let checkpoint = args.output.with_extension("jsonl");

    // Resume: load completed eval keys from checkpoint
    let mut completed: HashSet<String> = HashSet::new();
    if !args.force {
        if let Ok(content) = std::fs::read_to_string(&checkpoint) {
            for line in content.lines() {
                if let Ok(er) = serde_json::from_str::<EvaluationResult>(line) {
                    completed.insert(eval_key(
                        &er.passage_id.to_string(),
                        &er.policy,
                        er.compression_ratio,
                        er.seed,
                    ));
                }
            }
            if !completed.is_empty() {
                eprintln!("Resuming: {} evaluations already completed", completed.len());
            }
        }
    } else if checkpoint.exists() {
        std::fs::remove_file(&checkpoint).ok();
    }

    eprintln!("Loading corpus from {}...", args.corpus.display());
    let triples = corpus::load_processed(&args.corpus)?;

    eprintln!("Loading degraded passages from {}...", args.degraded.display());
    let degraded_content =
        std::fs::read_to_string(&args.degraded).map_err(|e| EngineError::Cli {
            message: format!("failed to read {}: {e}", args.degraded.display()),
        })?;
    let degraded: Vec<DegradedPassage> =
        serde_json::from_str(&degraded_content).map_err(|e| EngineError::Cli {
            message: format!("failed to parse degraded JSON: {e}"),
        })?;

    // Build lookup from passage_id to triple
    let triple_map: std::collections::HashMap<String, &engram_experiment_1::corpus::SquadTriple> =
        triples.iter().map(|t| (t.id.to_string(), t)).collect();

    // Count remaining work
    let baselines_remaining: Vec<_> = triples
        .iter()
        .filter(|t| {
            !completed.contains(&eval_key(
                &t.id.to_string(),
                &engram_experiment_1::degradation::DegradationPolicy::Salience,
                None,
                None,
            ))
        })
        .collect();
    let degraded_remaining: Vec<_> = degraded
        .iter()
        .filter(|d| {
            !completed.contains(&eval_key(
                &d.id.to_string(),
                &d.policy,
                Some(d.compression_ratio),
                d.seed,
            ))
        })
        .collect();
    let total_remaining = baselines_remaining.len() + degraded_remaining.len();
    let total_all = triples.len() + degraded.len();

    eprintln!(
        "{} / {} evaluations remaining",
        total_remaining, total_all
    );

    if total_remaining == 0 {
        eprintln!("All evaluations complete. Consolidating output...");
        consolidate_jsonl::<EvaluationResult>(&checkpoint, &args.output)?;
        return Ok(());
    }

    eprintln!("Selecting device...");
    let device = candle_runtime::select_device().map_err(EngineError::from)?;
    eprintln!("Using device: {:?}", device);

    eprintln!(
        "Loading model {} ({:?})...",
        args.model, args.quantization
    );
    let mut model =
        CandleLlama::load(&args.model, args.quantization, device, false)
            .map_err(EngineError::from)?;
    eprintln!("Model loaded.");

    eprintln!("Loading tokenizer...");
    let tokenizer = HfTokenizer::load(&args.model).map_err(EngineError::from)?;
    eprintln!("Tokenizer loaded.");

    let config = EvaluationConfig {
        max_tokens: args.max_tokens,
        temperature: 0.0,
    };

    let eval_prompt_mode = match args.prompt_mode {
        PromptMode::Standard => evaluation::PromptMode::Standard,
        PromptMode::InstructionOnly => evaluation::PromptMode::InstructionOnly,
        PromptMode::Markers | PromptMode::Reconstruction => evaluation::PromptMode::Markers,
    };

    // Open checkpoint file in append mode
    if let Some(parent) = checkpoint.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let mut ckpt_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&checkpoint)
        .map_err(|e| EngineError::Cli {
            message: format!("failed to open checkpoint {}: {e}", checkpoint.display()),
        })?;

    let pb = ProgressBar::new(total_remaining as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})")
            .unwrap_or(ProgressStyle::default_bar())
            .progress_chars("#>-"),
    );

    // Run remaining baselines
    if !baselines_remaining.is_empty() {
        eprintln!("Evaluating {} baselines...", baselines_remaining.len());
    }
    for triple in &baselines_remaining {
        let result = evaluation::evaluate_baseline(&mut model, &tokenizer, triple, &config, eval_prompt_mode)
            .map_err(EngineError::from)?;

        let line = serde_json::to_string(&result).map_err(|e| EngineError::Cli {
            message: format!("JSON serialization failed: {e}"),
        })?;
        writeln!(ckpt_file, "{line}").map_err(|e| EngineError::Cli {
            message: format!("checkpoint write failed: {e}"),
        })?;
        ckpt_file.flush().map_err(|e| EngineError::Cli {
            message: format!("checkpoint flush failed: {e}"),
        })?;

        pb.inc(1);
    }

    // Run remaining degraded evaluations
    if !degraded_remaining.is_empty() {
        eprintln!("Evaluating {} degraded passages...", degraded_remaining.len());
    }
    for deg in &degraded_remaining {
        let id_str = deg.id.to_string();
        let Some(triple) = triple_map.get(&id_str) else {
            tracing::warn!("No triple found for passage {id_str}, skipping");
            pb.inc(1);
            continue;
        };

        let result = evaluation::evaluate_single(&mut model, &tokenizer, deg, triple, &config, eval_prompt_mode)
            .map_err(EngineError::from)?;

        let line = serde_json::to_string(&result).map_err(|e| EngineError::Cli {
            message: format!("JSON serialization failed: {e}"),
        })?;
        writeln!(ckpt_file, "{line}").map_err(|e| EngineError::Cli {
            message: format!("checkpoint write failed: {e}"),
        })?;
        ckpt_file.flush().map_err(|e| EngineError::Cli {
            message: format!("checkpoint flush failed: {e}"),
        })?;

        pb.inc(1);
    }

    pb.finish_with_message("done");

    // Consolidate checkpoint JSONL into final pretty JSON
    consolidate_jsonl::<EvaluationResult>(&checkpoint, &args.output)?;
    eprintln!(
        "Done. Saved {} evaluations to {}",
        total_all, args.output.display()
    );

    Ok(())
}

fn run_evaluate_ollama(args: EvaluateArgs) -> Result<(), EngineError> {
    use engram_experiment_1::degradation::DegradedPassage;
    use engram_experiment_1::evaluation::EvaluationResult;
    use engram_experiment_1::ollama_runtime::{
        self, OllamaConfig,
    };
    use indicatif::{ProgressBar, ProgressStyle};
    use std::collections::HashSet;
    use std::io::Write;

    let ollama_model = args.model.strip_prefix("ollama:").unwrap_or(&args.model);
    eprintln!("Using Ollama model: {ollama_model}");

    let mut config = OllamaConfig::new(ollama_model.to_owned());
    config.think = args.think;
    config.prompt_mode = match args.prompt_mode {
        PromptMode::Standard => ollama_runtime::PromptMode::Standard,
        PromptMode::InstructionOnly => ollama_runtime::PromptMode::InstructionOnly,
        PromptMode::Markers => ollama_runtime::PromptMode::Markers,
        PromptMode::Reconstruction => ollama_runtime::PromptMode::Reconstruction,
    };

    let checkpoint = args.output.with_extension("jsonl");

    // Resume from checkpoint
    let mut completed: HashSet<String> = HashSet::new();
    if !args.force {
        if let Ok(content) = std::fs::read_to_string(&checkpoint) {
            for line in content.lines() {
                if let Ok(er) = serde_json::from_str::<EvaluationResult>(line) {
                    completed.insert(eval_key(
                        &er.passage_id.to_string(),
                        &er.policy,
                        er.compression_ratio,
                        er.seed,
                    ));
                }
            }
            if !completed.is_empty() {
                eprintln!("Resuming: {} evaluations already completed", completed.len());
            }
        }
    } else if checkpoint.exists() {
        std::fs::remove_file(&checkpoint).ok();
    }

    eprintln!("Loading corpus from {}...", args.corpus.display());
    let triples = corpus::load_processed(&args.corpus)?;

    eprintln!("Loading degraded passages from {}...", args.degraded.display());
    let degraded_content =
        std::fs::read_to_string(&args.degraded).map_err(|e| EngineError::Cli {
            message: format!("failed to read {}: {e}", args.degraded.display()),
        })?;
    let degraded: Vec<DegradedPassage> =
        serde_json::from_str(&degraded_content).map_err(|e| EngineError::Cli {
            message: format!("failed to parse degraded JSON: {e}"),
        })?;

    let triple_map: std::collections::HashMap<String, &engram_experiment_1::corpus::SquadTriple> =
        triples.iter().map(|t| (t.id.to_string(), t)).collect();

    let baselines_remaining: Vec<_> = triples
        .iter()
        .filter(|t| {
            !completed.contains(&eval_key(
                &t.id.to_string(),
                &engram_experiment_1::degradation::DegradationPolicy::Salience,
                None,
                None,
            ))
        })
        .collect();
    let degraded_remaining: Vec<_> = degraded
        .iter()
        .filter(|d| {
            !completed.contains(&eval_key(
                &d.id.to_string(),
                &d.policy,
                Some(d.compression_ratio),
                d.seed,
            ))
        })
        .collect();
    let total_remaining = baselines_remaining.len() + degraded_remaining.len();
    let total_all = triples.len() + degraded.len();

    eprintln!("{} / {} evaluations remaining", total_remaining, total_all);

    if total_remaining == 0 {
        eprintln!("All evaluations complete. Consolidating output...");
        consolidate_jsonl::<EvaluationResult>(&checkpoint, &args.output)?;
        return Ok(());
    }

    if let Some(parent) = checkpoint.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let ckpt_file = std::sync::Arc::new(std::sync::Mutex::new(
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&checkpoint)
            .map_err(|e| EngineError::Cli {
                message: format!("failed to open checkpoint: {e}"),
            })?,
    ));

    let pb = ProgressBar::new(total_remaining as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})")
            .unwrap_or(ProgressStyle::default_bar())
            .progress_chars("#>-"),
    );

    let parallelism = args.parallel.max(1);
    if parallelism > 1 {
        eprintln!("Using {} parallel Ollama requests", parallelism);
    }

    // Build unified work items: either baseline or degraded
    enum WorkItem<'a> {
        Baseline(&'a engram_experiment_1::corpus::SquadTriple),
        Degraded(&'a DegradedPassage, &'a engram_experiment_1::corpus::SquadTriple),
    }

    let mut work: Vec<WorkItem> = Vec::with_capacity(total_remaining);
    for triple in &baselines_remaining {
        work.push(WorkItem::Baseline(triple));
    }
    for deg in &degraded_remaining {
        let id_str = deg.id.to_string();
        if let Some(triple) = triple_map.get(&id_str) {
            work.push(WorkItem::Degraded(deg, triple));
        }
    }

    if !baselines_remaining.is_empty() {
        eprintln!("Evaluating {} baselines...", baselines_remaining.len());
    }
    if !degraded_remaining.is_empty() {
        eprintln!("Evaluating {} degraded passages...", degraded_remaining.len());
    }

    // Process work items in parallel chunks
    let chunk_size = parallelism;
    let errors = std::sync::Mutex::new(Vec::new());

    for chunk in work.chunks(chunk_size) {
        let results: Vec<_> = if chunk_size > 1 {
            use rayon::prelude::*;
            chunk
                .par_iter()
                .map(|item| match item {
                    WorkItem::Baseline(triple) => {
                        ollama_runtime::evaluate_baseline_ollama(&config, triple)
                    }
                    WorkItem::Degraded(deg, triple) => {
                        ollama_runtime::evaluate_single_ollama(&config, deg, triple)
                    }
                })
                .collect()
        } else {
            chunk
                .iter()
                .map(|item| match item {
                    WorkItem::Baseline(triple) => {
                        ollama_runtime::evaluate_baseline_ollama(&config, triple)
                    }
                    WorkItem::Degraded(deg, triple) => {
                        ollama_runtime::evaluate_single_ollama(&config, deg, triple)
                    }
                })
                .collect()
        };

        // Write results to checkpoint sequentially
        let mut ckpt = ckpt_file.lock().unwrap_or_else(|e| e.into_inner());
        for result in results {
            match result {
                Ok(eval_result) => {
                    if let Ok(line) = serde_json::to_string(&eval_result) {
                        let _ = writeln!(ckpt, "{line}");
                    }
                }
                Err(e) => {
                    errors.lock().unwrap_or_else(|e| e.into_inner()).push(e.to_string());
                }
            }
            pb.inc(1);
        }
        let _ = ckpt.flush();
    }

    pb.finish_with_message("done");

    let errs = errors.into_inner().unwrap_or_default();
    if !errs.is_empty() {
        eprintln!("Warning: {} evaluation errors occurred", errs.len());
        for e in errs.iter().take(5) {
            eprintln!("  {e}");
        }
    }

    consolidate_jsonl::<EvaluationResult>(&checkpoint, &args.output)?;
    eprintln!("Done. Saved {} evaluations to {}", total_all, args.output.display());

    Ok(())
}

fn run_analyze(args: AnalyzeArgs) -> Result<(), EngineError> {
    use engram_experiment_1::analysis;
    use engram_experiment_1::evaluation;

    eprintln!("Loading evaluation results...");
    let evaluations = evaluation::load_evaluation_results(&args.evaluations)?;

    let (baseline_f1, baseline_em) = analysis::compute_baseline(&evaluations);
    eprintln!("Baseline F1: {baseline_f1:.4}, EM: {baseline_em:.4}");

    let curves = analysis::aggregate_by_policy_and_ratio(&evaluations, baseline_f1);
    let survival = analysis::answer_survival_analysis(&evaluations);

    // Paired t-tests at each ratio
    eprintln!("Running paired t-tests...");
    let tests = analysis::run_paired_tests(&evaluations)?;

    // Convexity test on salience curve
    let salience_curve = curves.iter().find(|c| {
        c.policy == engram_experiment_1::degradation::DegradationPolicy::Salience
    });

    let convexity = if let Some(curve) = salience_curve {
        let points: Vec<(f64, f64)> = curve
            .points
            .iter()
            .map(|p| (p.compression_ratio as f64, p.mean_f1))
            .collect();
        analysis::fit_convexity(&points).ok()
    } else {
        None
    };

    let default_convexity = analysis::ConvexityTest {
        linear_r_squared: 0.0,
        linear_aic: 0.0,
        quadratic_r_squared: 0.0,
        quadratic_aic: 0.0,
        delta_aic: 0.0,
        quadratic_leading_coefficient: 0.0,
        is_convex: false,
    };

    let curves_path = args.output.join("curves.csv");
    analysis::write_curves_csv(&curves, &curves_path)?;
    eprintln!("Wrote {}", curves_path.display());

    let tests_path = args.output.join("tests.csv");
    analysis::write_tests_csv(&tests, &tests_path)?;
    eprintln!("Wrote {}", tests_path.display());

    let summary_path = args.output.join("summary.txt");
    analysis::write_summary(
        (baseline_f1, baseline_em),
        &curves,
        &tests,
        convexity.as_ref().unwrap_or(&default_convexity),
        &survival,
        &summary_path,
    )?;
    eprintln!("Wrote {}", summary_path.display());

    eprintln!("Analysis complete.");
    Ok(())
}

/// Prints color-coded salience scores for visual verification.
///
/// Low salience (bottom 25%) = dim gray
/// Medium salience = normal
/// High salience (top 25%) = bold bright
fn print_salience_sanity_check(
    results: &[engram_experiment_1::degradation::PassageSalience],
    n: usize,
) {
    for (i, passage) in results.iter().take(n).enumerate() {
        eprintln!("\n--- Passage {} ({}) ---", i + 1, passage.id);

        // Collect salience values (excluding f32::MAX sentinel for first token)
        let scores: Vec<f32> = passage
            .tokens
            .iter()
            .map(|t| t.salience.as_f32())
            .filter(|&s| s < f32::MAX)
            .collect();

        if scores.is_empty() {
            continue;
        }

        let mut sorted = scores.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let q25 = sorted[sorted.len() / 4];
        let q75 = sorted[sorted.len() * 3 / 4];

        for token in &passage.tokens {
            let s = token.salience.as_f32();
            let colored = if s >= f32::MAX {
                // First token sentinel
                format!("\x1b[1;35m{}\x1b[0m", token.text) // bold magenta
            } else if s <= q25 {
                format!("\x1b[2;37m{}\x1b[0m", token.text) // dim gray
            } else if s >= q75 {
                format!("\x1b[1;33m{}\x1b[0m", token.text) // bold yellow
            } else {
                token.text.clone() // normal
            };
            eprint!("{colored}");
        }
        eprintln!();
        eprintln!(
            "  Legend: \x1b[2;37mdim=low salience\x1b[0m | normal=medium | \x1b[1;33mbold=high salience\x1b[0m | \x1b[1;35mmagenta=first token\x1b[0m"
        );
        eprintln!("  Q25={q25:.2}, Q75={q75:.2}");
    }
}

fn main() {
    let cli = Cli::parse();

    let filter = if cli.verbose {
        "engram_experiment_1=info"
    } else {
        "engram_experiment_1=warn"
    };

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(filter)),
        )
        .init();

    let result = match cli.command {
        Commands::Prepare(args) => run_prepare(args),
        Commands::Salience(args) => run_salience(args),
        Commands::Degrade(args) => run_degrade(args),
        Commands::Evaluate(args) => run_evaluate(args),
        Commands::Analyze(args) => run_analyze(args),
    };

    if let Err(e) = result {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
