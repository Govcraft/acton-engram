# 2026-03-30: gap markers and a degraded-text instruction, GLM-4.7-flash answering

Reported as Phase 3 of [`EXPERIMENT_NOTES.md`](../../EXPERIMENT_NOTES.md). Record written 2026-12-28 from the code history and raw files.

## Plan

No written plan. The design document had ruled markers out ("Do not insert gap markers"), reasoning that an agent cannot know which parts of a memory have faded. After the [cross-model run](../2026-03-29-glm-cross-model/record.md) the idea was reconsidered as a "tip of the tongue" trace: knowing that something was there without knowing what. Three conditions were compared, all answered by GLM-4.7-flash from Llama's scores:

1. **Standard:** the [cross-model run](../2026-03-29-glm-cross-model/record.md), reused.
2. **Markers:** one `_` at each run of removed tokens, and a prompt saying underscores mark lost content.
3. **Instruction only:** no markers, and a prompt saying the context is degraded.

The single underscore was chosen to keep the markers' token cost low. No decision rule and no token-cost comparison were planned.

## What ran

| Item | Value |
|---|---|
| Code commit | Not recorded. The markers file was written at 23:58-05:00 on 2026-03-29, two minutes after `54a7dca` (23:56-05:00), which added the markers. Answers finished at 03:18-05:00 (markers) and 06:45-05:00 (instruction) on 2026-03-30. |
| Commands | `task gap-experiment EVAL_MODEL=ollama:glm-4.7-flash`, which runs `degrade --gap-mode markers` and two `evaluate` calls with `--prompt-mode markers` and `--prompt-mode instruction-only` |
| Model and answering settings | As the cross-model run: untagged `glm-4.7-flash`, digest and quantization **unknown**, `think: false`, temperature 0, 20 tokens |
| Prompts | `generate_via_ollama` in `src/ollama_runtime.rs` at `54a7dca`. The same three prompt texts are in `build_prompt` today. |

Prompt instructions (the context, question and `Answer:` follow as in the standard prompt):

- Markers: "The following context has been partially degraded. Underscores (_) mark positions where content has been lost. Reconstruct what you can from the surviving text and answer the question with a short answer."
- Instruction only: "The following context has been partially degraded. Some content may be missing. Reconstruct what you can and answer the question with a short answer."

Each condition also answered the full text under its own prompt, and its scores are shares of that full-text score.

## Outputs

`results/degraded/degraded_markers.json`, `results/evaluations/evaluations_gap_markers_ollama_glm_4_7_flash.json`, `results/evaluations/evaluations_gap_instruct_ollama_glm_4_7_flash.json`, and the two `results/analysis_gap_*` folders.

`degrade --gap-mode markers` rebuilt the markers file on 2026-12-28 with the same text in every row, differing only in the corrected survival flags: `results/degraded/regenerated_2026-12-28/degraded_markers.json`.

## Results

From [`figures-2026-12-28.txt`](../figures-2026-12-28.txt). Salience order, as a share of each condition's own full-text score (standard 0.817, markers 0.821, instruction 0.802):

| Removed | 10% | 25% | 50% | 75% | 90% |
|---|---|---|---|---|---|
| Standard | 86.3% | 71.5% | 51.6% | 27.4% | 18.3% |
| Instruction only | 86.2% | 73.5% | 53.3% | 30.4% | 22.4% |
| Markers | 95.3% | 86.9% | 61.4% | 34.1% | 22.2% |

**The markers are not free.** One marker sits at each run of removed tokens, so the marker count rises with removal. Counting each marker as one token, which is the least it can cost:

| Removed | 10% | 25% | 50% | 75% | 90% |
|---|---|---|---|---|---|
| Markers per passage | 12.4 | 25.5 | 35.8 | 27.8 | 12.9 |
| Markers as a share of surviving tokens | 9% | 22% | 47% | 73% | 84% |
| Context with markers, share of the full text | 98.0% | 91.5% | 73.1% | 43.0% | 18.4% |
| Markers condition, share of full-text score | 95.3% | 86.9% | 61.4% | 34.1% | 22.2% |
| Standard condition at the same context length | 97.3% | 88.3% | 70.0% | 44.8% | 23.4% |

The last row reads the standard salience curve at the same number of context tokens, by straight-line interpolation between the measured levels. At every level, spending the markers' tokens on keeping more of the passage did at least as well as the markers. GLM's tokenizer may split ` _ ` into more than one token, which would make the markers cost more, not less.

**Llama's scores helped more with markers.** Salience over random removal, in points of each condition's own full-text score [bootstrap 95% interval]:

| Removed | 10% | 25% | 50% | 75% | 90% |
|---|---|---|---|---|---|
| Standard | -2.9 [-5.2, -0.5] | -1.5 [-4.5, 1.6] | +4.6 [1.5, 7.8] | +2.3 [-0.2, 4.9] | +1.5 [-0.4, 3.4] |
| Instruction only | -3.5 [-6.0, -1.0] | -0.0 [-3.0, 3.0] | +4.4 [1.1, 7.6] | +2.4 [-0.1, 5.0] | +1.0 [-0.9, 3.0] |
| Markers | +2.9 [1.0, 4.8] | +9.0 [6.4, 11.6] | +7.8 [4.6, 11.0] | +3.4 [0.7, 6.3] | +1.2 [-0.9, 3.4] |
| Markers minus standard, same passages | +5.8 [3.4, 8.2] | +10.5 [7.7, 13.4] | +3.2 [0.5, 6.0] | +1.1 [-1.4, 3.6] | -0.3 [-2.2, 1.7] |

With markers, salience order beat random at every level except 90%. The markers widened its lead clearly at 10%, 25% and 50%. The instruction without markers did not change the lead clearly at any level. Extra context does not explain it: random order got slightly more markers, and slightly more context with them, than salience order at every level (for example 29.2 markers against 25.5 at 25% removal).

This comparison was made on 2026-12-28, after the results were known, so it is exploratory.

## Limits

- The markers and the instruction-only prompt differ in wording, so the gain from markers mixes the markers with the prompt.
- No condition gave the standard prompt the markers' token budget. The interpolation above is an estimate, not a run.
- The GLM build is unknown.
- Why markers help salience order more than random order was not tested.

## Corrections

- **2026-12-28.** The notes call the markers "minimal" in cost ("one token per contiguous gap") and say they gave the largest effect in the experiment. Per removal level, they did give the largest gain. But at 25% removal the markers added about 22% to the surviving tokens, and at 50% about 47%. Measured at the same context length, keeping more of the passage did as well or better at every level. The notes' table also labels each figure F1; each is a share of that condition's full-text score.
- **2026-12-28, later the same day.** The first version of this record gave results for salience order only, so it did not show that the lead over random grew with markers. The table is now above.
