use std::path::PathBuf;

use clap::{Parser, Subcommand, Args};

use engram_experiment_1::corpus;
use engram_experiment_1::error::EngineError;
use engram_experiment_1::salience::Quantization;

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
    #[arg(long, default_value_t = 5)]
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
    #[arg(long, default_value_t = 50)]
    max_tokens: usize,

    /// Batch size for GPU inference
    #[arg(long, default_value_t = 4)]
    batch_size: usize,

    /// Force overwrite of existing output
    #[arg(long)]
    force: bool,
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

    if args.output.exists() && !args.force {
        eprintln!(
            "Output already exists: {}. Use --force to overwrite.",
            args.output.display()
        );
        return Ok(());
    }

    eprintln!("Loading corpus from {}...", args.corpus.display());
    let triples = corpus::load_processed(&args.corpus)?;
    eprintln!("Loaded {} passages", triples.len());

    eprintln!("Selecting device...");
    let device = candle_runtime::select_device().map_err(EngineError::from)?;
    eprintln!("Using device: {:?}", device);

    eprintln!(
        "Loading model {} ({:?})...",
        args.model, args.quantization
    );
    let mut model =
        CandleLlama::load(&args.model, args.quantization, device, true).map_err(EngineError::from)?;
    eprintln!("Model loaded.");

    eprintln!("Loading tokenizer...");
    let tokenizer = HfTokenizer::load(&args.model).map_err(EngineError::from)?;
    eprintln!("Tokenizer loaded.");

    let pb = ProgressBar::new(triples.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})")
            .unwrap_or(ProgressStyle::default_bar())
            .progress_chars("#>-"),
    );

    let mut results = Vec::with_capacity(triples.len());

    for triple in &triples {
        let tokens = salience::compute_salience(
            &mut model,
            &tokenizer,
            &triple.passage,
            &triple.id,
        )
        .map_err(EngineError::from)?;

        results.push(PassageSalience {
            id: triple.id.clone(),
            tokens,
        });

        pb.inc(1);
    }

    pb.finish_with_message("done");

    // Sanity check: print color-coded tokens for first N passages
    if let Some(n) = args.sanity_check {
        print_salience_sanity_check(&results, n);
    }

    eprintln!("Saving salience scores to {}...", args.output.display());
    salience::save_salience_results(&results, &args.output).map_err(EngineError::from)?;
    eprintln!("Done. {} passages scored.", results.len());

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
        let answer_len = triple.answer.len();

        for &policy in &policies {
            for &ratio in &ratios {
                if policy == DegradationPolicy::Random {
                    for seed_idx in 0..args.random_seeds as u64 {
                        let seed = degradation::passage_seed(&sal.id, seed_idx);
                        let degraded = degradation::apply_degradation_with_tokenizer(
                            sal,
                            policy,
                            ratio,
                            triple.answer_start,
                            answer_len,
                            Some(seed),
                            &tokenizer,
                        )
                        .map_err(EngineError::from)?;
                        all_degraded.push(degraded);
                    }
                } else {
                    let degraded = degradation::apply_degradation_with_tokenizer(
                        sal,
                        policy,
                        ratio,
                        triple.answer_start,
                        answer_len,
                        None,
                        &tokenizer,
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

fn run_evaluate(args: EvaluateArgs) -> Result<(), EngineError> {
    use engram_experiment_1::candle_runtime::{self, CandleLlama, HfTokenizer};
    use engram_experiment_1::degradation::DegradedPassage;
    use engram_experiment_1::evaluation::{
        self, EvaluationConfig, EvaluationResult,
    };
    use indicatif::{ProgressBar, ProgressStyle};

    if args.output.exists() && !args.force {
        eprintln!(
            "Output already exists: {}. Use --force to overwrite.",
            args.output.display()
        );
        return Ok(());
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

    eprintln!("Selecting device...");
    let device = candle_runtime::select_device().map_err(EngineError::from)?;
    eprintln!("Using device: {:?}", device);

    eprintln!(
        "Loading model {} ({:?})...",
        args.model, args.quantization
    );
    let mut model =
        CandleLlama::load(&args.model, args.quantization, device, false).map_err(EngineError::from)?;
    eprintln!("Model loaded.");

    eprintln!("Loading tokenizer...");
    let tokenizer = HfTokenizer::load(&args.model).map_err(EngineError::from)?;
    eprintln!("Tokenizer loaded.");

    let config = EvaluationConfig {
        max_tokens: args.max_tokens,
        temperature: 0.0,
    };

    let total_evals = triples.len() + degraded.len(); // baselines + degraded
    let pb = ProgressBar::new(total_evals as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} ({eta})")
            .unwrap_or(ProgressStyle::default_bar())
            .progress_chars("#>-"),
    );

    let mut results: Vec<EvaluationResult> = Vec::with_capacity(total_evals);

    // Run baselines (undegraded passages)
    eprintln!("Evaluating {} baselines...", triples.len());
    for triple in &triples {
        let result = evaluation::evaluate_baseline(&mut model, &tokenizer, triple, &config)
            .map_err(EngineError::from)?;
        results.push(result);
        pb.inc(1);
    }

    // Run degraded evaluations
    eprintln!("Evaluating {} degraded passages...", degraded.len());
    for deg in &degraded {
        let id_str = deg.id.to_string();
        let Some(triple) = triple_map.get(&id_str) else {
            tracing::warn!("No triple found for passage {id_str}, skipping");
            pb.inc(1);
            continue;
        };

        let result = evaluation::evaluate_single(&mut model, &tokenizer, deg, triple, &config)
            .map_err(EngineError::from)?;
        results.push(result);
        pb.inc(1);
    }

    pb.finish_with_message("done");

    eprintln!("Saving {} evaluation results to {}...", results.len(), args.output.display());
    evaluation::save_evaluation_results(&results, &args.output).map_err(EngineError::from)?;
    eprintln!("Done.");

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
