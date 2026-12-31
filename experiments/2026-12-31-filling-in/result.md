# Result: the main point survives more often, and filled-in words are only partly recognizable

Run once in the night of 2026-12-30 to 31 (local time) by [the plan](plan.md), at commit `75c919a`, on LoCoMo's seven test conversations. Those had been used before with nothing forgotten, so this isn't proof on new data.

**Main measure: a gain.** With half of all tokens forgotten and the model free to fill in the rest, the crate kept the main point in **61.7%** of 400 questions, and whole messages in **48.5%: +13.2 points [8.5, 18.6]**, as the mean over limits from 60 to 1,200 tokens. The crate was ahead in every conversation: p = 0.016 is the lowest that seven can give.

**Recognizing what was filled in: it holds, and it is weak.** For the same question, the model was surer with the detail than without it in **73.8%** of 700 cases [71.7, 76.0], where chance is 50%. As a sign on its own, looking up which words of the answer are in the memory works better. Both together work best.

## Real memories, half forgotten

Shares of the 400 questions, by how many tokens of memory were shown at most. Whole messages, pieces and the crate all forgot during the conversation, by the same rule for what goes first.

| Main point kept | 60 | 120 | 300 | 600 | 1,200 | Mean |
|---|---|---|---|---|---|---|
| **The crate** | 45.2% | 59.5% | 66.0% | 69.0% | 68.8% | **61.7%** |
| Plain pieces | 40.0% | 54.5% | 63.0% | 65.0% | 70.0% | 58.5% |
| Whole messages | 22.0% | 41.5% | 53.8% | 60.5% | 64.5% | 48.5% |
| Whole messages, nothing forgotten | 26.5% | 51.0% | 68.0% | 72.2% | 78.8% | 59.3% |

| Right answer | 60 | 120 | 300 | 600 | 1,200 | Mean |
|---|---|---|---|---|---|---|
| **The crate** | 30.5% | 42.0% | 46.8% | 50.7% | 53.0% | **44.6%** |
| Plain pieces | 26.0% | 36.2% | 45.0% | 49.5% | 52.8% | 41.9% |
| Whole messages | 10.5% | 28.7% | 36.2% | 43.2% | 45.5% | 32.9% |
| Whole messages, nothing forgotten | 14.5% | 35.0% | 49.2% | 56.0% | 62.0% | 43.4% |

![Two charts of the shares above by token limit. The crate is above whole messages with half forgotten at every limit, and the lead shrinks. Whole messages with nothing forgotten start low and end highest.](curve.svg)

*Engram is the crate. The bands are 95% ranges, from drawing conversations and then questions. The scale of the tokens is logarithmic.*

With exactly the needed messages it was 88.2% and 71.2%, and with no memory at all 19.0% and 6.5%.

The crate minus each rival, as the mean over the five limits. Holm's correction is over the three rivals.

| Rival | Main point kept | p, corrected | Right | p, corrected | Wrong | p, corrected |
|---|---|---|---|---|---|---|
| Whole messages, half forgotten | **+13.2 [8.5, 18.6]** | 0.016, 0.047 | +11.8 [7.5, 16.4] | 0.016, 0.047 | −9.0 [−13.3, −4.7] | 0.016, 0.047 |
| Plain pieces, half forgotten | +3.2 [0.8, 5.5] | 0.031, 0.062 | +2.7 [0.5, 5.0] | 0.016, 0.047 | −0.6 [−3.0, 2.4] | 0.66, 0.66 |
| Whole messages, nothing forgotten | +2.4 [−1.3, 5.7] | 0.12, 0.12 | +1.2 [−3.4, 5.7] | 0.81, 0.81 | −2.5 [−5.9, 1.3] | 0.12, 0.25 |

- **Most of the gain comes from storing small pieces.** Plain search over pieces that are forgotten by the same rule has most of it. What the crate adds to that is small.
- **The advantage shrinks as more tokens are shown.** For right answers against whole messages with half forgotten it was +20.0 at 60 tokens, +13.2 at 120, +10.5 at 300, and +7.5 at both 600 and 1,200. For the main point nothing clear is left at 1,200 (+4.2 [−2.9, 12.9]).
- **Against whole messages that forgot nothing, it depends on the limit.** For right answers the crate was ahead at 60 (+16.0 [9.5, 22.2]) and 120 tokens (+7.0 [1.1, 12.8]), level or a little behind at 300 and 600, and behind at 1,200 (−9.0 [−15.3, −3.1]). With enough room to show them, what was forgotten is missed.
- **This closes a gap in [the BEAM test](../2026-12-30-beam/result.md).** There, whole messages had been cut at the end, which could have favored the crate that forgets by itself. Here they forgot during the conversation too, and the gain stayed.

With one limit at a time, five comparisons and seven conversations, no corrected p can be below 0.078. So the ranges for single limits are descriptions.

## What filling in changes

At 300 tokens, compared with the earlier prompt that says "don't guess":

| Memory, half forgotten | Right | Main point kept | Wrong |
|---|---|---|---|
| The crate | +7.8 [3.6, 11.8] | +12.8 [7.0, 18.1] | +19.0 [14.1, 24.1] |
| Whole messages | +4.8 [1.9, 7.9] | +11.2 [6.8, 15.7] | +26.2 [21.4, 31.2] |

A model that may fill in gives more right answers and keeps the main point more often. It also gives many more wrong answers. Which prompt is better depends on what a wrong answer costs.

## Can filled-in answers be recognized?

AUC: how often a remembered answer looks better than a filled-in one to another question. 0.5 is chance and 1 is perfect.

| Sign | Against the answer's words lost | Against its pieces lost | Against things never said |
|---|---|---|---|
| Least likely word | 0.70 [0.68, 0.73] | 0.68 [0.65, 0.72] | 0.71 [0.67, 0.76] |
| Share of the answer's words that are in the memory | 0.83 [0.81, 0.85] | 0.76 [0.73, 0.79] | 0.71 [0.67, 0.76] |
| Both together, weighted on the tuning conversations | 0.87 [0.84, 0.89] | | |

- **The plan called the idea useful if probability beats looking the words up, or adds to it.** It doesn't beat it. It seems to add to it (0.87 against 0.83), but we didn't test that difference. Without the denials ("she didn't"), the last column is 0.67 [0.61, 0.72] for probability.
- **The model is often sure of what it makes up.** With the detail lost, the least likely word still had a median probability of about 0.91, and with it close to 1.
- **A limit doesn't notice much.** Limits that were set to doubt few remembered answers noticed 15%, 22% and 32% of the filled-in ones, and doubted 3%, 6% and 12% of the remembered ones.
- Among guesses, the probability hardly tells right ones from wrong ones: 0.60 [0.53, 0.66].
- **In real memories it is the other way around.** There, probability tells right answers from the others better than the words do: 0.59 to 0.67 against 0.54 to 0.62 for the crate, depending on the limit. An answer can use words from the memory and still be wrong.

So an agent could mark an answer as unsure when its words aren't in what it recalled, or when the model gave one of them a low probability. That would catch some of the filled-in details and miss many.

## How well the judges agree

Sonnet judged 5,212 different answers. Cohen's kappa over five verdicts, on 250 of them: with itself 0.78 [0.72, 0.84] and with Opus 0.79 [0.73, 0.85], or 85% equal verdicts in both cases. In the tuning part it was 0.85 and 0.83. Most differences are about how incomplete an answer is.

Qwen, the judge of the earlier tests, read the same 250. With Sonnet it has a kappa of 0.75 [0.67, 0.82] over right, incomplete and wrong, and 0.72 [0.63, 0.80] on the main point. They call nearly as many answers right (76 and 74). On the main point Sonnet is stricter: Qwen saw it kept in 34 answers where Sonnet didn't, and the other way around once. So the shares above would be higher with Qwen as the judge. The sample is too small to say if the differences between memories would change.

The judges didn't know which memory an answer came from, so their mistakes should hit all versions alike.

## What ran

| | |
|---|---|
| Code | `75c919a`; `engram-replay` built at `13b6c99`, with no change to the crates between the two |
| Answers | Gemma 4 26B-A4B, Q4_K_M (SHA-256 `f2c28b3dc4776931ac6f879e11f203dec637ea0f14267a86ec8f6165f63f293f`), llama-server 1.1.1-dev (commit unknown), thinking off, temperature 0, 19:51 to 22:56 local time without interruption |
| Verdicts | `claude-sonnet-5-6` and `claude-opus-5-6` through Claude Code 2.1.334, 23 calls, 22:56 to 23:00. Every reply fit at the first try |
| Statistics | R 4.6.1, without lme4, so the odds from the mixed model are missing |

The scores of every answer are in [`raw/`](raw), without any text of the conversations: `test.csv` for the shares, `test-words.csv` for the probability of each word, and `test-agreement.csv` for the judges. `Rscript curve.R raw/test.csv curve.svg` draws the picture again, `Rscript sure.R raw/tuning.csv raw/test.csv` repeats the part on recognizing, and `Rscript ../2026-12-29-answers/kappa.R raw/test-agreement.csv` the kappas.

**Changes of plan:** none since the test part began.

## Limits

- LoCoMo's seven conversations were used before, and its conversations were written by models. A test on new conversations has to confirm this.
- One answering model. How honest its probabilities are is its own property.
- Claude wrote the crate and the scripts, and other Claude models judged. No person has checked the verdicts.
- The questions have an answer in the conversation. How often each memory answers questions about things never said wasn't compared here for half-forgotten memories.
