# Result: forgetting piece by piece keeps more right answers than forgetting whole messages

Run once on 2026-12-30 by [the plan](plan.md), at commit `df14aa6`, on 744 questions about 86 conversations that no version had been scored on. 172 of the questions have no answer in the conversation.

**It counts as a gain.** With half of the tokens kept, at 300 tokens, the crate gave **26.7% right answers and whole messages 21.3%: +5.4 points [1.4, 9.6]**.

**More inventing wasn't shown, and isn't ruled out.** Wrong answers were level: +0.0 points [−3.6, 3.6]. So up to 3.6 points more are still possible. There is also [a warning](#a-warning-about-inventing) about questions that have no answer.

## Scores

Right answers are counted on the 572 questions that have one, and wrong answers on all 744.

| Kept | Version | Right, 300 tokens | Wrong | Right, 120 tokens | Wrong |
|---|---|---|---|---|---|
| 50% | Whole messages | 21.3% | 21.1% | 17.5% | 15.1% |
| | Pieces | 23.4% | 19.6% | 20.6% | 16.9% |
| | **The crate** (main measure) | **26.7%** | 21.1% | 21.7% | 17.3% |
| | The crate, forgetting by itself | 32.2% | 22.0% | 25.5% | 18.3% |
| All | Whole messages | 34.1% | 22.8% | 25.9% | 18.8% |
| | Pieces | 32.9% | 21.4% | 28.3% | 18.1% |
| | The crate | 37.8% | 22.8% | 30.6% | 20.2% |
| | Exactly the needed messages | 55.8% | 13.4% | | |

BEAM is hard for this setup. Even with exactly the needed messages, the model answers only 55.8% correctly.

## Second measures

| Comparison | Right, 300 tokens | Wrong | Right, 120 tokens | Wrong |
|---|---|---|---|---|
| The crate − whole messages, half kept | **+5.4 [1.4, 9.6]** | +0.0 [−3.6, 3.6] | +4.2 [0.2, 8.4] | +2.3 [−1.6, 6.3] |
| The crate forgetting by itself − whole messages, half kept | +10.8 [6.4, 15.4] | +0.9 [−3.2, 5.1] | +8.0 [3.3, 12.9] | +3.2 [−1.1, 7.5] |
| The crate − whole messages, nothing forgotten | +3.7 [−0.4, 7.9] | +0.0 [−3.3, 3.3] | +4.7 [0.0, 9.7] | +1.3 [−2.4, 5.1] |
| The crate − pieces, half kept | +3.3 [0.2, 6.6] | +1.5 [−1.6, 4.6] | +1.0 [−1.9, 4.1] | +0.4 [−2.3, 3.0] |
| The crate − pieces, nothing forgotten | +4.9 [0.9, 8.7] | +1.5 [−1.9, 4.8] | +2.3 [−1.2, 5.9] | +2.0 [−1.2, 5.2] |
| The crate, half kept − whole messages, all kept | −7.3 [−12.4, −2.3] | −1.7 [−6.0, 2.6] | −4.2 [−9.4, 1.1] | −1.5 [−5.7, 2.8] |
| The crate forgetting by itself − whole messages, all kept | −1.9 [−6.9, 3.1] | −0.8 [−4.8, 3.4] | −0.3 [−5.2, 4.6] | −0.5 [−4.5, 3.5] |

- **Here the crate adds something to small pieces.** Plain search over the same pieces isn't clearly better than whole messages (+2.1 [−1.9, 6.2] with half kept). On LongMemEval, small pieces explained most of the gain.
- **With nothing forgotten, a gain isn't shown** at 300 tokens, as on LoCoMo.
- **The crate that forgets by itself, with half of the tokens, showed no clear difference from whole messages that forgot nothing.** The range still allows a loss of 6.9 points.

## Why it did better when it forgot by itself

It gave 5.4 points more right answers [1.6, 9.3] than the crate that was cut at the end. On LoCoMo they were level. We looked at this afterwards, without a model, with [`kept.py`](kept.py). For how many questions does a memory still have something of every needed message?

| What goes is chosen | Whole messages | Pieces |
|---|---|---|
| At the end, with every word counted | 27.8% | 53.0% |
| During the conversation | 41.3% | 65.0% |

Choosing during the conversation keeps more of what the questions need. A likely reason is that a word is rare when it is first said, and common once its topic has been talked about at length. So this way keeps what was new at the time. We haven't tested that reason.

**It would help whole messages too.** So a part of the +10.8 points comes from when it was chosen, and not from forgetting in pieces. The main measure doesn't have that problem, because both sides were cut at the end by the same rule. A fair test of the other way needs whole messages that also forget during the conversation.

## A warning about inventing

On the 172 questions whose answer nobody ever said, every reply but "the memory doesn't say" is an invention. We looked at these separately after the scores, at 300 tokens with half kept:

| Version | Invented an answer |
|---|---|
| Whole messages | 10.5% |
| Pieces | 9.9% |
| The crate | 15.1% |
| The crate, forgetting by itself | 15.7% |

The crate minus whole messages is +4.7 points [−0.6, 10.5], and minus pieces +5.2 [0.6, 10.5]. These are some of 14 comparisons on the same questions, so chance could explain them. But [the tuning runs](../2026-12-30-forgetting/result.md) had pointed the same way against pieces. Our goal says "without inventing more details", and this is where the crate could fail it.

**Added on 2026-12-31:** a [permutation test](../2026-12-29-answers/statistics.md) gives p = 0.08 against whole messages and 0.02 against pieces, before correcting for how many comparisons there are. The goal has also changed since. It now ends with "keeping what matters, even when lost details get filled in wrongly". Filling in a detail that was lost isn't the same as answering about something never said, and [the next test](../2026-12-31-filling-in/plan.md) looks at both.

## By kind of question

Looked at afterwards, at 300 tokens with half kept. Right and wrong, in percent:

| Kind | Questions | Whole messages | Pieces | The crate | The crate, by itself |
|---|---|---|---|---|---|
| Facts that were told | 121 | 37.2 / 26.4 | 38.0 / 18.2 | 46.3 / 16.5 | 54.5 / 17.4 |
| Facts that changed | 171 | 24.0 / 34.5 | 26.3 / 35.7 | 32.2 / 31.6 | 32.2 / 36.3 |
| Several sessions | 110 | 10.0 / 26.4 | 13.6 / 20.9 | 11.8 / 28.2 | 20.0 / 29.1 |
| Times | 170 | 14.7 / 11.2 | 16.5 / 13.5 | 17.1 / 15.3 | 24.1 / 12.9 |

## How it ran

- **Nothing differed from the plan** in the data, settings, prompts or scripts. It ran without a restart.
- **The judge** read 1,766 different answers, and gave a clear verdict on each. Claude read 100 without knowing the versions, before any score was opened, and disagreed with 4. The judge was too strict in all 4.
- **Scores for every question** are in [`raw/beam.csv`](raw/beam.csv), SHA-256 `7d31a16c7b05ed826cb3819ddb2822d98516c8d6140d679b98d0ad8a5972432c`. [`raw/places.csv`](raw/places.csv) counts how many of the needed messages each version showed, in part (`started`) or whole (`complete`). [`rescore.py`](../2026-12-29-answers/rescore.py) makes every score and range again from the first file, without a model.

The plan names the limits: models wrote these conversations, all questions come after them, and there is one answering model and one judge.
