# 2026-12-28: surprise against simple word rules, Gemma 4 answering

Reported as Phase 6 of [`EXPERIMENT_NOTES.md`](../../EXPERIMENT_NOTES.md). Record written 2026-12-28, the same day.

## Plan

No plan was committed before the run. **The question was added after the [whole-word run's](../2026-12-28-gemma-whole-words/record.md) results had been seen.** Those results showed that dropping the least surprising words first keeps fewer, longer words, so a rule such as "drop short, common words first" might do as well. Two rules that need no model were added to test that:

- **Most common first:** drop words in order of how many of the corpus's distinct passages contain them, ignoring case and surrounding punctuation; ties go shortest first.
- **Shortest first:** drop words by length alone.

The two rules were fixed before any result for them was seen. Their comparison with surprise was not planned when the whole-word run began.

## What ran

| Item | Value |
|---|---|
| Code commit | The run used a binary built from an uncommitted tree; the code was committed as `22bd037` thirty seconds after the run ended. On 2026-12-28 the current code rebuilt the run's `degraded.json` byte for byte. The binary is saved in the run folder, sha256 in [`raw-files.sha256`](../raw-files.sha256). |
| Times | 14:21 to 14:24-06:00 |
| Model, server, answering | as the whole-word run |
| Word counts | from all 973 distinct passages of the 1,000-question corpus (`--word-count-corpus data/processed/corpus.json`). No questions or answers were used. |
| Sample | the same 250 passages and scores as the whole-word run (identical `corpus.json` and `salience.json`) |
| Reuse | the 4,250 evaluations of the whole-word run were reused unchanged; 1,000 new evaluations were run for the two rules |

`small_250_simple_rules/run.sh`, with paths shortened:

```bash
engram-experiment-1 degrade --model llama-server:… --corpus corpus.json --word-count-corpus data/processed/corpus.json --salience salience.json --ratios 0.25,0.5 --policies salience,random,word-salience,word-random,word-common,word-short --output degraded.json
engram-experiment-1 evaluate --model llama-server:… --parallel 4 --corpus corpus.json --degraded degraded.json --output evaluations.json
engram-experiment-1 analyze --evaluations evaluations.json --output analysis
```

## Results

From [`figures-2026-12-28.txt`](../figures-2026-12-28.txt). Shares of the full-text score (0.839):

| Words dropped first | 25% removed | 50% removed |
|---|---|---|
| Most common | 97.9% | 73.7% |
| Shortest | 91.1% | 63.2% |
| Least surprising | 81.0% | 54.4% |
| Random | 78.9% | 46.5% |

| Margin, points [bootstrap 95% interval] | 25% removed | 50% removed |
|---|---|---|
| Surprise over most common first | -16.9 [-22.0, -11.9] | -19.3 [-26.0, -12.6] |
| Surprise over shortest first | -10.0 [-16.0, -4.2] | -8.7 [-16.6, -0.7] |
| Most common first over random | +19.0 [15.5, 22.5] | +27.2 [21.4, 33.0] |

Whole answers survived in 69.6% (25%) and 49.6% (50%) of passages under most common first, against 52.4% and 28.8% under surprise. All word policies kept the same share of tokens to within 0.3 points; the simple rules kept more characters, because they keep longer words.

## Limits

- SQuAD answers are mostly names, numbers and noun phrases, which are rare words, so part of the gain may be specific to this kind of question.
- The word counts came from this corpus; other text would need its own counts or a general word list.
- One scoring model and framing; surprise and commonness were not combined.
