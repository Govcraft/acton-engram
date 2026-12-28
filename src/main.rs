use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use clap::{Args, Parser, Subcommand};
use serde::de::DeserializeOwned;

use engram_experiment_1::corpus;
use engram_experiment_1::degradation::{DegradationPolicy, DegradedPassage, PassageSalience};
use engram_experiment_1::error::EngineError;
use engram_experiment_1::evaluation::{AnswerBackend, EvaluationResult};
use engram_experiment_1::llama_server_runtime::{self, LlamaServer};
use engram_experiment_1::run_record::{
    ModelRecord, Outcome, RunLog, RunPlan, run_log_path, run_log_path_in_dir,
};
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

/// True when `output` already exists and must be kept. Raw results are never
/// replaced unless `--force` is typed by hand.
fn already_finished(output: &Path, force: bool) -> bool {
    let finished = output.exists() && !force;
    if finished {
        eprintln!(
            "Output already exists: {}. It is kept; pass --force to replace it.",
            output.display()
        );
    }
    finished
}

/// Runs `work` under a run log whose `started` entry is written, then records
/// how it ended. The work's own error, if any, is the one returned.
fn recorded(
    log: RunLog,
    work: impl FnOnce() -> Result<(), EngineError>,
) -> Result<(), EngineError> {
    let result = work();
    let outcome = match &result {
        Ok(()) => Outcome::Completed,
        Err(e) => Outcome::Failed {
            message: e.to_string(),
        },
    };
    let finished = log.finish(outcome).map_err(EngineError::from);
    result.and(finished)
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
    /// HuggingFace model ID, or llama-server:URL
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

    /// Number of parallel requests (llama-server models only)
    #[arg(long, default_value_t = 1)]
    parallel: usize,

    /// Print color-coded salience scores for first N passages and exit
    #[arg(long)]
    sanity_check: Option<usize>,
}

#[derive(Args)]
struct DegradeArgs {
    /// HuggingFace model ID (for tokenizer-based text reconstruction), or
    /// llama-server:URL to rebuild text from the original passages
    #[arg(long, default_value = "meta-llama/Llama-3.1-8B-Instruct")]
    model: String,

    /// Compression ratios (comma-separated)
    #[arg(long, default_value = "0.1,0.25,0.5,0.75,0.9", value_delimiter = ',')]
    ratios: Vec<f32>,

    /// Removal policies (comma-separated)
    #[arg(
        long,
        value_enum,
        value_delimiter = ',',
        default_value = "salience,random,inverse-salience"
    )]
    policies: Vec<DegradationPolicy>,

    /// Number of random seeds per passage for the random policies
    #[arg(long, default_value_t = 3)]
    random_seeds: usize,

    /// Input corpus path
    #[arg(long, default_value = "data/processed/corpus.json")]
    corpus: PathBuf,

    /// Corpus that word-common counts words in. Defaults to --corpus
    #[arg(long)]
    word_count_corpus: Option<PathBuf>,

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
    /// HuggingFace model ID, ollama:MODEL, or llama-server:URL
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

    /// Number of parallel requests, Ollama and llama-server (try 4-8 for thinking mode)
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
    if already_finished(&args.output, args.force) {
        return Ok(());
    }

    eprintln!("Downloading SQuAD 2.0 (if not present)...");
    corpus::download_squad(SQUAD_URL, &args.squad_path)?;

    let log = RunLog::start(
        run_log_path(&args.output),
        RunPlan {
            step: "prepare",
            models: Vec::new(),
            inputs: vec![args.squad_path.clone()],
            outputs: vec![args.output.clone()],
            settings: serde_json::json!({
                "squad_url": SQUAD_URL,
                "sample_size": args.sample_size,
                "seed": args.seed,
            }),
        },
    )?;
    recorded(log, || prepare_corpus(&args))
}

fn prepare_corpus(args: &PrepareArgs) -> Result<(), EngineError> {
    eprintln!("Loading and parsing SQuAD...");
    let triples = corpus::load_squad_json(&args.squad_path)?;
    eprintln!("Found {} answerable questions", triples.len());

    eprintln!(
        "Sampling {} triples (seed={})...",
        args.sample_size, args.seed
    );
    let sampled = corpus::sample_corpus(&triples, args.sample_size, args.seed)?;

    eprintln!("Saving to {}...", args.output.display());
    corpus::save_processed(&sampled, &args.output)?;

    eprintln!("Done. {} triples saved.", sampled.len());
    Ok(())
}

fn run_salience(args: SalienceArgs) -> Result<(), EngineError> {
    use engram_experiment_1::candle_runtime;

    if already_finished(&args.output, args.force) {
        return Ok(());
    }
    let mut plan = RunPlan {
        step: "salience",
        models: Vec::new(),
        inputs: vec![args.corpus.clone()],
        outputs: vec![args.output.clone(), args.output.with_extension("jsonl")],
        settings: serde_json::json!({
            "model": args.model,
            "parallel": args.parallel,
            "force": args.force,
        }),
    };

    if let Some(url) = args.model.strip_prefix(llama_server_runtime::MODEL_PREFIX) {
        let server = LlamaServer::new(url);
        plan.models.push(server.describe()?);
        plan.settings["scoring_instruction"] = llama_server_runtime::SCORING_INSTRUCTION.into();
        let log = RunLog::start(run_log_path(&args.output), plan)?;
        return recorded(log, || run_salience_llama_server(&server, &args));
    }

    eprintln!("Selecting device...");
    let device = candle_runtime::select_device().map_err(EngineError::from)?;
    eprintln!("Using device: {device:?}");
    eprintln!("Hashing the model files for the run record...");
    plan.models.push(candle_runtime::describe_huggingface(
        &args.model,
        Some((args.quantization, &device)),
    )?);
    let log = RunLog::start(run_log_path(&args.output), plan)?;
    recorded(log, || run_salience_candle(&args, device))
}

fn run_salience_candle(
    args: &SalienceArgs,
    device: candle_core::Device,
) -> Result<(), EngineError> {
    use engram_experiment_1::candle_runtime::{CandleLlama, HfTokenizer};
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

    eprintln!("Loading model {} ({:?})...", args.model, args.quantization);
    let mut model = CandleLlama::load(&args.model, args.quantization, device, true)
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
            .template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})",
            )
            .unwrap_or(ProgressStyle::default_bar())
            .progress_chars("#>-"),
    );

    for triple in &remaining {
        let tokens =
            salience::compute_salience(&mut model, &tokenizer, &triple.passage, &triple.id)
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
    eprintln!("Done. Saved to {}", args.output.display());

    Ok(())
}

fn run_degrade(args: DegradeArgs) -> Result<(), EngineError> {
    if already_finished(&args.output, args.force) {
        return Ok(());
    }

    let uses_tokenizer = !args.model.starts_with(llama_server_runtime::MODEL_PREFIX);
    let models: Vec<ModelRecord> = if uses_tokenizer {
        vec![engram_experiment_1::candle_runtime::describe_huggingface(
            &args.model,
            None,
        )?]
    } else {
        Vec::new()
    };
    let mut inputs = vec![args.corpus.clone(), args.salience.clone()];
    inputs.extend(args.word_count_corpus.clone());
    let log = RunLog::start(
        run_log_path(&args.output),
        RunPlan {
            step: "degrade",
            models,
            inputs,
            outputs: vec![args.output.clone()],
            settings: serde_json::json!({
                "model": args.model,
                "ratios": args.ratios,
                "policies": args.policies.iter().map(|p| format!("{p:?}")).collect::<Vec<_>>(),
                "random_seeds": args.random_seeds,
                "gap_mode": format!("{:?}", args.gap_mode),
                "force": args.force,
            }),
        },
    )?;
    recorded(log, || degrade_passages(&args))
}

fn degrade_passages(args: &DegradeArgs) -> Result<(), EngineError> {
    use engram_experiment_1::candle_runtime::HfTokenizer;
    use engram_experiment_1::degradation;
    use engram_experiment_1::salience;
    use engram_experiment_1::types::CompressionRatio;

    eprintln!("Loading corpus...");
    let triples = corpus::load_processed(&args.corpus)?;
    let triple_map: HashMap<String, &corpus::SquadTriple> =
        triples.iter().map(|t| (t.id.to_string(), t)).collect();

    eprintln!("Loading salience scores...");
    let salience_data = salience::load_salience_results(&args.salience)?;

    let tokenizer = if args.model.starts_with(llama_server_runtime::MODEL_PREFIX) {
        None
    } else {
        eprintln!("Loading tokenizer for text reconstruction...");
        Some(HfTokenizer::load(&args.model).map_err(EngineError::from)?)
    };

    let ratios: Vec<CompressionRatio> = args
        .ratios
        .iter()
        .filter_map(|&r| CompressionRatio::new(r).ok())
        .collect();

    eprintln!(
        "Degrading {} passages x {} ratios x {} policies...",
        triples.len(),
        ratios.len(),
        args.policies.len()
    );

    let count_triples = args
        .word_count_corpus
        .as_deref()
        .map(corpus::load_processed)
        .transpose()?;
    let word_counts = degradation::WordCounts::from_passages(
        count_triples
            .as_ref()
            .unwrap_or(&triples)
            .iter()
            .map(|t| t.passage.as_str()),
    );

    let mut all_degraded: Vec<DegradedPassage> = Vec::new();

    for sal in &salience_data {
        // Matched by ID: parallel scoring does not keep the corpus order.
        let id = sal.id.to_string();
        let triple = triple_map.get(&id).ok_or_else(|| EngineError::Cli {
            message: format!("salience scores for {id}, which is not in the corpus"),
        })?;

        for &policy in &args.policies {
            let seeds: Vec<Option<u64>> = if policy.is_random() {
                (0..args.random_seeds as u64)
                    .map(|i| Some(degradation::passage_seed(&sal.id, i)))
                    .collect()
            } else {
                vec![None]
            };
            for &ratio in &ratios {
                for &seed in &seeds {
                    let cfg = degradation::DegradationConfig {
                        policy,
                        ratio,
                        answer_start: triple.answer_byte_start(),
                        answer_len: triple.answer.len(),
                        seed,
                        gap_mode: args.gap_mode,
                        word_counts: &word_counts,
                    };
                    let passage = triple.passage.as_str();
                    all_degraded.push(match &tokenizer {
                        Some(tokenizer) => degradation::apply_degradation_with_tokenizer(
                            sal, &cfg, tokenizer, passage,
                        )
                        .map_err(EngineError::from)?,
                        None => degradation::apply_degradation_to_passage(sal, &cfg, passage),
                    });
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

/// The prompt with `{context}` and `{question}` left as placeholders.
fn http_prompt_template(mode: PromptMode) -> String {
    engram_experiment_1::ollama_runtime::build_prompt(mode.into(), "{context}", "{question}")
}

fn run_evaluate(args: EvaluateArgs) -> Result<(), EngineError> {
    use engram_experiment_1::candle_runtime;
    use engram_experiment_1::ollama_runtime::{OllamaConfig, describe_ollama};

    if already_finished(&args.output, args.force) {
        return Ok(());
    }
    let mut plan = RunPlan {
        step: "evaluate",
        models: Vec::new(),
        inputs: vec![args.corpus.clone(), args.degraded.clone()],
        outputs: vec![args.output.clone(), args.output.with_extension("jsonl")],
        settings: serde_json::json!({
            "model": args.model,
            "prompt_mode": format!("{:?}", args.prompt_mode),
            "max_tokens": args.max_tokens,
            "temperature": 0.0,
            "think": args.think,
            "parallel": args.parallel,
            "force": args.force,
        }),
    };
    let log_path = run_log_path(&args.output);

    if let Some(model) = args.model.strip_prefix("ollama:") {
        eprintln!("Using Ollama model: {model}");
        let mut config = OllamaConfig::new(model.to_owned());
        config.think = args.think;
        config.prompt_mode = args.prompt_mode.into();
        config.max_tokens = args.max_tokens;
        plan.models.push(describe_ollama(&config)?);
        plan.settings["prompt_template"] = http_prompt_template(args.prompt_mode).into();
        plan.settings["num_predict"] = (if args.think {
            args.max_tokens + 2048
        } else {
            args.max_tokens
        })
        .into();
        let log = RunLog::start(log_path, plan)?;
        return recorded(log, || evaluate_over_http(&config, &args));
    }
    if let Some(url) = args.model.strip_prefix(llama_server_runtime::MODEL_PREFIX) {
        let mut server = LlamaServer::new(url);
        server.max_tokens = args.max_tokens;
        server.prompt_mode = args.prompt_mode.into();
        plan.models.push(server.describe()?);
        plan.settings["prompt_template"] = http_prompt_template(args.prompt_mode).into();
        let log = RunLog::start(log_path, plan)?;
        return recorded(log, || evaluate_over_http(&server, &args));
    }

    eprintln!("Selecting device...");
    let device = candle_runtime::select_device().map_err(EngineError::from)?;
    eprintln!("Using device: {device:?}");
    eprintln!("Hashing the model files for the run record...");
    plan.models.push(candle_runtime::describe_huggingface(
        &args.model,
        Some((args.quantization, &device)),
    )?);
    plan.settings["batch_size"] = args.batch_size.into();
    plan.settings["prompt_template"] = engram_experiment_1::evaluation::format_prompt_for_mode(
        "{context}",
        "{question}",
        candle_prompt_mode(args.prompt_mode),
    )
    .into();
    let log = RunLog::start(log_path, plan)?;
    recorded(log, || run_evaluate_candle(&args, device))
}

/// The candle path has no reconstruction prompt; it falls back to markers.
const fn candle_prompt_mode(mode: PromptMode) -> engram_experiment_1::evaluation::PromptMode {
    use engram_experiment_1::evaluation::PromptMode as Candle;
    match mode {
        PromptMode::Standard => Candle::Standard,
        PromptMode::InstructionOnly => Candle::InstructionOnly,
        PromptMode::Markers | PromptMode::Reconstruction => Candle::Markers,
    }
}

fn run_evaluate_candle(
    args: &EvaluateArgs,
    device: candle_core::Device,
) -> Result<(), EngineError> {
    use engram_experiment_1::candle_runtime::{CandleLlama, HfTokenizer};
    use engram_experiment_1::degradation::DegradedPassage;
    use engram_experiment_1::evaluation::{self, EvaluationConfig, EvaluationResult};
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
                eprintln!(
                    "Resuming: {} evaluations already completed",
                    completed.len()
                );
            }
        }
    } else if checkpoint.exists() {
        std::fs::remove_file(&checkpoint).ok();
    }

    eprintln!("Loading corpus from {}...", args.corpus.display());
    let triples = corpus::load_processed(&args.corpus)?;

    eprintln!(
        "Loading degraded passages from {}...",
        args.degraded.display()
    );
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

    eprintln!("{} / {} evaluations remaining", total_remaining, total_all);

    if total_remaining == 0 {
        eprintln!("All evaluations complete. Consolidating output...");
        consolidate_jsonl::<EvaluationResult>(&checkpoint, &args.output)?;
        return Ok(());
    }

    eprintln!("Loading model {} ({:?})...", args.model, args.quantization);
    let mut model = CandleLlama::load(&args.model, args.quantization, device, false)
        .map_err(EngineError::from)?;
    eprintln!("Model loaded.");

    eprintln!("Loading tokenizer...");
    let tokenizer = HfTokenizer::load(&args.model).map_err(EngineError::from)?;
    eprintln!("Tokenizer loaded.");

    let config = EvaluationConfig {
        max_tokens: args.max_tokens,
        temperature: 0.0,
    };

    let eval_prompt_mode = candle_prompt_mode(args.prompt_mode);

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
            .template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})",
            )
            .unwrap_or(ProgressStyle::default_bar())
            .progress_chars("#>-"),
    );

    // Run remaining baselines
    if !baselines_remaining.is_empty() {
        eprintln!("Evaluating {} baselines...", baselines_remaining.len());
    }
    for triple in &baselines_remaining {
        let result = evaluation::evaluate_baseline(
            &mut model,
            &tokenizer,
            triple,
            &config,
            eval_prompt_mode,
        )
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
        eprintln!(
            "Evaluating {} degraded passages...",
            degraded_remaining.len()
        );
    }
    for deg in &degraded_remaining {
        let id_str = deg.id.to_string();
        let Some(triple) = triple_map.get(&id_str) else {
            tracing::warn!("No triple found for passage {id_str}, skipping");
            pb.inc(1);
            continue;
        };

        let result = evaluation::evaluate_single(
            &mut model,
            &tokenizer,
            deg,
            triple,
            &config,
            eval_prompt_mode,
        )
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
        total_all,
        args.output.display()
    );

    Ok(())
}

impl From<PromptMode> for engram_experiment_1::ollama_runtime::PromptMode {
    fn from(mode: PromptMode) -> Self {
        match mode {
            PromptMode::Standard => Self::Standard,
            PromptMode::InstructionOnly => Self::InstructionOnly,
            PromptMode::Markers => Self::Markers,
            PromptMode::Reconstruction => Self::Reconstruction,
        }
    }
}

/// Opens a checkpoint for appending, clearing it first when `force` is set.
fn open_checkpoint(path: &Path, force: bool) -> Result<std::fs::File, EngineError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    if force && path.exists() {
        std::fs::remove_file(path).ok();
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| EngineError::Cli {
            message: format!("failed to open checkpoint {}: {e}", path.display()),
        })
}

/// Runs `task` over `items` on `parallel` threads, appending each result to the
/// checkpoint as it finishes. Returns the errors, so a rerun can fill the gaps.
fn run_checkpointed<I, R, F>(
    items: &[I],
    parallel: usize,
    checkpoint: std::fs::File,
    task: F,
) -> Result<Vec<String>, EngineError>
where
    I: Sync,
    R: serde::Serialize,
    F: Fn(&I) -> Result<R, String> + Sync,
{
    use rayon::prelude::*;

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(parallel.max(1))
        .build()
        .map_err(|e| EngineError::Cli {
            message: format!("failed to start worker threads: {e}"),
        })?;
    let progress = indicatif::ProgressBar::new(items.len() as u64);
    progress.set_style(
        indicatif::ProgressStyle::default_bar()
            .template(
                "{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})",
            )
            .unwrap_or(indicatif::ProgressStyle::default_bar())
            .progress_chars("#>-"),
    );
    let checkpoint = Mutex::new(checkpoint);

    let errors = pool.install(|| {
        items
            .par_iter()
            .filter_map(|item| {
                let outcome = task(item).and_then(|result| {
                    let line = serde_json::to_string(&result).map_err(|e| e.to_string())?;
                    let mut file = checkpoint.lock().unwrap_or_else(|e| e.into_inner());
                    writeln!(file, "{line}").map_err(|e| format!("checkpoint write failed: {e}"))
                });
                progress.inc(1);
                outcome.err()
            })
            .collect()
    });
    progress.finish_with_message("done");
    Ok(errors)
}

/// Fails with the first few messages if any item could not be processed.
fn report_errors(errors: &[String]) -> Result<(), EngineError> {
    if errors.is_empty() {
        return Ok(());
    }
    let shown = errors
        .iter()
        .take(5)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n  ");
    Err(EngineError::Cli {
        message: format!(
            "{} items failed; rerun the same command to retry them\n  {shown}",
            errors.len()
        ),
    })
}

fn run_salience_llama_server(server: &LlamaServer, args: &SalienceArgs) -> Result<(), EngineError> {
    let checkpoint = args.output.with_extension("jsonl");
    let file = open_checkpoint(&checkpoint, args.force)?;
    let completed: HashSet<String> = load_jsonl::<PassageSalience>(&checkpoint)?
        .iter()
        .map(|p| p.id.to_string())
        .collect();

    let triples = corpus::load_processed(&args.corpus)?;
    let remaining: Vec<_> = triples
        .iter()
        .filter(|t| !completed.contains(&t.id.to_string()))
        .collect();
    eprintln!(
        "Scoring {} of {} passages...",
        remaining.len(),
        triples.len()
    );

    let prefix = server.scoring_prefix().map_err(EngineError::from)?;
    let errors = run_checkpointed(&remaining, args.parallel, file, |triple| {
        server
            .score_passage(&prefix, &triple.passage, &triple.id)
            .map_err(|e| e.to_string())
    })?;
    report_errors(&errors)?;

    if let Some(n) = args.sanity_check {
        print_salience_sanity_check(&load_jsonl::<PassageSalience>(&checkpoint)?, n);
    }
    consolidate_jsonl::<PassageSalience>(&checkpoint, &args.output)
}

fn evaluate_over_http<B: AnswerBackend>(
    backend: &B,
    args: &EvaluateArgs,
) -> Result<(), EngineError> {
    use engram_experiment_1::evaluation::evaluate_with_backend;

    let checkpoint = args.output.with_extension("jsonl");
    let file = open_checkpoint(&checkpoint, args.force)?;
    let completed: HashSet<String> = load_jsonl::<EvaluationResult>(&checkpoint)?
        .iter()
        .map(|r| {
            eval_key(
                &r.passage_id.to_string(),
                &r.policy,
                r.compression_ratio,
                r.seed,
            )
        })
        .collect();

    let triples = corpus::load_processed(&args.corpus)?;
    let degraded_content =
        std::fs::read_to_string(&args.degraded).map_err(|e| EngineError::Cli {
            message: format!("failed to read {}: {e}", args.degraded.display()),
        })?;
    let degraded: Vec<DegradedPassage> =
        serde_json::from_str(&degraded_content).map_err(|e| EngineError::Cli {
            message: format!("failed to parse degraded JSON: {e}"),
        })?;
    let triple_map: HashMap<String, &corpus::SquadTriple> =
        triples.iter().map(|t| (t.id.to_string(), t)).collect();

    // Full passages first, then every degraded variant
    let baselines = triples.iter().map(|t| (t, None));
    let variants = degraded
        .iter()
        .filter_map(|d| triple_map.get(&d.id.to_string()).map(|&t| (t, Some(d))));
    let work: Vec<(&corpus::SquadTriple, Option<&DegradedPassage>)> = baselines
        .chain(variants)
        .filter(|(triple, variant)| {
            !completed.contains(&eval_key(
                &triple.id.to_string(),
                &variant.map_or(DegradationPolicy::Salience, |d| d.policy),
                variant.map(|d| d.compression_ratio),
                variant.and_then(|d| d.seed),
            ))
        })
        .collect();
    eprintln!(
        "{} evaluations to run, {} already complete",
        work.len(),
        completed.len()
    );

    let errors = run_checkpointed(&work, args.parallel, file, |&(triple, variant)| {
        evaluate_with_backend(backend, triple, variant).map_err(|e| e.to_string())
    })?;
    report_errors(&errors)?;
    consolidate_jsonl::<EvaluationResult>(&checkpoint, &args.output)
}

fn run_analyze(args: AnalyzeArgs) -> Result<(), EngineError> {
    if already_finished(&args.output.join("summary.txt"), args.force) {
        return Ok(());
    }
    let log = RunLog::start(
        run_log_path_in_dir(&args.output),
        RunPlan {
            step: "analyze",
            models: Vec::new(),
            inputs: vec![args.evaluations.clone()],
            outputs: ["curves.csv", "tests.csv", "summary.txt"]
                .iter()
                .map(|name| args.output.join(name))
                .collect(),
            settings: serde_json::json!({ "force": args.force }),
        },
    )?;
    recorded(log, || analyze_evaluations(&args))
}

fn analyze_evaluations(args: &AnalyzeArgs) -> Result<(), EngineError> {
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

    // Convexity test on each salience-ordered curve
    let convexity: Vec<_> = curves
        .iter()
        .filter(|c| !c.policy.is_random() && c.policy != DegradationPolicy::InverseSalience)
        .filter_map(|curve| {
            let points: Vec<(f64, f64)> = curve
                .points
                .iter()
                .map(|p| (f64::from(p.compression_ratio), p.mean_f1))
                .collect();
            Some((curve.policy, analysis::fit_convexity(&points).ok()?))
        })
        .collect();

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
        &convexity,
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
