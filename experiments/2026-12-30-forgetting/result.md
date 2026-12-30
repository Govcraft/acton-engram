# Result: forgetting pieces keeps more answers than forgetting whole messages

**This is exploration on LoCoMo's three tuning conversations, and proves nothing yet.** Run on 2026-12-30 by [the plan](plan.md), at commits `c72603b` and, for the crate, `66427fa`. What had the most common words went first.

**With as much forgotten, the crate gave 10.6 to 11.7 points more right answers than whole messages**, in all four comparisons. More wrong answers weren't shown, but the ranges still allow up to 6 points more.

| Kept | Tokens shown | Whole messages, right | Pieces | The crate | The crate minus whole messages: right | wrong |
|---|---|---|---|---|---|---|
| 50% | 300 | 40.5% | 49.1% | **51.4%** | +10.9 [3.1, 19.7] | −0.2 [−5.4, 4.1] |
| 50% | 120 | 31.9% | 39.2% | **43.6%** | +11.7 [3.7, 20.0] | −0.4 [−3.6, 2.7] |
| 25% | 300 | 25.7% | 34.3% | **36.4%** | +10.6 [4.8, 20.4] | +2.0 [−2.5, 6.0] |
| 25% | 120 | 21.0% | 28.1% | **32.7%** | +11.7 [5.5, 18.9] | +0.6 [−2.6, 3.6] |

- **With half of it forgotten, the crate did about as well as whole messages with nothing forgotten:** 51.4% against 48.6% at 300 tokens, and 43.6% against 35.3% at 120. The second numbers are from [the run before](../2026-12-30-finishing/result.md), on the same questions. We chose this comparison after seeing the scores, and it has no range.
- **Forgetting does cost answers.** With nothing forgotten, the crate had 55.8% at 300 tokens and 45.7% at 120.
- **Plain search over the same pieces** gains 7.0 to 8.6 points. At 300 tokens with half kept, the crate isn't better than that: right minus wrong is 240 against 242 of 497 questions.

**How exact this is:** the version that shows the evidence had the same input as in the run before. Still, 33 of its 497 answers differed, and its right minus wrong moved by 1.4 points. So a difference of a point or so means little. That includes the choice of 0.75 in the run before.

The judge gave a clear verdict on all 1,135 different answers. Claude read 50 without knowing the versions and disagreed with 8, more than before: the judge was too strict in 5 and too kind in 3. The models are those of [the last test](../2026-12-29-answers/result.md). Scores for every question are in `raw/forgetting-tuning.csv`, SHA-256 `dd85f01ec4f6551d7d5e2c40c8915a1c659c081233eff69bf1f376b1d686828c`, which isn't in the repository yet.

## What was unfair about the rule

How common a word is came from the same three conversations. That suits LoCoMo, and no other data. Counted without a model, as in the plan, with half of the tokens kept:

| How common words are, from | Whole messages | Pieces |
|---|---|---|
| All three conversations, as run | 66.6% | 78.9% |
| The other two conversations | 63.2% | 76.3% |
| The conversation itself | 68.9% | 76.6% |

An agent has its own conversation at hand and no other, so the last one is what a memory could really use. The advantage of pieces is smaller with it: 7.7 points and not 12.3.

## Second run, planned before its answers

[`versions-2.json`](versions-2.json), with half of the tokens kept, on the same questions:

1. Whole messages, pieces and the crate, with word counts **from the conversation itself**. If the crate still gives more right answers than whole messages, this is the rule for the test on unused conversations. If it doesn't, we need another rule first.
2. Whole messages and the crate with what goes chosen **by chance**. It shows whether it matters what goes, or only how small the pieces are.
