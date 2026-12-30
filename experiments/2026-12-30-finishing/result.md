# Result: finishing messages hardly changes the answers

Run on 2026-12-30 at commit `50bf228`, on LoCoMo's three tuning conversations, by [the plan](plan.md). **It chose a setting and proves nothing.**

| Version | Right, 300 tokens | Wrong | Right − wrong | Right, 120 tokens | Wrong | Right − wrong |
|---|---|---|---|---|---|---|
| Whole messages | 48.6% | 11.7% | 45.3 | 35.3% | 11.1% | 36.2 |
| The crate, as tested (0.5) | 54.0% | 12.1% | 49.5 | 43.9% | 10.9% | 43.7 |
| **The crate, finishing (0.75)** | 55.8% | 12.1% | 49.9 | 45.7% | 11.3% | 44.7 |
| The crate, finishing (1) | 54.8% | 12.9% | 48.5 | 44.9% | 11.1% | 43.7 |
| The evidence | 54.5% | 6.0% | 56.9 | | | |

Right is the share of the 385 questions that have an answer, and wrong that of all 497. "Right − wrong" is over all 497, where "the memory doesn't say" counts as right if there is no answer.

**The plan's rule chooses 0.75, narrowly.** It is 2 questions of 497 ahead of the crate as tested at 300 tokens, which is within a point, and 5 ahead at 120.

**It did show more messages completely**, but not as many as the count without a model promised for 1 (53.5% and not 58.0% at 300 tokens). We don't know why. One difference is that the crate learns from use when a model answers.

| Every needed message | Started, 300 | Complete, 300 | Started, 120 | Complete, 120 |
|---|---|---|---|---|
| Whole messages | 59.3% | 59.3% | 42.3% | 42.3% |
| The crate, 0.5 | 70.5% | 47.3% | 57.4% | 27.7% |
| The crate, 0.75 | 70.2% | 51.2% | 57.4% | 31.9% |
| The crate, 1 | 70.2% | 53.5% | 56.9% | 32.4% |

So [the idea](../2026-12-29-answers/why.md) that cut messages cost the crate its gain gets little support. Cut messages may simply belong to harder questions.

**Shorter dates** gave every version room for more words. We didn't run the old dates again beside them, so we can't say what that is worth in answers.

**Questions without an answer:** at 300 tokens, the finishing versions answered 17.0% (0.75) and 16.1% (1) of them anyway, against 12.5% for the crate as tested. That is a difference of 4 or 5 questions out of 112, but it is the kind of invention to watch.

The judge gave a clear verdict on all 869 different answers. Claude read 50 of them without knowing the versions, and disagreed with 2. The models are those of [the last test](../2026-12-29-answers/result.md). Scores for every question are in `raw/finishing-tuning.csv`, SHA-256 `6e85865bb8cd9b5747a861cac6f472ced8c6c1b398dcefe145b75dbbfa295dfb`, which isn't in the repository yet.
