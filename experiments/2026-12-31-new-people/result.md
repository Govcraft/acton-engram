# On new chats between real people, the lead isn't confirmed

**2026-12-31.** By [the plan](plan.md), which has the rules and the changes. Ten REALTALK chats that no version had seen, 400 questions, half of all tokens forgotten, 60 to 1,200 tokens shown. Checked by [the audit](../2026-12-31-audit/README.md).

**Neither main measure passed.** The crate gave as many right answers as whole messages, and kept the main point as often. It was also no better than plain search over the same small pieces.

## Main comparison

The crate minus whole messages, both half forgotten and without the commonest words, as the mean over the five limits. From the first run and its verdicts, as planned.

| Measure | Change, in points | p | p, corrected |
|---|---|---|---|
| Right answers | +0.7 [−3.0, 4.6] | 0.66 | 1 |
| Main point kept | +1.2 [−2.9, 5.8] | 0.53 | 1 |

Wrong answers: +0.5 [−3.8, 4.8].

## Second measures

All answers were judged a second time, together with those of plain pieces, whose first answers were void. These figures are from the second round.

| Change, in points | Right | Main point | Wrong |
|---|---|---|---|
| The crate − plain pieces | −0.7 [−3.1, 1.6] | −2.4 [−4.8, 0.2] | +1.0 [−1.5, 3.5] |
| Plain pieces − whole messages | +1.6 [−1.3, 5.0] | +3.5 [−0.0, 7.6] | −1.3 [−5.2, 2.7] |
| The crate − whole messages with nothing forgotten | −4.0 [−7.8, −0.4] | −2.8 [−6.6, 1.0] | +2.6 [−1.5, 6.9] |
| The crate − whole messages, second round | +0.9 [−2.5, 4.8] | +1.1 [−2.8, 5.6] | −0.3 [−4.8, 4.1] |

Right answers in percent, second round:

| Tokens shown | 60 | 120 | 300 | 600 | 1,200 |
|---|---|---|---|---|---|
| The crate, half forgotten | 24.5 | 29.0 | 33.0 | 35.8 | 37.0 |
| Plain pieces, half forgotten | 22.5 | 28.5 | 33.5 | 39.8 | 38.5 |
| Whole messages, half forgotten | 16.0 | 26.0 | 34.2 | 38.5 | 40.0 |
| Whole messages, nothing forgotten | 18.8 | 29.2 | 38.5 | 45.2 | 47.2 |

- **The crate adds nothing to small pieces here.** It may keep the main point a little less often (p 0.012, or 0.035 corrected for the three comparisons, but the range reaches 0).
- **Small pieces help where there is little room.** At 60 tokens the crate gave 8.5 points more right answers than whole messages [3.5, 14.5], and plain pieces 6.5 [2.0, 11.2]. From 120 tokens on, nothing clear is left.
- **What was forgotten is missed.** With 600 tokens or more, whole messages that forgot nothing were about 10 points better than the crate.
- **With all words kept,** at 300 tokens, the crate had 7.0 points more wrong answers than whole messages [0.5, 13.0] (p 0.027, or 0.082 corrected), and 6.8 in the first round.

The second measures are many, and only the main ones were planned as a claim. Single small p values here mean little.

## What we don't know

- **Why the lead is gone.** On BEAM and LoCoMo, where models wrote the conversations, the crate was ahead of both rivals. We haven't tested a reason.
- **Whether there is a small lead.** One below about 6 points could be missed.

## How steady is this?

- **The judge.** 8,000 answers were the same in both rounds. The verdict changed for 2.1% on right, 3.6% on the main point and 4.1% on wrong.
- **The judges.** On 250 answers of the second round, Sonnet has a kappa of 0.78 with Opus and 0.72 with itself.
- **The answers.** The 20 versions that weren't spoiled got the same prompts, and their saved answers were used again. So this says nothing about how much the answering model varies.
- **Equal terms.** The crate held 47.9% of the tokens, and its rivals 50.0%.

## What ran

| | |
|---|---|
| Code | First run `b96fd6e`, plain pieces and second round `5f16f15` |
| Answers | Gemma 4 26B-A4B, as in [the fill-in test](../2026-12-31-filling-in/result.md#what-ran) |
| Verdicts | Sonnet 5.6, all answers to a question in one batch. Opus 5.6 read 250 again |
| Data | REALTALK at `48b3ab88` |

The scores are numbers only: [the second round](raw/second-round.csv), [the judges](raw/second-round-agreement.csv) and [the first run](../2026-12-31-audit/raw/realtalk-first-run.csv), whose rows for `pieces-so-far-keep50-common0.05` are void.
