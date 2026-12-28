# Experiment 1: Salience-Ordered Degradation of Memory Traces

## Purpose

Demonstrate empirically that differential decay — removing tokens by ascending salience — preserves task-relevant information significantly better than random removal, and that the energy landscape mechanism is specifically responsible for this preservation.

This is the foundational experiment for the engram memory model. If salience-ordered degradation produces a convex performance curve (flat through aggressive compression, sharp drop at the end) while random degradation produces a roughly linear decline, the energy landscape is doing real work. If both curves are linear, the landscape is decorative and the model's advantages are limited to the already-proven theoretical properties (storage bounds, encoding cost).

## Background

### The Engram as a Memory Primitive

Current AI agent memory systems — RAG, vector stores, knowledge graphs, Zettelkasten-inspired systems like A-Mem — treat memory as a storage-and-retrieval problem. Information is encoded into a persistent store (embedding index, graph database, document store), and recalled through search (similarity lookup, graph traversal, keyword match). Encoding is assumed to be cheap. Storage is assumed to be permanent. Forgetting, when it exists, is an engineered garbage-collection policy bolted on after the fact.

The engram model inverts these assumptions. Drawing from neuroscience — where an engram is the hypothetical physical trace of a memory in neural tissue — it proposes a single memory primitive with the following properties:

**An engram is a binding event across typed channels.** When an agent experiences something, multiple input channels (perception, internal instrumentation, action outputs) co-fire. If the combined activation is sufficiently salient, an engram forms — a record of that co-firing, anchored to the channels that produced it. The mathematical formalization is a tensor product across channel states: $E = c_1 \otimes c_2 \otimes \cdots \otimes c_n$.

**Salience determines formation.** Engram creation is work that competes for compute with the agent's primary task. Not every experience forms an engram. The formation threshold is governed by information-theoretic surprise — the divergence between what the agent expected and what it observed. Routine events have low salience and may not be encoded at all. Anomalies, failures, and novel patterns have high salience and are encoded with rich channel data and long initial time-to-live (TTL).

**Every engram is mortal.** There is no permanent storage. Every engram has a future date on which it ceases to exist. The only thing that extends that date is reinforcement — the engram activating and contributing useful work during recall. Forgetting is the default. Persistence is earned. This inverts the standard assumption where storage is permanent and forgetting must be engineered.

**A heartbeat drives all dynamics.** A single clock tick — the heartbeat — wakes every engram on each cycle. Each engram inspects its inputs, evaluates its thresholds against the current state, and either activates (its thresholds are met), stays dormant, or dies (its TTL has expired). This single mechanism unifies three recall modes that the literature treats as separate systems:
- *Passive recall:* current inputs pattern-match against stored channel bindings and trigger activation. The memory imposes itself.
- *Directed recall:* the agent injects a probe signal into the input channels. Engrams whose thresholds match the probe activate. The agent stimulates its memory and sees what wakes up.
- *Prospective recall:* an engram has a future-facing activation threshold ("fire when condition X is met"). It evaluates this threshold on every heartbeat like any other engram.

All three are the same operation — inner product with thresholding — differentiated only by the source and timing of the input signal.

**Encoding is either free or cheap.** Under normal operation, memories settle passively into the energy landscape defined by the existing engram population. The landscape is already being evaluated every heartbeat (for recall), so new experiences participating in that evaluation costs near-zero marginal compute. Their components either find deep energy basins (high surprise, high association density with existing engrams, high proven utility) and crystallize into durable engrams, or sit at shallow energy levels and evaporate. Only under urgency does the agent spend extra compute to force-settle a memory immediately — running the landscape dynamics forward in fast-forward, which is numerical computation (inner products, threshold comparisons), not LLM inference.

**Recall is reconstruction, not retrieval, and it's free.** When engrams activate, their surviving skeletons — the high-salience components that outlasted differential decay — enter the agent's context. Because the agent operates with an LLM under the hood, reconstruction is not a separate process. The LLM naturally infers what it needs from sparse, high-salience cues as part of its normal reasoning. No reconstruction module. No separate generation call. The agent's primary inference pass absorbs reconstruction at zero marginal cost.

**The primitive is self-consistent at every scale.** There is no hidden "permanent layer" beneath the engrams. A database record is an engram maintained by an infrastructure actor. A backup is a reinforcement operation. A hard drive is a slow-ticking engram with a TTL measured in years. The difference between a fleeting thought and archival storage is not a difference in kind — it is a difference in TTL, reinforcement frequency, and the amount of work some actor is willing to do to keep the thing alive.

### Theoretical Properties Already Established

Several properties of the engram model are provable without empirical validation:

**Bounded steady-state memory population.** Because every engram is mortal and forgetting is the default, the engram population is a birth-death process. Under standard ergodicity conditions (net decay rate exceeds net reinforcement rate), the steady-state population converges to $N_{ss} = \mu / \lambda_{\text{net}}$. No current system provides an intrinsic storage bound — all require exogenous eviction policies.

**Near-zero marginal encoding cost.** Passive settling amortizes encoding across heartbeat cycles already being performed for recall. The marginal cost of a new experience is its participation in inner products that are already being computed.

**Optimal false-activation control.** Heartbeat-driven threshold activation can be formalized as a Neyman-Pearson hypothesis test, yielding optimal thresholds for any desired false-positive rate. Current similarity-search systems always return top-$k$ regardless of whether any result is actually relevant.

**Reduced architectural complexity.** Current systems require separate subsystems for encoding, retrieval, forgetting, consolidation, and garbage collection. The engram model uses one primitive and one operation. Everything else is parameterization.

### What Remains to Be Proven Empirically

The theoretical advantages hold regardless of whether the energy landscape produces good compressions in practice. What requires empirical validation is whether differential decay — the mechanism by which the landscape strips memories down to high-salience skeletons — actually preserves the information an agent needs for downstream tasks. If salience (as measured by token-level surprise) correlates with task-relevance, the model is both theoretically and practically superior. If it doesn't, the model remains theoretically cleaner but the differential decay mechanism is decorative rather than functional.

This experiment tests that question directly.

## Hypothesis

**Primary:** Salience-ordered token retention preserves task performance at compression ratios where random retention degrades significantly. Specifically, at 50% token removal, salience-ordered skeletons will achieve ≥90% of full-context task performance while random skeletons will fall below 75%.

**Secondary:** Inverse-salience ordering (removing the *most* surprising tokens first) will produce the worst performance curve of all three policies, confirming that it is specifically high-surprise tokens that carry task-relevant information, not merely that any systematic ordering outperforms random.

**Tertiary:** The performance curve for salience-ordered degradation is convex (concave-down), indicating that the first tokens removed contribute negligibly to task performance. The inflection point of this curve characterizes the effective compression limit of the engram model.

## Hardware

- CPU: 24 cores
- RAM: 128 GB
- GPU: NVIDIA RTX PRO 5000 (Blackwell), 24 GB VRAM
- All computation local. No API calls.

## Corpus

### Dataset: SQuAD 2.0

SQuAD 2.0 provides passage-question-answer triples where the passage is a paragraph of Wikipedia text, the question targets specific information within that passage, and the answer is an extractive span from the passage (or unanswerable, which we filter out).

Why SQuAD:
- Ground-truth answers enable automatic scoring without human evaluation.
- Questions target specific factual content within the passage, so degradation directly tests whether the salience function preserves the tokens the task requires.
- Large enough corpus (100k+ answerable questions) to produce statistically significant results.
- Well-understood baseline performance characteristics across model sizes.

Download: https://rajpurkar.github.io/SQuAD-explorer/

Use only the answerable subset (questions that have extractive answers in the passage). Filter out unanswerable questions — they test a different capability (knowing when you *don't* know) that isn't relevant here.

### Corpus Preparation

From the raw SQuAD JSON, extract triples of `(passage, question, answer)`. Each passage is a "memory." Each question is a "downstream task" that tests whether the degraded memory still supports correct recall.

Store as a flat JSON array:

```json
[
  {
    "id": "squad_00001",
    "passage": "The full passage text...",
    "question": "What year was...",
    "answer": "1923",
    "answer_start": 142
  }
]
```

`answer_start` is the character offset of the answer span in the original passage. This is useful for analysis — you can check whether the answer tokens specifically survived degradation or were among the removed tokens.

### Corpus Size

For the initial run, use a random sample of 1,000 triples from the answerable subset. This is enough for statistical significance on mean F1 differences. If results are noisy, scale to 5,000. The full corpus is available if needed but compute time scales linearly with corpus size.

## Salience Scoring

### Model

Use a causal language model to compute per-token conditional log-probabilities. The model serves as the "energy landscape evaluator" — its predictions define which tokens are surprising (high information content, deep energy basin) and which are predictable (low information content, shallow basin, safe to decay).

Recommended: **Llama 3.1 8B Instruct**, quantized to Q4_0 or Q8_0.

- Q4_0: ~4.5 GB VRAM. Leaves maximum headroom for the evaluation model.
- Q8_0: ~8.5 GB VRAM. Better logit quality, still fits comfortably.

Use Q8_0 if running salience scoring and evaluation in separate passes (which is recommended — score all passages first, cache results, then run evaluation). Use Q4_0 if you need both models resident simultaneously for any reason.

Obtain weights in safetensors format from Hugging Face (meta-llama/Llama-3.1-8B-Instruct) or use a pre-quantized GGUF via a converter. Candle supports loading safetensors natively.

### The Salience Function

For each passage, run a single forward pass through the model with the passage as input. At each token position $i$, the model produces a probability distribution over the vocabulary. The salience of token $i$ is the **negative log-probability** of the actual token given all preceding tokens:

$$s_i = -\log p(t_i \mid t_1, t_2, \ldots, t_{i-1})$$

Interpretation:
- High $s_i$ → the model did not predict this token → it carries real information → deep energy basin → should survive decay.
- Low $s_i$ → the model predicted this token easily → it is reconstructable from context → shallow energy basin → safe to remove.

### Implementation Details

**Tokenization:** Tokenize the passage using the model's tokenizer (SentencePiece/BPE for Llama). Salience is computed per *subword token*, not per word. When producing degraded passages, removal operates at the subword token level.

**First-token handling:** The first token has no conditioning context, so its log-probability reflects the model's prior rather than passage-specific information. Assign it maximum salience (it always survives) rather than using its raw log-prob, since removing the first token produces degenerate inputs.

**Special tokens:** Exclude BOS/EOS tokens from salience scoring and degradation. They are structural, not content.

**Batching:** Passages vary in length. Batch passages of similar token count together to maximize GPU utilization. With 24 GB VRAM and a Q8_0 8B model, you can process sequences up to ~4096 tokens comfortably. SQuAD passages are typically 100-300 tokens, so memory is not a concern. Batch size of 8-16 passages should saturate the GPU.

**Caching:** Write salience scores to disk as `Vec<(token_id, token_string, salience_score)>` per passage. This is the most expensive local computation and should not be repeated.

### Output

For each passage, a JSON file (or entry in a single large JSON file):

```json
{
  "id": "squad_00001",
  "tokens": [
    { "index": 0, "text": "The", "salience": 1.23 },
    { "index": 1, "text": " Norman", "salience": 8.47 },
    { "index": 2, "text": "s", "salience": 3.12 }
  ]
}
```

### Validation

Before proceeding to degradation, sanity-check the salience scores on a handful of passages by visual inspection. You should see:
- Articles ("the", "a", "an") consistently low salience.
- Prepositions and conjunctions ("of", "in", "and") consistently low salience.
- Proper nouns, numbers, and domain-specific terms consistently high salience.
- Verbs of action or state change moderately high salience.

If this pattern doesn't hold, something is wrong with the forward pass or logit extraction.

## Degradation Engine

### Policies

Three token removal policies, applied independently to each passage:

**1. Salience-ordered (the model's prediction):**
Sort tokens by salience ascending. Remove the lowest-salience tokens first. This simulates differential decay — the most predictable, most reconstructable tokens evaporate first, preserving the information-dense skeleton.

**2. Random (the ablation baseline):**
Remove tokens uniformly at random. This tests whether any compression preserves performance or whether it's specifically the salience ordering that matters.

**3. Inverse-salience (the negative control):**
Sort tokens by salience descending. Remove the *highest*-salience tokens first. This should produce the worst results — it removes the most information-dense tokens and preserves the most reconstructable ones. If inverse-salience is worse than random, it confirms directionality: high-surprise tokens are specifically the ones carrying task-relevant information.

### Compression Ratios

Remove tokens at the following percentages: 10%, 25%, 50%, 75%, 90%.

Five ratios × three policies = 15 degraded versions per passage.

Plus the undegraded original = 16 evaluation conditions per passage.

At 1,000 passages: 16,000 evaluation runs total.

### Producing Degraded Text

After removing tokens according to the policy, reconstruct the degraded passage by concatenating the surviving tokens. Use the tokenizer's detokenization to produce clean text from the surviving token IDs.

**Do not insert gap markers.** The claim is that the LLM naturally infers from sparse context. Gap markers (e.g., "[...]" or "_") would provide structural information about where content is missing, which is a crutch that wouldn't exist in the engram model — an agent doesn't know which engrams have decayed, it only sees the ones that survived.

**Whitespace handling:** Subword tokenizers encode leading spaces as part of the token. When you remove a token and concatenate neighbors, the whitespace may become irregular. After concatenation, normalize whitespace (collapse multiple spaces, trim) to avoid confounding the evaluation model with formatting artifacts rather than information loss.

### Determinism

For the random policy, use a fixed seed per passage (e.g., hash of passage ID) so results are reproducible. Run multiple random seeds (3-5) per passage per compression ratio and average the scores to reduce variance.

### Output

For each passage × policy × compression ratio, store:

```json
{
  "id": "squad_00001",
  "policy": "salience",
  "compression_ratio": 0.50,
  "original_token_count": 187,
  "surviving_token_count": 94,
  "degraded_text": "Norman people originally from...",
  "answer_tokens_survived": true
}
```

The `answer_tokens_survived` flag records whether the specific tokens comprising the ground-truth answer span survived degradation. This enables a critical secondary analysis: does the model still answer correctly even when the literal answer tokens have been removed? If yes, the LLM is genuinely reconstructing from context rather than just finding the answer span in the passage. That's direct evidence for the "reconstruction is free" claim.

## Evaluation

### Model

Use the same Llama 3.1 8B Instruct model (or a different local model of similar capability). Since salience scoring and evaluation are separate passes, you don't need both models loaded simultaneously. You can reuse the same model.

However, there is a methodological consideration: if the same model that scored salience also performs evaluation, the experiment might be biased — the model preserves exactly the tokens it finds most informative, then unsurprisingly performs well when those tokens are retained. To control for this:

**Option A (simpler, start here):** Use the same model for both. Accept the potential bias. If results are strong, the bias argument weakens — even if the model preferentially preserves its own informative tokens, the comparison against random and inverse-salience still demonstrates that salience ordering *per that model's information landscape* is meaningful.

**Option B (stronger, if results from A are ambiguous):** Use a different model family for evaluation than for salience scoring. For example, score salience with Llama 3.1 8B, evaluate with Mistral 7B or Qwen 2.5 7B. If salience ordering from model A preserves task performance when evaluated by model B, the landscape generalizes across models, which is a much stronger result.

Start with Option A. Move to Option B if reviewers or your own intuition demands it.

### Prompt Format

Use a minimal prompt that matches the model's instruction format:

```
<|begin_of_text|><|start_header_id|>user<|end_header_id|>

Given the following context, answer the question with a short answer.

Context: {degraded_passage}

Question: {question}

Answer:<|eot_id|><|start_header_id|>assistant<|end_header_id|>
```

Generate with:
- `max_tokens`: 50 (answers are short spans)
- `temperature`: 0.0 (deterministic, no sampling variance)

### Scoring

**Primary metric: Token-level F1.**

This is the standard SQuAD metric. Tokenize both the predicted answer and the ground-truth answer into words (whitespace split, lowercased, punctuation removed). Compute precision, recall, and F1 between the two token sets.

```
precision = |predicted ∩ ground_truth| / |predicted|
recall    = |predicted ∩ ground_truth| / |ground_truth|
f1        = 2 * precision * recall / (precision + recall)
```

F1 is preferred over exact match because degraded context may cause slight rephrasing of correct answers. A response of "in 1923" when the ground truth is "1923" should get partial credit.

**Secondary metric: Exact match.**

Binary — did the predicted answer exactly match the ground truth (after normalization: lowercase, strip articles, strip punctuation, collapse whitespace)? This is stricter and provides a complementary signal.

### Baseline

Run the evaluation once with the full undegraded passage to establish the baseline F1 for this model on this corpus. All degradation results are reported relative to this baseline. If the model achieves 0.72 F1 on full passages, and salience-ordered at 50% removal achieves 0.68 F1, that's 94.4% retention — more meaningful than the raw 0.68.

### Evaluation Throughput

With an 8B model at Q8 on an RTX PRO 5000 Blackwell, expect roughly 40-80 tokens/second for generation (short answers, small batch). Each evaluation is ~200 tokens of context + ~50 tokens of generation. At 16,000 evaluations, budget roughly:

- 16,000 × 250 tokens ≈ 4M tokens total
- At 60 tokens/sec average ≈ ~18 hours

This is tractable for a single run. If too slow, reduce corpus to 500 passages (8,000 evaluations, ~9 hours) for the initial run and scale up once results look promising.

To speed up: evaluation queries are independent and can be batched. With careful KV-cache management in candle, batch sizes of 4-8 should improve throughput significantly.

## Analysis

### Primary Output: The Degradation Curves

Plot mean F1 (y-axis) versus compression ratio (x-axis, as percentage of tokens *removed*) for all three policies on the same chart.

```
Y-axis: Mean F1 (normalized to baseline = 1.0)
X-axis: Tokens removed (0%, 10%, 25%, 50%, 75%, 90%)

Three curves:
  - Salience-ordered (blue)
  - Random (gray)
  - Inverse-salience (red)
```

**Expected result:**

The salience curve stays near 1.0 through 25-50% removal, then drops. The random curve declines roughly linearly. The inverse curve drops sharply from the start. The visual separation between the three curves *is* the result.

### Statistical Tests

For each compression ratio, test whether the mean F1 for salience-ordered is significantly higher than the mean F1 for random using a paired t-test (paired by passage — same passage under different policies). Report p-values and effect sizes (Cohen's d).

Additionally, test whether the salience curve is significantly convex by fitting both a linear model and a quadratic model to the salience F1 data and comparing fits. If the quadratic (with negative leading coefficient) fits significantly better (by AIC or likelihood ratio test), the curve is convex.

### Secondary Analysis: Answer Span Survival

Using the `answer_tokens_survived` flag, split the salience-ordered results into two groups: cases where the answer tokens survived degradation and cases where they did not. Compare F1 between groups.

If F1 remains high even when the literal answer tokens were removed, the LLM is reconstructing the answer from surrounding context — direct evidence that reconstruction is a natural side effect of inference rather than a separate process. This is a distinct and independently publishable finding.

### Tertiary Analysis: Per-Token-Type Salience Distribution

Aggregate salience scores by part-of-speech tag (run a POS tagger over the original passages — this is cheap CPU work, use a Rust POS crate or shell out to a Python script).

Produce a box plot of salience scores grouped by POS tag. The prediction: nouns and numbers have the highest salience, verbs are moderate, determiners/prepositions/conjunctions are lowest. This is a sanity check that the salience function behaves as the model predicts, and it provides interpretable evidence for what the energy landscape is "seeing."

### Tertiary Analysis: Information Bottleneck Comparison

For each passage-question pair, compute the oracle-optimal token retention set: the minimum set of tokens from the passage that, when provided as context, still produces the correct answer. This can be approximated by greedy backward elimination — start with the full passage, remove one token at a time (starting from the lowest-salience), and stop when F1 drops below a threshold.

Compare the oracle-optimal set against the salience-ordered set at the same compression ratio. Overlap between the two measures how close the task-blind salience proxy gets to task-aware optimal compression.

**Note:** This analysis is expensive (requires many forward passes per passage to compute the oracle). Run it on a subsample of 100-200 passages, not the full corpus. This is for the paper's theoretical contribution, not for the primary result.

## Project Structure

```
engram-experiment-1/
├── Cargo.toml
├── README.md
├── data/
│   ├── squad/                  # raw SQuAD JSON
│   └── processed/              # extracted triples
├── src/
│   ├── main.rs                 # CLI entry point, subcommands
│   ├── corpus.rs               # SQuAD loading, filtering, sampling
│   ├── salience.rs             # candle model loading, forward pass, logit extraction
│   ├── degradation.rs          # three removal policies, text reconstruction
│   ├── evaluation.rs           # prompt construction, generation, answer extraction
│   ├── scoring.rs              # F1 and exact-match computation
│   └── analysis.rs             # aggregation, statistics, CSV output
├── results/
│   ├── salience_scores/        # cached per-passage salience data
│   ├── degraded/               # degraded passage variants
│   ├── evaluations/            # raw model outputs
│   └── analysis/               # final CSVs and summary stats
└── scripts/
    └── plot.py                 # matplotlib/plotters script for curves
```

### CLI Subcommands

```bash
# Step 1: Download and prepare corpus
engram-exp1 prepare --dataset squad --sample-size 1000 --seed 42

# Step 2: Score salience (GPU)
engram-exp1 salience --model meta-llama/Llama-3.1-8B-Instruct --quantization q8

# Step 3: Generate degraded passages (CPU, parallel)
engram-exp1 degrade --ratios 0.1,0.25,0.5,0.75,0.9 --policies salience,random,inverse --random-seeds 5

# Step 4: Evaluate (GPU)
engram-exp1 evaluate --model meta-llama/Llama-3.1-8B-Instruct --quantization q8 --batch-size 4

# Step 5: Analyze
engram-exp1 analyze --output results/analysis/
```

Each step is idempotent — it reads from the previous step's output directory and writes to its own. You can rerun any step without rerunning predecessors.

## Dependencies

```toml
[dependencies]
candle-core = "0.9"           # tensor ops, CUDA backend
candle-nn = "0.9"             # neural network layers
candle-transformers = "0.9"   # model architectures (LlamaForCausalLM)
tokenizers = "0.21"           # HuggingFace tokenizers (BPE/SentencePiece)
hf-hub = "0.4"                # download models from HuggingFace Hub

serde = { version = "1", features = ["derive"] }
serde_json = "1"
csv = "1.3"

rayon = "1.10"                # CPU parallelism for degradation
clap = { version = "4", features = ["derive"] }  # CLI
rand = "0.8"                  # random policy, seeded
rand_chacha = "0.3"           # deterministic RNG

indicatif = "0.17"            # progress bars
anyhow = "1"                  # error handling
tracing = "0.1"               # logging
tracing-subscriber = "0.3"
```

Note: pin candle crate versions to whatever is current when you start. The API shifts between releases. Check https://github.com/huggingface/candle for the latest version and any breaking changes to the LLM loading/inference API.

## Candle-Specific Implementation Notes

### Model Loading

```rust
// Pseudocode for the candle loading path
use candle_core::{Device, DType};
use candle_transformers::models::llama::{Llama, LlamaConfig};
use hf_hub::api::sync::Api;

let device = Device::new_cuda(0)?;
let dtype = DType::F16; // or BF16 on Blackwell

let api = Api::new()?;
let repo = api.model("meta-llama/Llama-3.1-8B-Instruct".to_string());
let tokenizer_path = repo.get("tokenizer.json")?;
let config_path = repo.get("config.json")?;
let weight_paths = vec![
    repo.get("model-00001-of-00004.safetensors")?,
    repo.get("model-00002-of-00004.safetensors")?,
    repo.get("model-00003-of-00004.safetensors")?,
    repo.get("model-00004-of-00004.safetensors")?,
];
```

### Logit Extraction for Salience

The key operation: run a forward pass on the tokenized passage, get logits at every position, compute the log-probability of the actual next token.

```rust
// Pseudocode
fn compute_salience(model: &Llama, tokens: &[u32], device: &Device) -> Vec<f32> {
    let input = Tensor::new(tokens, device)?;
    let logits = model.forward(&input, 0)?; // (seq_len, vocab_size)
    
    let log_probs = candle_nn::ops::log_softmax(&logits, 1)?; // softmax over vocab dim
    
    let mut salience = Vec::with_capacity(tokens.len());
    salience.push(f32::MAX); // first token always survives
    
    for i in 1..tokens.len() {
        let token_id = tokens[i] as usize;
        let log_p = log_probs.get(i - 1)?.to_vec1::<f32>()?[token_id];
        salience.push(-log_p); // negative log prob = surprise = salience
    }
    
    salience
}
```

Note: the logit at position `i-1` predicts token `i` in a causal model. Off-by-one errors here will silently corrupt all salience scores. Verify by checking that high-salience tokens are visually surprising and low-salience tokens are visually predictable.

### Generation for Evaluation

For evaluation, you need generation (autoregressive sampling), not just a forward pass. Candle's `candle-transformers` examples include generation loops for Llama. The pattern is:

1. Encode the prompt (context + question).
2. Run forward pass, get logits for the last position.
3. At temperature 0, take argmax.
4. Append the token, repeat until EOS or max_tokens.

Manage the KV cache between generation steps to avoid recomputing attention over the full prompt at each step.

## Success Criteria

The experiment succeeds (supports the engram model) if:

1. **Separation:** At 50% token removal, salience-ordered F1 is statistically significantly higher than random F1 (p < 0.01, paired t-test).

2. **Convexity:** The salience-ordered curve is better fit by a convex function than a linear function (ΔAIC > 10 favoring quadratic).

3. **Directionality:** Inverse-salience F1 is statistically significantly lower than random F1 at 50% removal, confirming that high-surprise tokens specifically carry task-relevant information.

4. **Practical compression:** Salience-ordered retention at 50% removal achieves ≥85% of baseline F1.

The experiment partially succeeds if criteria 1 and 3 hold but 2 and 4 do not — this would indicate that salience ordering helps but the compression achievable before performance loss is limited.

The experiment fails (challenges the engram model's differential decay mechanism) if salience-ordered and random curves are statistically indistinguishable, indicating that LLMs are simply robust to arbitrary token removal and the specific ordering doesn't matter.

> **Note added 2026-12-28.** This document was committed before the first run and is kept as written. Two of its criteria had no stated basis: the ΔAIC > 10 threshold, and the 85% of baseline F1 in criterion 4. Roland judged on 2026-12-28 that a hurdle without a basis is a poor test, so later runs are judged on the margin over random removal at the same length, with an interval. For the record, on the Llama run: criterion 1 held (+6.9 points of the full-text score at 50%, 95% interval 3.9 to 10.1); criterion 2 did not (ΔAIC = -1.4); criterion 3 held narrowly (inverse order 3.6 points below random, interval -6.3 to -0.8); criterion 4 did not (51.2%). The model ran in BF16, not at the `q8-0` the Taskfile names, because the code maps `q8-0` to BF16. See [`docs/experiments/`](docs/experiments/README.md).

## Extensions (Post-Experiment-1)

If Experiment 1 succeeds:

- **Cross-model generalization (Experiment 1b):** Score salience with Llama 8B, evaluate with a different model family (Mistral 7B, Qwen 2.5 7B, Phi-3). If salience ordering transfers across models, the landscape captures something about language structure, not model-specific idiosyncrasies.

- **Multi-pass settling simulation (Experiment 1c):** Instead of single-pass salience scoring, simulate the heartbeat-driven settling process. Run multiple forward passes where each pass recomputes salience on the *surviving* tokens from the previous pass. This models the iterative energy landscape settling we described. Compare the multi-pass skeleton against the single-pass skeleton — does iterative settling produce better compression?

- **Association density (Experiment 1d):** Add a second salience component beyond surprise. For each token, compute its similarity to tokens in other passages in the corpus (association density with existing "memories"). Combine surprise and association density into a composite salience score and test whether the composite outperforms surprise alone.

These extensions each build on Experiment 1's infrastructure and data. They do not require new evaluation machinery — only new salience scoring functions fed into the same degradation-evaluation pipeline.
