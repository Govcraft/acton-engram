# 2026-03-31: reconstruction prompt with markers, GLM-4.7-flash answering

**Not reported in [`EXPERIMENT_NOTES.md`](../../EXPERIMENT_NOTES.md) until 2026-12-28.** These runs finished after the notes were written and were never written up. Record written 2026-12-28 from the code history and raw files.

## Plan

No written plan. The notes' open questions 1 and 2 proposed telling the model what decay removes, and turning GLM's thinking back on with a larger budget. Commit `254fe97` (2026-03-31T14:04-05:00) added both, as two conditions on the [markers](../2026-03-30-glm-gap-markers/record.md) passages:

1. **Reconstruction prompt:** markers, plus a prompt explaining that decay removed predictable tokens and kept names, numbers and rare words.
2. **Reconstruction prompt with thinking:** the same, with `think: true`, eight requests at once.

## What ran

| Item | Value |
|---|---|
| Code commit | Not recorded. Condition 1 finished at 17:57-05:00, after `254fe97`. Condition 2 needs `--parallel` from `d96c921` (18:12-05:00), and its last row was written at 19:38-05:00. |
| Command | `task reconstruction-experiment EVAL_MODEL=ollama:glm-4.7-flash` |
| Input | `results/degraded/degraded_markers.json` |
| Model and settings | Untagged `glm-4.7-flash`, digest and quantization **unknown**, temperature 0, at most 20 answer tokens; condition 2 with thinking on and at most 2,068 tokens |
| Prompt | `PromptMode::Reconstruction` in `src/ollama_runtime.rs`, unchanged since: "The following text is a degraded memory trace. Underscores (_) mark positions where content has been lost through decay. The decay process preferentially removed predictable, low-information tokens (articles, prepositions, common continuations). The surviving tokens are the high-information skeleton — proper nouns, numbers, specific terms, and surprising words were preferentially preserved. Reconstruct the full meaning from this skeleton, then answer the question with a short answer." followed by `Memory trace:`, the question and `Answer:` |

## What happened

- Condition 1 finished all 26,000 evaluations.
- Condition 2 stopped after 227 evaluations, all on the full text, with no degraded passage answered. Why it stopped was not recorded. Its mean F1 on those 227 was 0.765. With thinking on, the code raised the token limit from 20 to 2,068.

## Outputs

`results/evaluations/evaluations_recon_ollama_glm_4_7_flash.json`, `results/analysis_recon_ollama_glm_4_7_flash/`, and the partial `results/evaluations/evaluations_recon_think_ollama_glm_4_7_flash.jsonl`.

## Results

From [`figures-2026-12-28.txt`](../figures-2026-12-28.txt). Condition 1, full-text F1 0.787 (lower than the markers prompt's 0.821):

| Removed | 10% | 25% | 50% | 75% | 90% |
|---|---|---|---|---|---|
| Salience, share of full text | 94.5% | 82.7% | 56.3% | 32.3% | 21.4% |
| Markers prompt, for comparison | 95.3% | 86.9% | 61.4% | 34.1% | 22.2% |
| Salience over random | +4.7 [2.7, 6.8] | +8.0 [5.3, 10.8] | +6.1 [3.0, 9.1] | +3.1 [0.7, 5.4] | -0.3 [-2.2, 1.6] |

The reconstruction prompt did worse than the shorter markers prompt at every level, and lowered the full-text score too. It did widen the margin of salience over random at light removal.

## Limits

- One prompt wording was tried. Its sentence about what decay keeps is also an instruction to guess, which may cost accuracy on the full text.
- The thinking condition says nothing about thinking, because no degraded passage was answered.
