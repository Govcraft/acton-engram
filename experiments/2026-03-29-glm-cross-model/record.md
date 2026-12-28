# 2026-03-29: Llama's token scores, GLM-4.7-flash answering

Reported as Phase 2 of [`EXPERIMENT_NOTES.md`](../../EXPERIMENT_NOTES.md). Record written 2026-12-28 from the code history and raw files.

## Plan

No written plan. The question came up after the [Llama run](../2026-03-29-llama-token-removal/record.md): if the same model scores and answers, it may favour tokens it already finds informative. The run reused that run's degraded passages unchanged and swapped only the answering model. The comparison and removal levels were the same as the Llama run.

## What ran

| Item | Value |
|---|---|
| Code commit | Not recorded. The last commit before the answers finished (23:32-05:00) is `36d8c3a` (20:25-05:00), which added the `cross-eval` task. |
| Command | `task cross-eval EVAL_MODEL=ollama:glm-4.7-flash` |
| Input | `results/degraded/degraded.json` from the Llama run |
| Model | `glm-4.7-flash` from the Ollama library, untagged. The tag's digest, the quantization and the Ollama version were not recorded, and the model is no longer on the computer: **unknown**. |
| Answering | Ollama `/api/chat`, `think: false`, temperature 0, `num_predict` 20, one request at a time. |
| Prompt | `generate_via_ollama` in `src/ollama_runtime.rs` at the commit: the Llama run's instruction, context, question and `Answer:`, sent as one user message, without the Llama chat tokens. |
| Dataset, sample, seeds | As the Llama run |

Thinking was turned off because, with it on, the model spent its whole token budget thinking and gave no answer.

## Outputs

`results/evaluations/evaluations_ollama_glm_4_7_flash.json`, `results/analysis_ollama_glm_4_7_flash/`.

## Results

From [`figures-2026-12-28.txt`](../figures-2026-12-28.txt). Full-text F1 was 0.817.

| Removed | 10% | 25% | 50% | 75% | 90% |
|---|---|---|---|---|---|
| Salience, share of full text | 86.3% | 71.5% | 51.6% | 27.4% | 18.3% |
| Random, share of full text | 89.1% | 73.0% | 47.0% | 25.2% | 16.8% |
| Salience over random | -2.9 [-5.2, -0.5] | -1.5 [-4.5, 1.6] | +4.6 [1.5, 7.8] | +2.3 [-0.2, 4.9] | +1.5 [-0.4, 3.4] |

With the fixed answer-survival check, F1 was 0.773 when the whole answer survived and 0.298 when it did not (the notes have a gap of 0.470; corrected, 0.474).

## Limits

- The GLM build is unknown, so this run cannot be repeated exactly.
- Llama's scores helped GLM only at 50% removal. At 10% salience order did worse than random.

## Corrections

- **2026-12-28.** The notes say the salience ordering "transfers" across model families. Only the 50% level supports that. At 10% removal, salience order was worse than random for GLM by 2.9 points (interval -5.2 to -0.5), and at 25% the two could not be told apart. A fair summary is that Llama's scores helped GLM at heavy removal and hurt slightly at light removal.
- **2026-12-28, later the same day.** The last sentence of the correction above overstates the result too. Of the three heavy levels, only 50% helped clearly. At 75% (+2.3, interval -0.2 to 4.9) and 90% (+1.5, interval -0.4 to 3.4) the intervals include zero, so salience order and random order could not be told apart. The fair summary is that Llama's scores helped GLM at 50% removal, hurt slightly at 10%, and made no clear difference at 25%, 75% or 90%.
- **2026-12-28, third correction.** The two corrections above hold for this run's standard prompt only. They were also repeated as if they covered GLM in general, which is wrong. When GLM saw a marker at each gap, Llama's scores beat random removal at four levels of five, all but 90%, and so they did with the reconstruction prompt, which also used markers. See the [gap markers record](../2026-03-30-glm-gap-markers/record.md#results). A fair summary across the GLM runs is that Llama's scores did carry over to another model when the gaps were marked, and mostly did not when they were hidden.
