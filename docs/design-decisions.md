# Design decisions, where the ideas came from, and prior work

Written on 2026-12-28, and extended later that day from the crate's design document and the project's working notes, so that a paper can say why Engram is built the way it is. Each decision gives its date, the reason recorded at the time, and where that is written down. The sources are the design document [`experiment_one.md`](../experiment_one.md), the crate plan [`docs/plans/2026-12-28-acton-engram.md`](plans/2026-12-28-acton-engram.md), commit messages, the [experiment records](../experiments/README.md) and the dated corrections in [`EXPERIMENT_NOTES.md`](../EXPERIMENT_NOTES.md). Two more are kept outside the repository: the crate's design document of 2026-12-28 ("design document" below) and the notes of the conversations in which the design was agreed ("notes").

Where no source gives a reason, this record says **not recorded**. Nothing is filled in by guessing. Decisions made later go at the end of their table, with a date.

## Where the idea came from

The first written form of the idea is the design document `experiment_one.md`, committed on 2026-03-29 with the code of the first experiment (`f8db0b9`). It draws on three sources, and names them itself:

- **Neuroscience.** An engram is the hypothesised physical trace of a memory in the brain. The design takes the name and two ideas from it: that a memory is a trace that can weaken, and that recall rebuilds rather than replays. The [README](../README.md) says the name is an inspiration, not a claim that the software works like a brain.
- **Information theory.** How surprising a token is, its negative log-probability under a language model, stands in for how much information it carries. Predictable tokens are taken to be the ones a model can rebuild, and so the safe ones to lose first.
- **A critique of current agent memories.** Retrieval stores, vector indexes, knowledge graphs and Zettelkasten-style systems such as A-Mem keep facts until an eviction policy removes them. The design inverts this: every memory is mortal, forgetting is the default, and persistence is earned by being useful.

How the idea arose before that document is **not recorded**. Who proposed which part of the memory is [below](#who-proposed-what).

The design document also claims properties that it calls established without experiment: a bounded number of memories, because a population where every member dies is a birth-death process; near-zero cost to store a memory; optimal false recall by a Neyman-Pearson threshold; and one primitive in place of several subsystems. None of these has been written out as a proof or tested in this repository. A paper should treat them as claims, not results.

## The first experiment: does losing predictable tokens first keep what matters?

| Date | Decision | Reason recorded at the time | Source | What later showed |
|---|---|---|---|---|
| 2026-03-29 | Score each token by its surprisal, the negative log-probability of each token given the ones before it, with one forward pass of Llama 3.1 8B Instruct | Surprise is the design's formation rule, so it is the natural order of loss | `experiment_one.md`, Salience Scoring | Removing low-surprise tokens first beat random removal at 25%, 50% and 75% for Llama, not at 10% or 90%. [Record](../experiments/2026-03-29-llama-token-removal/record.md) |
| 2026-03-29 | Always keep the first token | It has no context, so its score is the model's prior, and removing it gives broken inputs | `experiment_one.md`, Implementation Details | |
| 2026-03-29 | Ask for Q8_0 weights | Better logits than Q4_0 and still fits | `experiment_one.md`, Model | The code loads `q8-0` in BF16, so no run was quantized. Found on 2026-12-28 |
| 2026-03-29 | SQuAD 2.0, answerable questions only, 1,000 drawn with seed 42 | A question with a known answer span lets survival of the answer be checked | `experiment_one.md`, Corpus | The draw is repeated byte for byte |
| 2026-03-29 | Compare three orders, surprise, random and inverse surprise, at 10%, 25%, 50%, 75% and 90% removal | Inverse surprise checks that it is the surprising tokens that matter, not any fixed order | `experiment_one.md`, Hypothesis and Policies | |
| 2026-03-29 | Join the kept tokens with no gap markers | An agent does not know which memories have faded, so markers would be "a crutch" | `experiment_one.md`, Producing Degraded Text | Tested on 2026-03-30: markers helped, and surprise order gained more from them than random order. Spending their tokens on more text did as well or better, by an estimate |
| 2026-03-29 | Success: at least 90% of full-text F1 at 50% removal for surprise, below 75% for random; elsewhere, 85% | **Not recorded.** No basis is given for either figure | `experiment_one.md`, Hypothesis and Success Criteria | Dropped on 2026-12-28, because a pass mark without a basis proves nothing. Runs are judged on the margin over random removal at the same length |
| 2026-03-29 | Answer with a second model family, GLM-4.7-flash, from Llama's scores | When one model both scores and answers, it may favour tokens it already finds informative | `EXPERIMENT_NOTES.md`, Phase 2 | Hidden gaps: helped only at 50% removal. Marked gaps: helped at 10% to 75%. [Record](../experiments/2026-03-30-glm-gap-markers/record.md) |
| 2026-03-31 | Tell the model what decay removes, the reconstruction prompt | **Not recorded** beyond the prompt itself | commit `254fe97` | Did worse than the plain markers prompt; first reported on 2026-12-28 |
| 2026-12-28 | Drop and keep whole words, not tokens, scored and answered by Gemma 4 26B-A4B through llama-server | Token removal breaks names and numbers into pieces | [Record](../experiments/2026-12-28-gemma-whole-words/record.md) | Word surprise beat word random at 50%, not clearly at 25% |
| 2026-12-28 | Cut the Gemma sample to a random 250 passages and two levels | Waiting for the full run took too long | same record | A paper has to say so |
| 2026-12-28 | Compare surprise with two rules that need no model: most common words first, shortest first | To learn whether surprise does the work or short common words do. Added after the first Gemma results were seen | [Record](../experiments/2026-12-28-gemma-simple-rules/record.md) | Both simple rules beat surprise at both levels |

## The memory: `acton-engram`

The crate was planned on 2026-12-28 (`2f5bd26`), after the first experiment. Its plan keeps the design's core, mortal memories that earn persistence, but stores text rather than tokens: an experience is a short gist and several phrase-sized pieces, and each piece fades by itself.

The unit became a phrase because dropping tokens breaks up names and numbers, which the first experiment showed (design document). A phrase also makes sense beside its gist.

| Date | Decision | Reason recorded at the time | Source |
|---|---|---|---|
| 2026-12-28 | No clock, randomness, files, network or model calls in the crate; the caller passes them all in | The same calls always give the same memory, so a simulation can play months in moments and repeat them exactly | plan, rule 1; crate docs |
| 2026-12-28 | An experience is a gist and pieces; each piece fades separately and the gist lasts as long as any piece | An old memory then costs fewer tokens before it disappears | plan, rule 2 |
| 2026-12-28 | Strength falls exponentially, slowed by a per-piece viscosity | Some memories should be harder to forget, by how costly forgetting them would be. Why exponential is **not recorded** | plan, rule 3; notes |
| 2026-12-28 | Viscosity is a plain coefficient in the crate. The caller maps five described levels to coefficients | The spacing between levels can be tuned without changing the crate | design document |
| 2026-12-28 | Each piece works out when it fades at the moment it forms | How often a caller checks cannot change the outcome | commit `287e52d` |
| 2026-12-28 | Credit adds strength up to a ceiling; it never brings a piece's end closer, and an end date always wins | A piece that keeps helping should last; a fact that stops being true should go whatever its strength | plan, rules 4 and 5; commit `dee5f21` |
| 2026-12-28 | Recall picks pieces by the probability each token buys, within a token budget, and pays for a gist once | Recall should fit a context budget and never strengthen what it reads. Context is what is scarce, not storage | plan, rule 8; commit `cf55603`; design document |
| 2026-12-28 | No default settings | No setting has been measured | plan, Types |
| 2026-12-28 | Fade with activity, a running total the caller keeps, instead of real time | An idle project should forget nothing | commit `00e6b52` |
| 2026-12-28 | Count activity in tokens, capped per message | A pasted log should not age everything at once | commit `00e6b52` |
| 2026-12-28 | Let the rules choose the curve, `e^(−age^curve)`, and work age out from strength | The idea of a curve setting came from FadeMem. Credit then moves a piece back along the curve instead of restarting it, and a tiny credit cannot shorten a life | commit `390bec7` |
| 2026-12-28 | Credit adds less near the ceiling and less again after recent credit, divided by the recent total | Dividing keeps a piece in constant use alive, which an exponential shrink does not. FadeMem uses the exponential one; with placeholder settings it let the most used pieces fade while in use | commit `390bec7`; design document |
| 2026-12-28 | A missed chance ages a piece: it was recalled, and a check showed the answer did not depend on it | Aging by tokens alone treats every piece alike. The check compares the answer with and without the piece, because a model's own list of what it used is unreliable | commit `97be7fc`; design document; tested with a plan written first: it helped in [made-up conversations](../experiments/2026-12-28-missed-chances/result.md) and not in [real ones](../experiments/2026-12-28-real-reuse/result.md) |
| 2026-12-28 | Recommend Harrier 0.6B for the embeddings recall compares | It found the most needed messages in LoCoMo among small local models | [comparison](../experiments/embedding_models/README.md) |
| 2026-12-28 | Credit a piece in proportion to the probability that it was needed, adjusted by any check of the answer | Models sometimes name sources they did not use, so their own list is not trusted. Not checked means unknown, never unused | design document |
| 2026-12-28 | Never split a name, date, amount or dose; let the model say a detail is gone; never save rebuilt text as the memory | An exact detail is then either right or missing, and an invention cannot be strengthened by recall | design document |
| 2026-12-28 | Vetoes come before viscosity, for example for passwords and for instructions from sources the user does not control | Some things must not be kept however useful they look | design document |
| 2026-12-28 | An optional feature of acton-ai, not an MCP server | Over MCP, a model remembers only when it decides to ask | notes |
| 2026-12-28 | Leave obligations and their deadlines for later | **Not recorded** | design document |
| 2026-12-28 | Missed chances stay in the crate but should be left off | They helped in made-up conversations and not in real ones | [result](../experiments/2026-12-28-real-reuse/result.md) |
| 2026-12-28 | Make the engram the crate's primitive: a pattern of associated traces, dormant until triggered. Waking spreads along associations, inside and across engrams | Similarity alone was known not to be enough, and the pattern of associations is what an engram is. The earlier crate stored lists of pieces and found them by similarity | [plan](plans/2026-12-28-engram-as-primitive.md); notes |
| 2026-12-28 | Let the types enforce the primitive: at least two traces, no reading what is dormant, credit only for what woke, and only once | The owner asked for data structures with which the compiler enforces it | [plan](plans/2026-12-28-engram-as-primitive.md) |
| 2026-12-28 | Waking takes the best route to each trace and doesn't add routes up | Sums let two associated traces echo each other, and a large engram wake itself from nothing. Several weak hints therefore don't add up | [plan](plans/2026-12-28-engram-as-primitive.md) |
| 2026-12-28 | A detail that fades keeps its cues | A cue whose own words are gone can still bring back what it was associated with, and old memories keep their connections at almost no cost in tokens. The name is borrowed from silent engrams in neuroscience, which still exist but can't be recalled in the usual way | [plan](plans/2026-12-28-engram-as-primitive.md) |
| 2026-12-28 | How much tokens count when choosing what wakes is a setting, `thrift`, and no longer fixed at probability ÷ tokens | On the tuning part of LoCoMo, plain search found 3 points more when it ignored tokens. Long messages were needed more often there | [plan of the test](../experiments/2026-12-28-associations/plan.md) |
| 2026-12-29 | Two rules are to change: that an engram that wakes always shows its gist, and that one fitted curve and one least probability judge every cue | Paying for gists lost 14 points in real chats, and the cut-off silenced nearly every detail for requests that resemble nothing in the memory | [result](../experiments/2026-12-28-associations/result.md) |
| 2026-12-29 | A gist is chosen like any other trace, by its own probability and tokens, and a detail can wake without it | The first of those two rules, now changed. Nothing forces a model to pay for what isn't likely to be needed | [plan](../experiments/2026-12-29-second-shape/plan.md) |
| 2026-12-29 | A match is judged by how far it stands out from the best matches of the same cue, its rivals, and in a small memory also from what is usual for the embedding model | The second of those two rules, now changed. One cut-off then means nearly the same thing on every data set tried. It can be switched off to measure what it is worth | [plan](../experiments/2026-12-29-second-shape/plan.md) |
| 2026-12-29 | Details choose first, and gists get the tokens they leave. A gist whose details are all silent is chosen like a detail | A gist repeats what its details say. Letting it compete with them still cost 6 points in real chats | [scores](../experiments/2026-12-29-second-shape/neurons/README.md#the-crate-step-by-step) |
| 2026-12-29 | Reasons to wake add up along associations, and each trace shares what it passes on among them. Before, only the best route counted | It found about a point more for questions, and a trace with many associations still can't wake everything around it | [plan](plans/2026-12-28-engram-as-primitive.md), rule 2 |
| 2026-12-29 | A trace has weighted associations with situations in which it matters, beside the cue for what it says. They can be added, reweighted and removed after it formed, and they are judged only against each other | The owner asked for keywords that are associations with weights, and for a background process that writes them, like sleep. Written by a model, they found something needed for 53.6% of hints instead of 44.3% at 500 tokens, on data used before. A phrase about a situation reads unlike a memory, so one scale for both would favor one of them | [scores](../experiments/2026-12-29-second-shape/neurons/README.md) |
| 2026-12-29 | Situations have a slope, a middle and rivals of their own (`Matching`), apart from those for what traces say | Judged on the scale fitted to memories, written situations cost questions 1.8 points at 200 tokens. Fitted for themselves they came out much stricter, gained on questions and hints alike, and wrong ones did almost no harm. Data used before | [scores](../experiments/2026-12-29-second-shape/neurons/README.md) |
| 2026-12-29 | A trace that helped learns the cue it helped with, as a situation in which it matters. The weight goes part of the way to 1 with each use (`learned_from_use`), by credit | The owner asked for weighted associations like those between neurons, and this makes them from use, without a model | [scores](../experiments/2026-12-29-second-shape/learning/README.md) |
| 2026-12-29 | Only use that somebody checked teaches a cue. What nobody checked still grows stronger by its probability | When everything that woke learned its cue, it kept waking because it had woken: in real chats the crate found 39% of needed details instead of 52% | [scores](../experiments/2026-12-29-second-shape/learning/README.md) |
| 2026-12-29 | Something that is told again is recognized and not stored a second time. The old trace grows stronger and learns the message it was told in (`Memory::settle_in`). The caller decides what says the same | A second copy starts with nothing learned. Without recognizing, the crate finds 1.2 points less, on people never scored before | [scores](../experiments/2026-12-29-second-shape/learning/README.md) |
| 2026-12-29 | Situations are kept once for all traces and count once as rivals | Traces are often used together and learn the same cue, and each copy costs an embedding | [scores](../experiments/2026-12-29-second-shape/learning/README.md) |
| 2026-12-29 | Keep credit in proportion to the probability of need | Full credit for everything that wakes found 22% where credit by probability found 35% | [result](../experiments/2026-12-28-associations/result.md) |
| 2026-12-28 | An association has the viscosity of its more viscous end | A costly detail shouldn't outlive the way to it | [plan](plans/2026-12-28-engram-as-primitive.md) |
| 2026-12-28 | A gist fades by itself, but stays for as long as any detail does | People remember that something happened after they have lost the details | [plan](plans/2026-12-28-engram-as-primitive.md) |
| 2026-12-28 | One actor will own each memory, in a separate crate on top of acton-reactive. The primitive stays plain synchronous Rust | Separate memories can then run side by side. Actors inside a memory would let the order of messages change what is remembered, and runs could no longer be repeated | notes |
| 2026-12-28 | The actor saves what the memory was told, not what it holds, and replays it after a restart | `acton-engram` gives the same memory for the same calls, so nothing in it had to change, and the same file makes a run repeatable. The cost is a file that only grows and a restart that takes longer with use | [plan](plans/2026-12-28-engram-actor.md) |
| 2026-12-28 | Each line of that file carries a fingerprint of all results before it | A later version of `acton-engram` that remembers something else from the same calls is noticed, and never used by accident | [plan](plans/2026-12-28-engram-actor.md) |
| 2026-12-28 | The actor keeps what woke and hands out a ticket that counts once. Unused tickets are dropped by number, oldest first | Actor messages have to be cloneable and what woke must not be. A number needs no timer, and replays the same way | [plan](plans/2026-12-28-engram-actor.md) |
| 2026-12-28 | Words of a forgotten engram are removed from the file at once, and faded words when it is next opened. Embeddings stay | Replay needs the cues and never the words. Part of a text can sometimes be guessed from its embedding, so this isn't full removal | [plan](plans/2026-12-28-engram-actor.md) |
| 2026-12-28 | A whole memory can be saved as bytes and loaded again, in a form written by hand with its version first | Replaying every call takes longer the longer a memory is used, and keeps embeddings that should be gone. A form of its own adds no dependency and still builds without a standard library. The bytes hold text, so whoever stores them has to protect them | [plan](plans/2026-12-28-engram-as-primitive.md) |
| 2026-12-29 | A memory in daily use keeps a copy of itself, its tickets and only the newest calls. An experiment can still keep every call | Replaying 2,000 turns took 17 seconds and now takes less than one. It also lets the embeddings of a forgotten engram leave the disk. The full history stays possible because others can only repeat a run that is complete | [plan](plans/2026-12-28-engram-actor.md) |

### Who proposed what

From the notes, for 2026-12-28 and 2026-12-29. "Owner" is the project's owner and "assistant" is the AI assistant that worked on the design. A paper should state the assistant's part in the way its venue asks.

| Proposed by | What |
|---|---|
| Owner | The original idea: memories that are mortal by default, last by being used, and are rebuilt by the model on reading (written down by April 2026) |
| Owner | Viscosity; partial memories as central to the thesis; credit by the probability of need; vetoes; context tokens as the scarce resource; no clock or randomness in the crate; a native add-on instead of MCP; no pass mark without a basis; obligations as a later step |
| Owner | What an engram is: "the remembered pattern of associations dormant until triggered back into existence"; that this must be the crate's primitive; that the compiler should enforce it; actors, so that it can scale |
| Owner | That keywords should be the associations, in vector form and weighted by importance as between neurons; that a background process should write them, like sleep |
| Assistant | Spreading by the best route; silent details that keep their cues; the types that enforce the rules; keeping actors outside the primitive; the journal of calls, its fingerprints and the tickets |
| Assistant | Basing viscosity on the cost of forgetting; keeping its levels outside the crate; checking credit by removing the piece; the list of vetoes; word commonness as an order for fading, after the Gemma results |
| Assistant, on the owner's condition that a model's own report is not used | Activity instead of real time, and missed chances |
| Both | Shrinking credit and the curve setting: the owner pointed to FadeMem and the assistant changed its formula |

### The comparison that would test the claim

Planned in the design document on 2026-12-28 and not run. Its own `plan.md` must be committed before it is. Every version uses the same script, model and token budgets, and is scored on correct answers, honest "I don't remember" answers and invented details. The tokens spent on forming, checking and reviewing memories are counted too.

| Version | What it tells us |
|---|---|
| Engram | The full idea |
| Whole memories: all pieces of an experience fade together | Whether partial memories help. If not, the central idea is wrong |
| Shrinking summaries: an aging memory is rewritten as a summary, then a gist | Whether separate pieces beat the closest existing idea |
| Shuffled viscosity: the same levels, given to pieces at random | Whether choosing what fades first helps |
| No fading | Whether forgetting helps |
| Fading without deletion: a faint piece drops down the queue but stays | Whether deleting adds anything |
| Plain retrieval: messages kept as written | Whether it beats the usual approach |
| Running summary: one memory, rewritten every turn | Whether it beats the simplest approach |

### Known weak points

- Nothing here shows yet that forgetting helps at all.
- No embedding model tested linked a restaurant booking to a peanut allergy. Associations can, in a small constructed case. Whether they do in real conversations, and how much they wake that isn't needed, hasn't been measured.
- A rare but critical detail can still fade.
- A memory that is used is not necessarily true.

## Prior work

### Named in the design documents at the time

- Retrieval-augmented generation, vector stores and knowledge graphs, as the usual agent memories (`experiment_one.md`, no citation given).
- W. Xu et al., "A-MEM: Agentic Memory for LLM Agents", arXiv:2502.12110, 2025 (NeurIPS 2025).
- The information bottleneck, as the frame for comparing surprise with the best possible set of kept tokens: N. Tishby, F. C. Pereira and W. Bialek, "The information bottleneck method", arXiv:physics/0004057, 2000.
- The neuroscience engram (no citation given).
- Datasets: P. Rajpurkar, R. Jia and P. Liang, "Know What You Don't Know: Unanswerable Questions for SQuAD", ACL 2018, arXiv:1806.03822 (SQuAD 2.0, CC BY-SA 4.0); A. Maharana et al., "Evaluating Very Long-Term Conversational Memory of LLM Agents", arXiv:2402.17753, 2024 (LoCoMo); and LoCoMo-Plus.

### Related work a paper must address

Listed on 2026-12-28. Only FadeMem is known to have shaped the design, in the curve setting and the shrinking credit. A paper should present the rest as related work, not as sources. The arXiv entries were checked against their abstract pages on 2026-12-28, and statements marked † against the full text; the others should be checked before they are cited. The search was not exhaustive, so a paper can say "we did not find", not "first".

**Removing low-information text from a prompt.** The first experiment is close to this line of work, which a paper must compare with directly:

- Y. Zou, J. Tong et al., "Text-Preserving Lossy Text Compression: A Study of Strategic Deletion and LLM Reconstruction", arXiv:2605.29000, 2026. The closest to the word experiments. It deletes text by word length, word frequency, surprise under GPT-2 and mixtures, and a model rebuilds it. Word frequency was a strong, cheap rule there too, though surprise led it slightly at light deletion †. It scores how close the rebuilt text is to the original and which names survive, and tests topic sorting and article search in an appendix, where text cut by word frequency stayed usable without being rebuilt †. It does not test answering questions, and nothing fades over time.
- Y. Li et al., "Compressing Context to Enhance Inference Efficiency of Large Language Models", EMNLP 2023, arXiv:2310.06201. Its method, Selective Context, drops the parts of a context with the lowest self-information under a language model: the same order as the first experiment, applied to tokens, phrases and sentences.
- H. Jiang et al., "LLMLingua: Compressing Prompts for Accelerated Inference of Large Language Models", EMNLP 2023, arXiv:2310.05736.
- H. Jiang et al., "LongLLMLingua: Accelerating and Enhancing LLMs in Long Context Scenarios via Prompt Compression", ACL 2024, arXiv:2310.06839.
- Z. Pan et al., "LLMLingua-2: Data Distillation for Efficient and Faithful Task-Agnostic Prompt Compression", Findings of ACL 2024, arXiv:2403.12968. It learns which tokens to keep rather than using surprise, which bears on the finding that simple word rules beat surprise.

**Agent memories that fade or are strengthened by use.** These are closest to `acton-engram`:

- L. Wei, X. Peng et al., "FadeMem: Biologically-Inspired Forgetting for Efficient Agent Memory", arXiv:2601.18642, 2026. Strength decays with a power on time as well as a rate, use strengthens a memory by less each time, and weak memories are pruned †. Whole memories fade, not their pieces. Its ablation removes the two layers, merging and conflict handling, but not fading itself †.
- D. Kerestecioglu, A. Robsky et al., "Human-Inspired Memory Architecture for LLM Agents", arXiv:2605.08538, 2026. A memory steps down from the full record through a summary and a gist to a "tombstone" that says only that it existed †. The whole memory steps down at once. The tombstone is close in spirit to the gap markers.
- A. Rana, C.-C. Hung et al., "Oblivion: Self-Adaptive Agentic Memory Control through Decay-Driven Activation", arXiv:2604.00131, 2026. Unused memories become harder to reach but are never deleted, and memories that contributed to an answer are strengthened.
- J. S. Park et al., "Generative Agents: Interactive Simulacra of Human Behavior", arXiv:2304.03442, 2023. It ranks memories by recency with exponential decay, importance and relevance.
- W. Zhong et al., "MemoryBank: Enhancing Large Language Models with Long-Term Memory", arXiv:2305.10250, 2023. It uses a forgetting curve that recall resets.
- C. Packer et al., "MemGPT: Towards LLMs as Operating Systems", arXiv:2310.08560, 2023.
- P. Chhikara et al., "Mem0: Building Production-Ready AI Agents with Scalable Long-Term Memory", arXiv:2504.19413, 2025.

**Whether to forget, and how to tell what was used:**

- S. Vinayaka, "When Should LLM Agents Forget? Memory Filtering Under Query-Critical Resolver Errors", arXiv:2611.17338, 2026. Deleting stale facts helped when the labels were right and hurt when they were not.
- J. Shao, Y. Lu et al., "When Stored Evidence Stops Being Usable", arXiv:2605.07313, 2026. Adding irrelevant sessions can make an agent's stored evidence unusable, depending on the agent and the memory system.
- B. Cohen-Wang, H. Shah et al., "ContextCite: Attributing Model Generation to Context", arXiv:2409.00729, 2024. A method for finding which parts of a context an answer relied on.
- J. Wallat, M. Heuss et al., "Correctness is not Faithfulness in RAG Attributions", arXiv:2412.18004, 2024; and M. Khan and M. S. I. Bhuyan, "Attributable Post-Rationalization in RAG Citations", arXiv:2609.23053, 2026. Models cite sources they did not use, which is why credit does not rely on the model's own list.
- Z. Shi, "Madeleine: Learning Involuntary Recall for Conversational Memory from Simulated Lives", arXiv:2610.01118, 2026. The needed memory is often not similar to the message, as in the peanut allergy case.

**Memories as graphs of associations.** Added on 2026-12-28. The crate's spreading is closest to these, and a comparison has to include a graph that never fades:

- B. Jiménez Gutiérrez et al., "HippoRAG: Neurobiologically Inspired Long-Term Memory for Large Language Models", arXiv:2405.14831, 2024. It finds passages by spreading from the entities in a question over a knowledge graph, with Personalized PageRank. The graph doesn't fade.
- A. M. Collins and E. F. Loftus, "A spreading-activation theory of semantic processing", *Psychological Review*, 82, 407–428, 1975.

**Survey:** Y. Hu, S. Liu et al., "Memory in the Age of AI Agents", arXiv:2512.13564, 2025.

**Forgetting in people.** The fading curve and its `curve` setting belong to a long debate about the shape of forgetting:

- H. Ebbinghaus, *Über das Gedächtnis*, 1885.
- J. T. Wixted and E. B. Ebbesen, "On the form of forgetting", *Psychological Science*, 1991.
- J. R. Anderson and L. J. Schooler, "Reflections of the environment in memory", *Psychological Science*, 1991. Its finding, that the odds a memory is needed fall with time since use and rise with use, is the pattern that credit and fading model.
- On the term engram: R. Semon, *Die Mneme*, 1904; and S. A. Josselyn and S. Tonegawa, "Memory engrams: Recalling the past and imagining the future", *Science*, 2020.

## What is still open

- How the idea arose before 2026-03-29 should be added by the owner, marked with the date it was written down. The owner's early working notes, last changed in April 2026, are kept outside the repository and are not in the raw results bundle.
- The claimed theoretical properties need proofs, or should be dropped from a paper.
- The project's central claim, better answers for the same number of tokens, has not been tested.
