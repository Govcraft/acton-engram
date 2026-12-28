# Experiment 1: Research Notes

> **Note added 2026-12-28.** These notes were checked against the raw results before any use in a paper. The original text is unchanged. Each claim found wrong or overstated is followed by a dated **Correction** that says what was wrong and how we know. Every run now has a record in [`experiments/`](experiments/README.md), and [`scripts/verify/recompute_figures.py`](scripts/verify/recompute_figures.py) recomputes every figure below from the raw files. Two things apply throughout:
>
> - In the tables of Phases 1 to 4, and in the pipeline's `summary.txt` and `curves.csv`, the figures labelled "F1" are **shares of the full-text score** (mean F1 divided by mean full-text F1), not F1. "EM" in those files is the raw rate.
> - The runs of 2026-03-31 with a reconstruction prompt finished after these notes were written and were never reported. They are summarised in Phase 7.

## What we set out to prove

The engram memory model claims that memories can be compressed by differential decay — removing low-salience tokens first — and that the surviving high-salience skeleton preserves enough information for an LLM to reconstruct the original meaning during normal inference. The specific prediction: a **convex degradation curve** where performance stays flat through aggressive compression then drops sharply, indicating a "free compression zone."

## Phase 1: Baseline experiment (Llama 8B self-evaluation)

**Setup:** Llama 3.1 8B Instruct scores salience (negative log-probability per token) on 1,000 SQuAD passages. The same model evaluates QA performance on degraded passages at 10%, 25%, 50%, 75%, and 90% token removal under three policies: salience-ordered, random, and inverse-salience.

**What we found:**
- Salience ordering significantly outperforms random at 25-50% removal (p < 0.01). Differential decay is a real mechanism.
- The effect is modest: ~5-7 percentage points of F1 at 50% removal. Effect sizes are small (Cohen's d = 0.08-0.15).
- **No convex curve.** Degradation is almost perfectly linear (R² = 0.998). No free compression zone.
- Answer survival is a strong predictor: F1 = 0.66 when answer tokens survive vs 0.30 when they don't (2.2x).

**What we learned:** Salience ordering works but isn't magic. The energy landscape does real work — it's not decorative — but it doesn't produce the dramatic compression characteristics the theory predicted.

**Correction (2026-12-28).** The figures above hold when recomputed from the raw files. With the fixed answer-survival check (see Phase 5), F1 is 0.659 when the whole answer survived (n = 1,248) and 0.296 when it did not (n = 3,752). Salience order did not beat random at 10% removal (-0.8 points, 95% interval -3.0 to 1.5) or at 90%. The model ran in BF16: the run's `q8-0` setting is mapped to BF16 by the code, so it was not quantized. The design document's success criterion of "at least 85% of baseline F1 at 50% removal" had no stated basis and should not be used as a pass mark; salience order kept 51.2% of the full-text score at 50%. Details in the [run record](experiments/2026-03-29-llama-token-removal/record.md).

## Phase 2: Cross-model evaluation (GLM-4.7-flash)

**Motivation:** Using the same model for scoring and evaluation could bias results — the model preferentially preserves tokens it finds informative, then unsurprisingly performs well on those tokens. We needed to test whether salience ordering transfers across model families.

**Setup:** Kept Llama 8B salience scores unchanged. Evaluated with GLM-4.7-flash (19B, Tsinghua/Zhipu architecture) via Ollama. Completely different model family, different training data, different architecture.

**What we found:**
- The salience ordering **transfers.** GLM shows significant salience > random at 50% (p = 0.005). The energy landscape captures something about language structure, not just Llama's idiosyncrasies.
- GLM is a better evaluator: higher baseline F1 (0.817 vs 0.752), larger answer survival gap (0.470 vs 0.362).
- Still no convex curve. Still linear.

**What we learned:** Cross-model transfer is the stronger scientific result. It means token-level surprisal as computed by one model is a generalizable signal about information density that other models can exploit. This supports the engram model's claim that the energy landscape captures genuine linguistic structure.

**Correction (2026-12-28).** "Transfers" is too strong. Llama's order beat random for GLM only at 50% removal (+4.6 points of the full-text score, 95% interval 1.5 to 7.8). At 10% it did worse than random (-2.9, interval -5.2 to -0.5), and at 25%, 75% and 90% the two could not be told apart. One positive level out of five does not show a general signal, and it says nothing about linguistic structure. With the fixed survival check the survival gap is 0.474, not 0.470. The GLM model was an untagged Ollama `glm-4.7-flash` whose digest and quantization were not recorded and can no longer be recovered. Details in the [run record](experiments/2026-03-29-glm-cross-model/record.md).

**Second correction (2026-12-28).** "One positive level out of five" is true of the standard prompt only, and the correction above should have said so. In Phase 3, where GLM saw a marker at each gap, Llama's order beat random at four levels of five: +2.9 points at 10%, +9.0 at 25%, +7.8 at 50% and +3.4 at 75%, each with an interval above zero. So Llama's scores did carry over to GLM when the gaps were marked. It is still one other model, and it still says nothing about linguistic structure. Details in the [gap markers record](experiments/2026-03-30-glm-gap-markers/record.md).

## Phase 3: Gap marker experiment

**Motivation:** The spec explicitly forbade gap markers, reasoning that "an agent doesn't know which engrams have decayed." But we reconsidered: when you can't recall someone's name but you know there *was* a name, that "tip of the tongue" state is structurally different from never having encoded the name. A gap marker isn't metadata about what was removed — it's a **residual trace**, the memory of having had something there.

This is arguably more biologically faithful: the engram model's decay process could leave tombstones (a sentinel value indicating "a binding existed here") rather than cleanly removing components from the tensor product.

**Setup:** Three conditions, all evaluated with GLM-4.7-flash:
1. **Standard** (already done): no gaps, standard prompt
2. **Markers**: single underscore `_` at each contiguous gap, prompt explaining that underscores mark lost content
3. **Instruction only**: no gaps, but prompt tells model the context is degraded

We used `_` instead of `[...]` to minimize token overhead — the whole point is proving we can compress, so the marker itself should be as small as possible.

**What we found:**

| Removal | Standard | Instruction | Markers |
|---------|----------|-------------|---------|
| 10%     | 0.863    | 0.862       | **0.953** |
| 25%     | 0.715    | 0.735       | **0.869** |
| 50%     | 0.516    | 0.533       | **0.614** |
| 75%     | 0.274    | 0.304       | **0.341** |
| 90%     | 0.183    | 0.224       | **0.222** |

- **Gap markers produce the largest effect in the entire experiment.** +15 points at 25% removal. Larger than the salience ordering effect itself.
- **It's the markers, not the instruction.** Instruction-only shows minimal improvement (~2 points). Telling the model "context is degraded" barely helps. Showing it *where* the gaps are helps enormously.
- Statistical significance across 10%-75% for markers (all p < 0.02).
- Still no convex curve, but the entire curve is shifted up substantially.

**What we learned:** The structural information about *where* content is missing matters more than what remains. This changes the engram model: the decay mechanism should leave residual traces, not clean deletions. The cost is minimal (one token per contiguous gap) and the benefit is substantial.

**Correction (2026-12-28).** The table's figures are shares of each condition's own full-text score, not F1. The markers are not nearly free. One marker sits at each run of removed tokens, so at 25% removal the markers added at least 22% to the surviving tokens, and at 50% at least 47%. Measured at the same number of context tokens, by reading the standard curve between its measured levels, keeping more of the passage did as well as the markers or better at every level: 88.3% against 86.9% at 25% removal, and 70.0% against 61.4% at 50%. So the runs do not show that markers beat spending the same tokens on text. The gain over the standard prompt at the same removal level is real, but it mixes the markers with a different prompt. "Where content is missing matters more than what remains" does not follow. Details in the [run record](experiments/2026-03-30-glm-gap-markers/record.md).

## Phase 4: Statistical analysis of curve shapes

**Motivation:** The convex curve didn't appear in any condition. We needed to understand whether it's fundamentally impossible or just beyond what our current salience function can achieve.

**Three analyses:**

### Oracle simulation
**Question:** If we had a perfect salience function that always preserved answer tokens, would the curve be convex?

**Answer: Yes.** The oracle curve holds near 0.95 at 10%, 0.92 at 25%, 0.79 at 50%, then drops to 0.50 at 75% and 0.36 at 90%. That's the plateau-then-cliff shape the spec predicted. The convex curve exists in principle for this dataset.

### Per-passage curve shapes
**Question:** Do any individual passages show convex degradation?

**Answer:** 16% of passages show convex curves individually. 67% are linear. 17% are concave. The aggregate is linear because convex and concave passages cancel each other out.

### Monte Carlo perturbation
**Question:** Can any reweighting of the existing salience scores produce convexity?

**Answer: No.** 6,000 trials across 6 perturbation levels, 0% convexity in every trial. No monotonic transformation of 8B surprisal scores can produce a convex curve. The information needed to identify task-critical tokens isn't captured well enough by single-pass surprisal alone.

### Threshold sweep
**Question:** Does heartbeat-style decay (remove everything below threshold T) produce different characteristics than rank-based removal?

**Answer: No.** The threshold curve is nearly identical to the rank-based curve. The decay mechanism (threshold vs rank) doesn't matter — the salience distribution shape makes them equivalent.

**However:** The answer survival rate *under threshold decay* IS convex — it drops from 100% to 63% to 19% across 0-50% removal. The right shape exists in the survival dynamics. It just doesn't propagate into the F1 curve because F1-given-survival isn't high enough to preserve it.

**Correction (2026-12-28).** None of these analyses called a model, and they show less than claimed above. Details in the [analysis record](experiments/2026-03-31-curve-analyses/record.md).

- **Oracle.** The "oracle" is the mean F1 of the passages whose whole answer happened to survive, divided by the full-text F1. No passage was answered with its answer kept, and no convexity test was run on the result. It assumes that passages whose answers were removed would do as well as the ones whose answers survived, and those are not a random subset. It does not prove that a ceiling or a convex curve exists. Recomputed with the fixed survival check it is 96.2%, 93.2%, 77.3%, 49.2% and 38.4%; at 90% it rests on 35 passages.
- **Monte Carlo.** A monotonic transformation keeps the order of the scores, so it cannot change the curve, and the analysis never tried one. It multiplied the scores by random noise, which only moves the order towards random, and predicted F1 from fixed means of F1 given survival instead of measuring it. It shows only that noise did not move the predicted curve. Its script sets no random seed.
- **Threshold sweep.** Survival was computed from the tokens; F1 was predicted from fitted curves, not measured.
- **All three** used the token offsets with the survival bug described in Phase 5.
- **"Convex"** in these notes and in the design document means concave-down: flat, then falling.

### Synthesis

The convex curve requires two things simultaneously:
1. **High answer token survival** — which needs a better salience function
2. **High F1 when answer tokens are present** — which needs better reconstruction (markers + better prompting)

The oracle proves the ceiling exists. The Monte Carlo proves you can't reach it by tweaking the current salience scores. The gap markers show you can improve reconstruction without changing salience at all. The path to convexity is a combination: better salience (larger model, multi-pass settling) + markers + reconstruction-aware prompting.

**Correction (2026-12-28).** Per the corrections above, the oracle does not prove a ceiling, the Monte Carlo does not prove that reweighting cannot help, and the markers did not beat spending their tokens on text. The reconstruction-aware prompt was tried after these notes were written and did worse than the plain markers prompt (Phase 7). What the runs support is narrower: answers that survive are answered far better, and removing the least surprising tokens first does not keep whole answers more often than random removal at light removal (59.5% against 66.9% at 10%, 35.0% against 39.2% at 25%), only at heavy removal (18.2% against 15.7% at 50%).

## Phase 5: Whole-word removal (Gemma 4 scoring and answering)

**Question:** Token-level removal breaks names and numbers apart. If whole words are kept or dropped together, is word-level surprise a useful signal for choosing what to drop first?

**Setup:** Gemma 4 26B-A4B (instruction-tuned, Q4_K_M GGUF) served by llama.cpp did both the scoring and the answering. The run used 250 passages, drawn at random (seed 20261228) from the 686 scored before the full run was stopped, leaving out the 20 trial passages whose results had already been seen. Removal was 25% and 50%, with three seeds per random policy, for 4,250 evaluations. A word's score is the sum of its token surprisals. Results are judged on the margin over random removal at the same length.

F1 as a share of the full-text score (0.839), with bootstrap 95% intervals for the margins:

| Removal policy | 25% removed | 50% removed |
|---|---|---|
| Whole words, least surprising first | 81.0% | 54.4% |
| Whole words, random | 78.9% | 46.5% |
| Tokens, least surprising first | 72.6% | 47.5% |
| Tokens, random | 75.6% | 43.0% |

| Margin (points) | 25% removed | 50% removed |
|---|---|---|
| Whole words: surprise over random | +2.1 [-2.9, 6.9] | +7.9 [1.3, 14.6] |
| Tokens: surprise over random | -3.0 [-8.8, 2.5] | +4.5 [-1.4, 10.3] |
| Surprise: whole words over tokens | +8.4 [2.1, 14.6] | +6.9 [-0.1, 13.5] |

**Findings:**
- At 50% removal, word-level surprise beat random word removal. The size is uncertain: anywhere from about 1 to 15 points fits the data.
- At 25% removal the sample is too small to tell surprise from random.
- With surprise scoring, whole words did better than tokens at 25%. At 50% the interval just touches zero.
- Whole answers survived about as often under word surprise as under random word removal (52.4% vs 53.7% at 25%, 28.8% vs 25.3% at 50%). The signal does not single out the answer.
- The two whole-word policies kept the same share of tokens (within 0.1 points) and nearly the same share of characters (50.8% vs 50.0% at 50%), so length does not explain the margin.

**Limits:**
- This does not separate surprise from simpler cues. Dropping the least surprising words keeps fewer, longer words, so a rule such as "drop short, common words first" might do as well. Phase 6 tests that.
- The full design (1,000 passages, five removal levels) was not completed.
- The intervals are not adjusted for testing several pairs.

**Scoring method:** llama-server does not return prompt-token probabilities, so each token was forced in turn and its log-probability read back. For eight candidate tokens at one position, forced and unforced values matched to four decimals. Bare text scored poorly on this chat-tuned model (about 9 nats per token), so each passage was scored as the model's reply to "Write a paragraph from a Wikipedia article." (about 3.4).

**Correction to earlier phases:** SQuAD answer positions are character offsets, but the answer-survival check compared them with token byte offsets. In 152 of 1,000 passages, non-ASCII text before the answer makes these differ, so earlier survival figures are probably off for those passages. F1 scores are not affected. The check is now fixed.

**Correction (2026-12-28).** Two facts about this run's design were left out above. The full run was stopped because the owner did not want to wait for it, not for any reason in the data; the cut to 250 passages, two removal levels and four policies (the planned word-mean policy was dropped) was made for time. And the 20 trial passages, whose results had been seen, were passages 1 to 20 of the corpus. The earlier survival figures were since recomputed with the fixed check: 338 of the 25,000 token-run flags changed, in 99 passages, the survival figures of Phases 1 and 2 moved by less than half a point, and the Phase 4 "oracle" by up to two points. Recomputed with a fixed bootstrap seed, the last interval in the margins table is [0.2, 13.6] rather than [-0.1, 13.5], so it should be read as touching zero. Details in the [run record](experiments/2026-12-28-gemma-whole-words/record.md).

## Phase 6: Does surprise beat simple word rules?

**Question:** Is surprise doing the work in Phase 5, or would dropping short, common words do as well?

**Setup:** The same 250 passages, model, prompt and removal levels as Phase 5. Two rules that need no model were added, with 1,000 new evaluations. The Phase 5 evaluations were reused. Both rules were fixed before any results were seen.
- **Most common first:** words are dropped in order of how many of the corpus's 973 distinct passages contain them, ignoring case and surrounding punctuation. Ties go shortest first.
- **Shortest first:** words are dropped by length alone.

**Answer: No.** Both simple rules beat surprise at both levels. F1 as a share of the full-text score:

| Words dropped first | 25% removed | 50% removed |
|---|---|---|
| Most common | 97.9% | 73.7% |
| Shortest | 91.1% | 63.2% |
| Least surprising | 81.0% | 54.4% |
| Random | 78.9% | 46.5% |

| Margin (points, bootstrap 95% interval) | 25% removed | 50% removed |
|---|---|---|
| Surprise over most common first | -16.9 [-22.0, -11.8] | -19.3 [-26.0, -12.1] |
| Surprise over shortest first | -10.0 [-16.0, -4.1] | -8.7 [-16.8, -0.7] |
| Most common first over random | +19.0 [15.4, 22.6] | +27.2 [21.3, 33.1] |

**Findings:**
- Word commonness is a much stronger signal than surprise here. It costs no model calls.
- Whole answers survived more often with it: 69.6% vs 52.4% for surprise at 25%, and 49.6% vs 28.8% at 50%.
- All the word policies kept the same share of tokens (within 0.3 points). The simple rules kept more characters, because they keep longer words. At 50% the shares were 52.7% for most common first, 63.6% for shortest first and 50.8% for surprise.

**Limits:**
- SQuAD answers are mostly names, numbers and noun phrases, which are rare words. Part of this gain may be specific to that kind of question.
- The word counts came from this corpus. They use no questions or answers, but other text would need its own counts or a general word list.
- Only one scoring model and framing was tested at word level. Combining surprise with commonness was not tested.

**Correction (2026-12-28).** "Both rules were fixed before any results were seen" is true only of these rules' own results. The question, and the two rules, were added after Phase 5's results had been seen and because of them. A paper should report Phase 6 as a follow-up chosen after seeing Phase 5, not as part of a planned design. Details in the [run record](experiments/2026-12-28-gemma-simple-rules/record.md).

## Phase 7 (added 2026-12-28): Reconstruction prompt, never reported

**Question:** Does telling the model what decay removes, or letting it think, help it rebuild the text? These were open questions 1 and 2 below.

**Setup:** On 2026-03-31, after these notes were first written, GLM-4.7-flash answered the Phase 3 markers passages with a longer prompt explaining that decay removed predictable words and kept names, numbers and rare words. A second condition turned thinking on.

**Answer: No.** The reconstruction prompt did worse than the plain markers prompt at every removal level (82.7% against 86.9% of the full-text score at 25% removal, 56.3% against 61.4% at 50%), and lowered the full-text score from 0.821 to 0.787. The thinking condition stopped after 227 full-text answers, with no degraded passage answered, so it says nothing about thinking. Details in the [run record](experiments/2026-03-31-glm-reconstruction-prompt/record.md).

## Open questions for next experiments

1. **Thinking mode.** We disabled GLM's thinking mode (`"think": false`) because it consumed all output tokens. But thinking is literally the reconstruction process — the model reasoning through what's missing from context clues. Re-enabling it with a sufficient token budget could substantially improve reconstruction quality, especially at high compression.

2. **Reconstruction-aware prompting.** Our prompts don't tell the model anything about *what kind* of content was removed. But the engram model knows: it decayed low-salience tokens (articles, prepositions, predictable continuations) and preserved high-salience ones (nouns, numbers, domain terms). Sharing this metadata with the reconstruction process is free and could help the model prioritize what to infer.

3. **Larger scoring model.** The Monte Carlo proves 8B surprisal can't produce convexity. A 70B model's surprisal better correlates with task-relevance. An H200 with 140GB VRAM can run Llama 70B at full BF16 for ~$15 of compute. The question: does 70B salience + markers + reconstruction prompting produce the convex curve?

4. **Multi-pass settling.** Recompute salience on surviving tokens after each round of removal. A token that's predictable in full context might become critical once its neighbors are gone. This models the heartbeat-driven settling process described in the spec and could produce fundamentally different token orderings than single-pass scoring.

5. **Marker granularity.** Does encoding *how many* tokens were removed at each gap help? E.g., `_2` for two tokens vs `_` for one. More information for the reconstruction process, at a small additional token cost.

*Note added 2026-12-28:* questions 1 and 2 were tried on 2026-03-31 (Phase 7). The informed prompt did worse than the plain markers prompt; the thinking run stopped before answering any degraded passage. Question 3's "the Monte Carlo proves" rests on the analysis corrected in Phase 4, and its compute price was an estimate, not a quote.
