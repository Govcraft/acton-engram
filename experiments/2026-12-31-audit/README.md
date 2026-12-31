# Audit: which results can be cited

**2026-12-31.** The owner asked for every result to be checked again, after two versions in a run had shared a file and spoiled part of the scores. This is the one list of what holds. Where a write-up and this list differ, this list counts.

A result is **sound** if its figures come out again from the raw scores, and none of the checks below found an error that touches it. That doesn't make it strong: the last column says what it can't show. **Withdrawn** figures must not be used at all.

## The list

### With a model that answers

"Crate" is the memory that forgets piece by piece. "Gain" is over memory that keeps or drops whole messages, in points of right answers.

| Result | Status | Figures | What it can't show |
|---|---|---|---|
| [REALTALK](../2026-12-31-new-people/result.md) ([scores](raw/realtalk-first-run.csv)), 10 chats between real people, never used before, half forgotten | **Sound** | **No confirmed gain.** Right +0.7 [−3.0, 4.6], p 0.66. Main point +1.2 [−2.9, 5.8], p 0.53. Whole messages with nothing forgotten were 4.1 points better than the crate | A lead below about 6 points could be missed. At 60 tokens the crate was 9.0 points ahead, but that is one of five limits and wasn't a main measure. With all words kept, at 300 tokens, it had 6.8 points more wrong answers (p 0.039, or 0.078 corrected) |
| [BEAM](../2026-12-30-beam/result.md), 744 questions, never used before, half forgotten | **Sound** | Gain +5.4 [1.4, 9.6], p 0.0012. Wrong answers +0.0 [−3.6, 3.6] | The +10.8 for the crate that forgets by itself isn't like with like: it chose during the conversation, and whole messages at the end. Don't cite it as a gain over whole messages. More invented answers (+4.7 [−0.6, 10.5]) are open |
| [LongMemEval](../2026-12-29-answers/result.md), 414 questions, nothing forgotten | **Sound** | Gain +10.9 [6.2, 15.9] | Plain search over the same pieces gains +10.2, so this shows that small pieces help, not that the crate does. The data had been used for tests of recall |
| [LoCoMo](../2026-12-29-answers/result.md), 1,489 questions, nothing forgotten | **Sound** | **No gain.** +0.7 [−2.8, 4.0] at 300 tokens. +8.6 [5.0, 12.2] at 120, which was the second limit | The data had been used for tests of recall |
| [Filling in](../2026-12-31-filling-in/result.md), LoCoMo's seven test conversations, half forgotten | **Sound** | Main point +13.2 [8.5, 18.6], right +11.8 [7.5, 16.4], both p 0.016 | The conversations had been used before, so it is no proof on new data. With seven conversations p can't be lower than 0.016. Against plain pieces the gain is +2.7 |
| [Inside a live loop](../2026-12-31-emergent-loop/result.md), LongMemEval again | **Sound** | Same as the scripts: +0.0 [−3.1, 3.1] | Used questions. It shows that the loop works, and nothing new about the memory |
| [Forgetting](../2026-12-30-forgetting/result.md) (three runs) and [finishing](../2026-12-30-finishing/result.md), three tuning conversations | **Sound, for choosing only** | As published | Settings were chosen on these. Never a proof |
| [Shorter details](../2026-12-31-shorter-details/tuning.md): all words, 10%, and needed messages in full | **Sound, for choosing only** | As published | Three tuning conversations |
| Shorter details: 5% and 2%, **first run** | **Withdrawn** | None | See [the mistake](#the-mistake) |
| Shorter details, [**repeated**](../2026-12-31-shorter-details/tuning.md#the-repeat), all versions | **Sound, for choosing only** | The crate at 5% against itself: +1.6 [−1.8, 5.7]. Against whole messages at 5%: +3.2 [−1.9, 9.5], where both keep all words +12.3 [4.5, 20.7] | Three tuning conversations. Don't mix its figures with those of the first run |
| 5% as the best share | **Sound, for choosing only** | In the repeat, 5% had the most right answers for both sides | It was first chosen from void scores, and REALTALK used it because of them. The repeat happens to agree |
| REALTALK: plain pieces, **first run** | **Withdrawn** | None | See [the mistake](#the-mistake). The crate seemed far ahead of them, which was wrong |
| REALTALK: plain pieces, [**repeated**](../2026-12-31-new-people/result.md) | **Sound** | **No gain** over plain search on the same pieces: right −0.7 [−3.1, 1.6], main point −2.4 [−4.8, 0.2] | A second measure, planned without a claim |

### Without a model: needed details found

These count whether a needed detail is shown. They say nothing about answers.

| Result | Status | Figures | What it can't show |
|---|---|---|---|
| [Learning from use](../2026-12-29-second-shape/learning/README.md), 728 WildChat people never scored before, 120 tokens | **Sound** | Crate 61.4%. +3.5 [2.4, 4.5] over similarity plus keywords, +13.0 [11.5, 14.5] over whole messages | What was "needed" is worked out from what people said again, not judged |
| The same on 260 people | **Sound, for choosing only** | +6.0 [4.6, 7.6] | They chose the settings |
| [Fair test before learning](../2026-12-29-second-shape/fair/README.md) | **Sound** | **No gain.** WildChat +0.5 [−0.3, 1.4] | |
| [Associations](../2026-12-28-associations/result.md) | **Sound** | **Worse** than the published recipe: −11.0 [−11.9, −10.1]. The claim that associations find hints was corrected on 2026-12-29 and stays withdrawn | The crate has changed since |
| [Real reuse](../2026-12-28-real-reuse/result.md) and [missed chances](../2026-12-28-missed-chances/result.md) | **Sound** | As published. Missed chances helped only in made-up conversations | The programs are gone from `main` and have to be built from the commits named there |
| [Embedding models](../embedding_models/README.md) | **Not checked** | | No plan came before the first run, and we didn't work out its tables again. Don't cite it as more than how we chose |

### Losing words from a passage, the first experiment

| Result | Status | What it can't show |
|---|---|---|
| Seven runs with [Llama](../2026-03-29-llama-token-removal/record.md), GLM ([1](../2026-03-29-glm-cross-model/record.md), [2](../2026-03-30-glm-gap-markers/record.md), [3](../2026-03-31-glm-reconstruction-prompt/record.md)) and Gemma ([1](../2026-12-28-gemma-whole-words/record.md), [2](../2026-12-28-gemma-simple-rules/record.md)) | **Sound**, with the dated corrections in the notes | None had a written plan before it. Text with gap markers is longer than text without, so the gain of markers isn't at equal length. The rules that the two Gemma runs share have exactly the same scores in both, so the second isn't a repeat of the first |

## The mistake

`answers.py` gave each version files named after it, and cut the name at the last dot. `…common0.05` and `…common0.02` both became `…common0`, and so did `…common0.1`. Versions then read each other's files. It came in with PR 60 and was fixed in PR 76. Only versions with a dot in their name could be hit, and only two runs had such names.

We played each mistake again on paper, without a model, to be sure what happened (`inputs.py` with `as-if`):

| Run | What the versions really used | What it did |
|---|---|---|
| Shorter details, whole messages at 5% and 2% | What the 10% version remembered | They held 40.1% and 31.5% of the tokens instead of half, so they were treated unfairly |
| Shorter details, the crate at 5% and 2% | The costs of the 10% version, to decide what to forget | At 5%, 134 of 3,402 remembered pieces were wrong. At 2%, 41 pieces were missing and none was wrong |
| REALTALK, plain pieces | What whole messages remembered, read as pieces | They held 24.5% of the tokens instead of half, and the wrong ones |

With these mix-ups assumed, every answer fits. Without them, 3 files of the first run and 5 of the second don't. For the crate at 2% and for whole messages, the answers alone can't show the mistake, because what they really remembered lies inside what they should have. There we go by the code.

**The main comparison of REALTALK used the right files.** All its answers fit their own version.

## What was checked

| Check | How | Found |
|---|---|---|
| Figures | [`recompute.py`](recompute.py) has its own reading, bootstrap and sign-flip test. It covers 82 shares, 56 changes and 8 comparisons without a model, and runs on every change in GitHub | All match. Five of the changes were worked out here first, for the corrected write-up of shorter details |
| The first runs | [`passages.py`](passages.py) scores all 139,500 answers again against the corpus. The older script, run again, gave the same 253 lines | No missing, repeated, empty or wrongly scored answers. All 111 raw files have their recorded checksums |
| What each version was shown | [`inputs.py`](inputs.py) works out again what each version still remembered, and checks that each answer's text fits it, and its token count and limit | Only the versions named above don't fit. Two more answers were flagged, and both are false alarms: one message says the same words twice, and one very long message was shown in two parts. No answer went over its limit |
| Equal terms | The same script counts the tokens held | Versions that forget held 50.0% of the tokens. The crate that forgets by itself held 47.9% on REALTALK, so slightly less than its rival |
| Answers and verdicts | [`verdicts.py`](verdicts.py) joins answers, verdicts and scores with its own code | None missing, doubled or without a verdict. Every verdict matches its score |
| The judge | Which model read each batch | Always the one named. Refusals in other words than the fixed sentence counted as wrong, at most 4 for each version |
| Plans | Commit times of plans against the first scores | Each test since missed chances had its plan first. Changes of plan are written in the plans |
| New data | Which conversations earlier runs had used | REALTALK, BEAM and the 728 WildChat people were new when tested. All are used now |

## What could not be checked

- **A full repeat without a model.** The embeddings and recordings behind the tests of 2026-12-29 and 2026-12-30 were deleted, so the searches can't be played again.
- **What was shown, in full, in some runs.** LoCoMo, forgetting, finishing, and the careful prompt of the filling-in test saved counts but not the text. There, only the weaker check by counts was possible.
- **Some smaller figures.** We didn't work out again the counts made without a model by `count.py`, `during.py` and `kept.py`, or how well word probability and the check against memory do together (0.87).
- **The exact programs** of two runs. The builds of `engram-replay` for BEAM and the third forgetting run, and of the memory in the loop, can't be tied to a commit.
- **That the model saw what was saved.** We check the saved text, not the traffic with the server.
- **The answers can't be repeated word for word.** Asked the same prompt twice, Gemma gave another text in 5 to 21% of the cases.
- **The judges.** No person has judged anything. Models judged, they agree with each other at a kappa of 0.72 or more, and Claude also wrote the crate, the scripts and this audit.

## Limits a paper has to name

- One answering model and one embedding model, on one computer.
- The crate's settings were tuned over many runs, and its rivals had about one setting each.
- The crate learns between the questions of a conversation, and its rivals don't.
- "Half forgotten" counts the tokens of the text. Embeddings, gists, names and dates aren't counted, and the crate holds more of them.
- Most of the gain over whole messages comes from storing small pieces. Only BEAM (+3.3 [0.2, 6.6]) and filling in (+2.7 [0.5, 5.0]) show a gain over plain pieces with half forgotten.
- The one test on new chats between real people found no gain over whole messages, and none over plain pieces.

## What stops this from happening again

[`guard.py`](../2026-12-29-answers/guard.py) stops a run when two versions share a file, when a file holds another version's memory, when a file changed after it was made, when answers are missing, doubled or empty, and when a verdict is missing or unclear. [`test_guard.py`](../2026-12-29-answers/test_guard.py) puts the real mistake back into the script: without the guards it spoils the scores silently, and with them the run stops. GitHub runs it on every change to the experiments.

From now on a figure is called **unchecked** until these scripts have passed on it.

## The two repeats

Both ran on 2026-12-31 at `5f16f15`, with the names fixed, and passed the same checks before any figure was used: `inputs.py`, `verdicts.py`, checksums, and a second count with the code of `recompute.py`. Two things came out of them.

- **A run can't be repeated exactly without its embeddings.** In shorter details, 366 of 5,775 answers of versions that the mistake didn't touch had been shown another text than in the first run. The texts had been embedded again, and small differences there are the likely cause. We ruled out the program and the code, but the first embeddings are gone, so this isn't proven. From now on embeddings have to be kept with a run.
- **Figures of two runs can't be mixed.** The judge was stricter the second time. The same answers, with all needed messages shown, went from 68.8% to 67.3% right. Differences inside a run held up better: 11.9 and 12.3 points for the crate over whole messages.

## Runs that are needed

None to replace spoiled figures. For a paper we would add, and haven't started: a second answering model, a sample judged by a person, and BEAM's comparison with whole messages that also choose during the conversation.
