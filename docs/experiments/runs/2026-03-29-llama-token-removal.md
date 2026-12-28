# 2026-03-29: token removal, Llama 3.1 8B scoring and answering

Reported as Phase 1 of [`EXPERIMENT_NOTES.md`](../../../EXPERIMENT_NOTES.md). Record written 2026-12-28 from the code history and raw files.

## Plan

The plan is the design document [`experiment_one.md`](../../../experiment_one.md), committed in `f8db0b9` at 2026-03-29T02:08-05:00, before the corpus was prepared (02:33-05:00). It fixed:

- **Question:** does removing the least surprising tokens first keep more question-answering performance than random removal?
- **Comparison:** salience order, random order (three seeds) and inverse salience order, at 10, 25, 50, 75 and 90% of tokens removed, on F1 against the SQuAD answer. Paired t-tests per removal level. A linear and a quadratic fit to the salience curve, compared by AIC, to test for a plateau-then-cliff shape.
- **Sample:** 1,000 answerable SQuAD 2.0 training questions, drawn with seed 42.
- **Success criteria:** listed at the end of the design document. One of them, "at least 85% of baseline F1 at 50% removal", had no stated basis; see the corrections below.

Not fixed in advance: the size of a difference that would matter, and what to do if the curve was linear.

## What ran

| Item | Value |
|---|---|
| Code commit | Not recorded. The smoke run (13:02-05:00) and the scoring (finished 13:52-05:00) came after `7f591c6` (12:59-05:00), the last commit before them. Whether the tree had uncommitted changes is unknown. |
| Binary sha256 | unknown |
| Commands | `task prepare`, `task salience`, `task degrade`, `task evaluate`, `task analyze` in [`Taskfile.yml`](../../../Taskfile.yml) at that commit |
| Times | corpus 2026-03-29T02:33-05:00; scores finished 13:52-05:00; answers finished 19:42-05:00 (file times; start times not recorded) |
| Hardware | 24-core CPU, 128 GB RAM, NVIDIA RTX PRO 5000 Blackwell laptop GPU with 24 GB, per the design document |
| Model | `meta-llama/Llama-3.1-8B-Instruct` from the Hugging Face Hub, through candle. Revision not recorded; the weights are no longer on the computer. The tokenizer fetched on 2026-12-28 to rebuild the degraded files came from revision `0e9e39f249a16976918f6564b8830bc894c89659`. |
| Precision | Run with `--quantization q8-0`, but the code maps `q8-0` to BF16, so the model ran unquantized in BF16. Earlier write-ups that call it 8-bit are wrong. |
| Scoring | Surprisal of each token of the bare passage, no chat template. The first token is given the maximum score so it is never removed. `src/salience.rs` and `src/candle_runtime.rs` at the commit. |
| Answering | Greedy decoding (argmax), at most 20 new tokens, Llama 3 chat format. Prompt: `format_prompt` in `src/evaluation.rs` at the commit, quoted below. |
| Dataset | SQuAD 2.0 `train-v2.0.json`, sha256 `68dcfbb971bd3e96d5b46c7177b16c1a4e7d4bdef19fb204502738552dede002` |
| Sample | `data/processed/corpus.json`, sha256 `bdf74b47…`, from `prepare --sample-size 1000 --seed 42` |
| Seeds | 42 for the corpus. Three random orders per passage (`--random-seeds 3`), each seeded by `passage_seed(passage ID, 0..2)` in `src/degradation.rs`; the seed is saved in every row. |

Prompt, with the context and question filled in:

```text
<|begin_of_text|><|start_header_id|>user<|end_header_id|>

Given the following context, answer the question with a short answer.

Context: {context}

Question: {question}

Answer:<|eot_id|><|start_header_id|>assistant<|end_header_id|>

```

A 10-passage smoke run (`*_smoke.*` files) ran first, at 13:02-13:06-05:00.

## Outputs

`data/processed/corpus.json`, `results/salience_scores/salience.json`, `results/degraded/degraded.json`, `results/evaluations/evaluations.json`, `results/analysis/`. Checksums in [`raw-files.sha256`](../raw-files.sha256).

## Repeated on 2026-12-28

- `prepare --sample-size 1000 --seed 42` rebuilt `corpus.json` byte for byte.
- `degrade` from the saved scores rebuilt `degraded.json` with the same tokens removed and the same text in all 25,000 rows. The answer-survival flag differed in 338 rows, because the check was fixed in between. The rebuilt file is `results/degraded/regenerated_2026-12-28/degraded.json`.
- Scoring and answering were not repeated: the weights are gone and the revision was not recorded.

The commands, run from the repository root with the binary built from `328a8a2`:

```bash
engram-experiment-1 prepare --sample-size 1000 --seed 42 --output <scratch>/corpus.json
engram-experiment-1 degrade --model meta-llama/Llama-3.1-8B-Instruct --corpus data/processed/corpus.json \
  --salience results/salience_scores/salience.json --output results/degraded/regenerated_2026-12-28/degraded.json
engram-experiment-1 degrade --model meta-llama/Llama-3.1-8B-Instruct --corpus data/processed/corpus.json \
  --salience results/salience_scores/salience.json --gap-mode markers \
  --output results/degraded/regenerated_2026-12-28/degraded_markers.json
```

`degrade` downloads only the tokenizer, which needs access to the gated Llama repository.

## Results

From [`figures-2026-12-28.txt`](../figures-2026-12-28.txt). Full-text F1 was 0.752. Salience order over random order, in points of the full-text score, with a bootstrap 95% interval over passages:

| Removed | 10% | 25% | 50% | 75% | 90% |
|---|---|---|---|---|---|
| Salience, share of full text | 88.2% | 75.7% | 51.2% | 26.1% | 15.8% |
| Random, share of full text | 89.0% | 71.8% | 44.4% | 22.8% | 15.5% |
| Salience over random | -0.8 [-3.0, 1.5] | +4.0 [1.0, 6.9] | +6.9 [3.9, 10.1] | +3.3 [0.8, 5.6] | +0.3 [-1.4, 2.1] |

The AIC comparison did not favour a quadratic (ΔAIC = -1.4), so the salience curve showed no plateau.

## Limits

- One model both scored and answered, so it may favour tokens it already finds informative.
- SQuAD answers are short spans, mostly names, numbers and noun phrases.
- The 85% criterion and the convexity test were the planned measures; neither was justified by prior work.

## Corrections

- **2026-12-28.** The pipeline's `summary.txt` and `curves.csv` label the share of the full-text score as `F1` (and its spread as `std`), while `EM` is the raw rate. The figures above use the raw files and say which is which.
- **2026-12-28.** The answer-survival check compared SQuAD's character offsets with token byte offsets. With the fixed check, the survival split in the notes barely moves: F1 0.659 when the whole answer survived (n = 1,248) against 0.296 when it did not (n = 3,752), where the notes have 0.66 (n = 1,234) and 0.30.
