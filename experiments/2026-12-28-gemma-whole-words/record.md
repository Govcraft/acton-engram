# 2026-12-28: whole-word removal, Gemma 4 scoring and answering

Reported as Phase 5 of [`EXPERIMENT_NOTES.md`](../../EXPERIMENT_NOTES.md). Record written 2026-12-28, the same day, from the run folder, the code history and the conversation that set the run up.

## Plan

No plan was committed before the run. In conversation on 2026-12-28, the question was set as: token removal breaks names and numbers into pieces, so if whole words are kept or dropped together, is word-level surprise a useful order for dropping them? Gemma 4, already running locally, would both score and answer. The planned design was the earlier one: all 1,000 passages, five removal levels, and five policies (token salience, token random, word salience as the sum of a word's token surprisals, word salience as their mean, and word random). The judging rule, recorded in project memory the same day, was the margin over random removal at the same length, not the design document's 85% hurdle, which Roland judged to have no basis. Whether that rule was set before or after the first results were seen was not recorded.

## Changes of plan

1. **Trial first.** A 20-passage trial (the first 20 passages of the corpus) ran at 12:29 to 12:34-06:00, and its results were seen before the full run.
2. **Bare text replaced by a framing.** Scored as bare text, passages came out at about 9 nats per token on this chat-tuned model. Each passage was instead scored as the model's reply to "Write a paragraph from a Wikipedia article." (about 3.4 nats per token). The trial already used this framing.
3. **Full run stopped.** Scoring of the full run started at 12:35-06:00 and was stopped at 13:36-06:00 with 686 of 1,000 passages scored, because the owner did not want to wait. No degraded passage of the full design was answered.
4. **Sample cut to 250 and two levels.** A new run used 250 passages drawn at random from the 686, leaving out the 20 trial passages, at 25% and 50% removal only. The word-mean policy was dropped. These cuts were made for time, before any result of the full design existed.

## What ran

| Item | Value |
|---|---|
| Code commit | `970ff10` (in `commit.txt`). The binary used is saved in the run folder; its sha256 is in [`raw-files.sha256`](../raw-files.sha256). |
| Commands | `run.sh` in the run folder, and `small_250/run.sh` for the 250-passage run. Both are listed below with paths shortened. |
| Times | trial 12:29 to 12:34; full scoring 12:35 to 13:36 (stopped); 250-passage run 13:55 to 14:12, all -06:00 |
| Hardware | the same laptop GPU as the 2026-03 runs |
| Model | `gemma-4-26B-A4B-it-UD-Q4_K_M.gguf`, sha256 `f2c28b3dc4776931ac6f879e11f203dec637ea0f14267a86ec8f6165f63f293f` (in `inputs.sha256`). Instruction-tuned, Q4_K_M. The file name follows Unsloth's naming; where it was downloaded from was not recorded. |
| Server | llama.cpp `llama-server`, version string `1.1.1-dev (build 0, commit unknown)`, binary sha256 `24797a9c993b68c681cbd1b891abf248ec702b8bda2041d65b630c2df3f5397c`. Running since 2026-12-27T16:38-06:00 for other work and not restarted during the runs. |
| Server settings | `-ngl 99 -c 131072 -np 6 --kv-unified --reasoning off --jinja --top-k 64`; a chat template file (sha256 `f569559d8868b12e484924833f021d644f0c26445d759437df62a5b9b174d3a2`) from another project; a LoRA adapter loaded at scale 0, so not applied; a vision projector loaded on the CPU. |
| Scoring | For each token, a `/completion` request forced that token with a logit bias and read back its log-probability (`forced_logprob` in `src/llama_server_runtime.rs`). For eight candidate tokens at one position, forced and unforced values matched to four decimals. Four requests at once. The first token keeps the maximum score. |
| Answering | `/v1/chat/completions`, temperature 0, at most 20 tokens, the standard prompt from `build_prompt` in `src/ollama_runtime.rs`, four requests at once |
| Dataset | the 2026-03 corpus, sha256 `bdf74b47…` |
| Sample | `small_250/corpus.json`, redrawn exactly by [`draw_gemma_sample.py`](../../scripts/verify/draw_gemma_sample.py) with seed 20261228 |
| Seeds | three random orders per passage, seeded from the passage ID as in the 2026-03 runs |

`run.sh`, full run (stopped during scoring):

```bash
sha256sum <model file> data/processed/corpus.json > inputs.sha256
engram-experiment-1 salience --model llama-server:http://127.0.0.1:18892 --parallel 4 --corpus data/processed/corpus.json --output salience.json
engram-experiment-1 degrade --model llama-server:… --corpus … --salience salience.json --policies salience,random,word-salience,word-mean-salience,word-random --output degraded.json
engram-experiment-1 evaluate --model llama-server:… --parallel 4 --corpus … --degraded degraded.json --output evaluations.json
engram-experiment-1 analyze --evaluations evaluations.json --output analysis
```

`small_250/run.sh`:

```bash
engram-experiment-1 degrade --model llama-server:… --corpus small_250/corpus.json --salience small_250/salience.json --ratios 0.25,0.5 --policies salience,random,word-salience,word-random --output small_250/degraded.json
engram-experiment-1 evaluate --model llama-server:… --parallel 4 --corpus small_250/corpus.json --degraded small_250/degraded.json --output small_250/evaluations.json
engram-experiment-1 analyze --evaluations small_250/evaluations.json --output small_250/analysis
```

`small_250/salience.json` holds the 250 passages' rows copied unchanged from the stopped run's `salience.jsonl`.

## Outputs

`results/gemma4_26b_a4b_q4km_word_level/`: `smoke/` (the trial), `salience.jsonl` (686 scored passages), `small_250/`. On 2026-12-28, `degrade` with the current code rebuilt `small_250/degraded.json` byte for byte.

Answers were not repeated. With four requests sharing one server, llama.cpp batches them together, and batching can change results slightly even at temperature 0.

## Results

From [`figures-2026-12-28.txt`](../figures-2026-12-28.txt). Full-text F1 0.839. Shares of the full-text score:

| Policy | 25% removed | 50% removed |
|---|---|---|
| Whole words, least surprising first | 81.0% | 54.4% |
| Whole words, random | 78.9% | 46.5% |
| Tokens, least surprising first | 72.6% | 47.5% |
| Tokens, random | 75.6% | 43.1% |

| Margin, points [bootstrap 95% interval] | 25% removed | 50% removed |
|---|---|---|
| Whole words: surprise over random | +2.1 [-2.7, 6.9] | +7.9 [1.4, 14.5] |
| Tokens: surprise over random | -3.0 [-8.8, 2.6] | +4.5 [-1.2, 10.2] |
| Surprise: whole words over tokens | +8.4 [2.1, 14.7] | +6.9 [0.2, 13.6] |

These match the notes to within 0.6 points at each interval end. The last interval at 50% lies across zero in the notes (-0.1) and just above it here (0.2): it depends on the bootstrap draw, and should be read as touching zero.

## Limits

- 250 passages, two removal levels, one model and one framing for scoring.
- The intervals are not adjusted for several comparisons.
- Surprise was not compared with simpler cues here; the [next run](../2026-12-28-gemma-simple-rules/record.md) does that.
