# Design decisions, where the ideas came from, and prior work

Written on 2026-12-28 so that a paper can say why Engram is built the way it is. Each decision gives its date, the reason recorded at the time, and where that is written down. The sources are the design document [`experiment_one.md`](../experiment_one.md), the crate plan [`docs/plans/2026-12-28-acton-engram.md`](plans/2026-12-28-acton-engram.md), commit messages, the [experiment records](../experiments/README.md) and the dated corrections in [`EXPERIMENT_NOTES.md`](../EXPERIMENT_NOTES.md).

Where a reason was given only in conversation and not written down, this record says **not recorded**. Nothing is filled in by guessing. Decisions made later go at the end of their table, with a date.

## Where the idea came from

The first written form of the idea is the design document `experiment_one.md`, committed on 2026-03-29 with the code of the first experiment (`f8db0b9`). It draws on three sources, and names them itself:

- **Neuroscience.** An engram is the hypothesised physical trace of a memory in the brain. The design takes the name and two ideas from it: that a memory is a trace that can weaken, and that recall rebuilds rather than replays. The [README](../README.md) says the name is an inspiration, not a claim that the software works like a brain.
- **Information theory.** How surprising a token is, its negative log-probability under a language model, stands in for how much information it carries. Predictable tokens are taken to be the ones a model can rebuild, and so the safe ones to lose first.
- **A critique of current agent memories.** Retrieval stores, vector indexes, knowledge graphs and Zettelkasten-style systems such as A-Mem keep facts until an eviction policy removes them. The design inverts this: every memory is mortal, forgetting is the default, and persistence is earned by being useful.

How the idea arose before that document, and who proposed which part, is **not recorded** in the repository.

The design document also claims properties that it calls established without experiment: a bounded number of memories, because a population where every member dies is a birth-death process; near-zero cost to store a memory; optimal false recall by a Neyman-Pearson threshold; and one primitive in place of several subsystems. None of these has been written out as a proof or tested in this repository. A paper should treat them as claims, not results.

## The first experiment: does losing predictable tokens first keep what matters?

| Date | Decision | Reason recorded at the time | Source | What later showed |
|---|---|---|---|---|
| 2026-03-29 | Score each token by its surprisal, the negative log-probability of each token given the ones before it, with one forward pass of Llama 3.1 8B Instruct | Surprise is the design's formation rule, so it is the natural order of loss | `experiment_one.md`, Salience Scoring | Removing low-surprise tokens first beat random removal at 25%, 50% and 75% for Llama, not at 10% or 90%. [Record](../experiments/2026-03-29-llama-token-removal/record.md) |
| 2026-03-29 | Always keep the first token | It has no context, so its score is the model's prior, and removing it gives broken inputs | `experiment_one.md`, Implementation Details | |
| 2026-03-29 | Ask for Q8_0 weights | Better logits than Q4_0 and still fits | `experiment_one.md`, Model | The code loads `q8-0` in BF16, so no run was quantized. Found on 2026-12-28 |
| 2026-03-29 | SQuAD 2.0, answerable questions only, 1,000 drawn with seed 42 | A question with a known answer span lets survival of the answer be checked | `experiment_one.md`, Corpus | The draw is repeated byte for byte |
| 2026-03-29 | Compare three orders, surprise, random and inverse surprise, at 10%, 25%, 50%, 75% and 90% removal | Inverse surprise checks that it is the surprising tokens that matter, not any fixed order | `experiment_one.md`, Hypothesis and Policies | |
| 2026-03-29 | Join the kept tokens with no gap markers | An agent does not know which memories have faded, so markers would be "a crutch" | `experiment_one.md`, Producing Degraded Text | Tested on 2026-03-30: markers helped, but spending their tokens on more text did as well or better |
| 2026-03-29 | Success: at least 90% of full-text F1 at 50% removal for surprise, below 75% for random; elsewhere, 85% | **Not recorded.** No basis is given for either figure | `experiment_one.md`, Hypothesis and Success Criteria | Dropped as a pass mark on 2026-12-28 in favour of the margin over random removal at the same length |
| 2026-03-29 | Answer with a second model family, GLM-4.7-flash, from Llama's scores | When one model both scores and answers, it may favour tokens it already finds informative | `EXPERIMENT_NOTES.md`, Phase 2 | Helped only at 50% removal. [Record](../experiments/2026-03-29-glm-cross-model/record.md) |
| 2026-03-31 | Tell the model what decay removes, the reconstruction prompt | **Not recorded** beyond the prompt itself | commit `254fe97` | Did worse than the plain markers prompt; first reported on 2026-12-28 |
| 2026-12-28 | Drop and keep whole words, not tokens, scored and answered by Gemma 4 26B-A4B through llama-server | Token removal breaks names and numbers into pieces | [Record](../experiments/2026-12-28-gemma-whole-words/record.md) | Word surprise beat word random at 50%, not clearly at 25% |
| 2026-12-28 | Cut the Gemma sample to a random 250 passages and two levels | Waiting for the full run took too long | same record | A paper has to say so |
| 2026-12-28 | Compare surprise with two rules that need no model: most common words first, shortest first | To learn whether surprise does the work or short common words do. Added after the first Gemma results were seen | [Record](../experiments/2026-12-28-gemma-simple-rules/record.md) | Both simple rules beat surprise at both levels |

## The memory: `acton-engram`

The crate was planned on 2026-12-28 (`2f5bd26`), after the first experiment. Its plan keeps the design's core, mortal memories that earn persistence, but stores text rather than tokens: an experience is a short gist and several phrase-sized pieces, and each piece fades by itself.

Why the unit became the phrase-sized piece, rather than the token of the first experiment, is **not recorded** in the repository. The plan was written on the same day as the whole-word and simple-rule results, which showed that splitting words hurts and that token surprise was not the best order. Whether those results led to the change is not recorded either.

| Date | Decision | Reason recorded at the time | Source |
|---|---|---|---|
| 2026-12-28 | No clock, randomness, files, network or model calls in the crate; the caller passes them all in | The same calls always give the same memory, so a simulation can play months in moments and repeat them exactly | plan, rule 1; crate docs |
| 2026-12-28 | An experience is a gist and pieces; each piece fades separately and the gist lasts as long as any piece | An old memory then costs fewer tokens before it disappears | plan, rule 2 |
| 2026-12-28 | Strength falls exponentially, slowed by a per-piece viscosity | **Not recorded** beyond the formula | plan, rule 3 |
| 2026-12-28 | Each piece works out when it fades at the moment it forms | How often a caller checks cannot change the outcome | commit `287e52d` |
| 2026-12-28 | Credit adds strength up to a ceiling; it never brings a piece's end closer, and an end date always wins | A piece that keeps helping should last; a fact that stops being true should go whatever its strength | plan, rules 4 and 5; commit `dee5f21` |
| 2026-12-28 | Recall picks pieces by the probability each token buys, within a token budget, and pays for a gist once | Recall should fit a context budget and never strengthen what it reads | plan, rule 8; commit `cf55603` |
| 2026-12-28 | No default settings | No setting has been measured | plan, Types |
| 2026-12-28 | Fade with activity, a running total the caller keeps, instead of real time | An idle project should forget nothing | commit `00e6b52` |
| 2026-12-28 | Count activity in tokens, capped per message | A pasted log should not age everything at once | commit `00e6b52` |
| 2026-12-28 | Let the rules choose the curve, `e^(−age^curve)`, and work age out from strength | Credit then moves a piece back along the curve instead of restarting it, and a tiny credit cannot shorten a life | commit `390bec7` |
| 2026-12-28 | Credit adds less near the ceiling and less again after recent credit, divided by the recent total | Dividing keeps a piece in constant use alive, which an exponential shrink does not | commit `390bec7` |
| 2026-12-28 | A missed chance ages a piece: it was recalled, and a check showed the answer did not depend on it | **Not recorded** beyond the commit | commit `97be7fc`; tested with a plan written first, [result](../experiments/2026-12-28-missed-chances/result.md) |
| 2026-12-28 | Recommend Harrier 0.6B for the embeddings recall compares | It found the most needed messages in LoCoMo among small local models | [comparison](../experiments/embedding_models/README.md) |

## Prior work

### Named in the design documents at the time

- Retrieval-augmented generation, vector stores and knowledge graphs, as the usual agent memories (`experiment_one.md`, no citation given).
- W. Xu et al., "A-MEM: Agentic Memory for LLM Agents", arXiv:2502.12110, 2025 (NeurIPS 2025).
- The information bottleneck, as the frame for comparing surprise with the best possible set of kept tokens: N. Tishby, F. C. Pereira and W. Bialek, "The information bottleneck method", arXiv:physics/0004057, 2000.
- The neuroscience engram (no citation given).
- Datasets: P. Rajpurkar, R. Jia and P. Liang, "Know What You Don't Know: Unanswerable Questions for SQuAD", ACL 2018, arXiv:1806.03822 (SQuAD 2.0, CC BY-SA 4.0); A. Maharana et al., "Evaluating Very Long-Term Conversational Memory of LLM Agents", arXiv:2402.17753, 2024 (LoCoMo); and LoCoMo-Plus.

### Related work a paper must address

Listed on 2026-12-28. Nothing in the repository says these shaped the design, so a paper should present them as related work, not as sources. The arXiv entries were checked against their abstract pages on 2026-12-28; the others should be checked before they are cited.

**Removing low-information text from a prompt.** The first experiment is close to this line of work, which a paper must compare with directly:

- Y. Li et al., "Compressing Context to Enhance Inference Efficiency of Large Language Models", EMNLP 2023, arXiv:2310.06201. Its method, Selective Context, drops the parts of a context with the lowest self-information under a language model: the same order as the first experiment, applied to tokens, phrases and sentences.
- H. Jiang et al., "LLMLingua: Compressing Prompts for Accelerated Inference of Large Language Models", EMNLP 2023, arXiv:2310.05736.
- H. Jiang et al., "LongLLMLingua: Accelerating and Enhancing LLMs in Long Context Scenarios via Prompt Compression", ACL 2024, arXiv:2310.06839.
- Z. Pan et al., "LLMLingua-2: Data Distillation for Efficient and Faithful Task-Agnostic Prompt Compression", Findings of ACL 2024, arXiv:2403.12968. It learns which tokens to keep rather than using surprise, which bears on the finding that simple word rules beat surprise.

**Agent memories that fade or are strengthened by use.** These are closest to `acton-engram`:

- J. S. Park et al., "Generative Agents: Interactive Simulacra of Human Behavior", arXiv:2304.03442, 2023. It ranks memories by recency with exponential decay, importance and relevance.
- W. Zhong et al., "MemoryBank: Enhancing Large Language Models with Long-Term Memory", arXiv:2305.10250, 2023. It uses a forgetting curve that recall resets.
- C. Packer et al., "MemGPT: Towards LLMs as Operating Systems", arXiv:2310.08560, 2023.
- P. Chhikara et al., "Mem0: Building Production-Ready AI Agents with Scalable Long-Term Memory", arXiv:2504.19413, 2025.

**Forgetting in people.** The fading curve and its `curve` setting belong to a long debate about the shape of forgetting:

- H. Ebbinghaus, *Über das Gedächtnis*, 1885.
- J. T. Wixted and E. B. Ebbesen, "On the form of forgetting", *Psychological Science*, 1991.
- J. R. Anderson and L. J. Schooler, "Reflections of the environment in memory", *Psychological Science*, 1991. Its finding, that the odds a memory is needed fall with time since use and rise with use, is the pattern that credit and fading model.
- On the term engram: R. Semon, *Die Mneme*, 1904; and S. A. Josselyn and S. Tonegawa, "Memory engrams: Recalling the past and imagining the future", *Science*, 2020.

## What is still open

- How the idea arose before 2026-03-29, and why the crate stores phrase-sized pieces rather than tokens, should be added from the conversations where they were decided, marked with the date they were written down.
- The claimed theoretical properties need proofs, or should be dropped from a paper.
- The project's central claim, better answers for the same number of tokens, has not been tested.
