# Tuning part: no clear gain for the crate, and a real rival for it

**Corrected on 2026-12-31: the rows and figures for 5% and 2% are void.** `answers.py` cut file names at their last dot, so the versions at 10%, 5% and 2% shared the files of the one at 10%. The rows for all words, for 10% and for needed messages in full are right. So "more than 5%" below shows nothing, and neither does the choice of it for the next test. In [the plan](plan.md), the counts made beforehand for 5% and 2% came from the same code and are in doubt too. The run is being repeated with the names fixed.

**2026-12-31.** By [the plan](plan.md), at commit `b52f92d`. Three conversations that many runs have used, 385 questions, half of all tokens forgotten, judged by Sonnet 5.6. With three conversations no test can be significant, so everything here is a hint.

Right answers and main point kept, as the mean of 120 and 300 tokens:

| Words left out | The crate | | Whole messages | | Needed messages in full | |
|---|---|---|---|---|---|---|
| | Right | Main point | Right | Main point | Right | Main point |
| None | 52.7% | 71.3% | 40.8% | 58.2% | 68.8% | 89.6% |
| In more than 10% of the pieces | 52.7% | 69.7% | 45.1% | 64.2% | 68.3% | 88.6% |
| In more than 5% | **54.2%** | **73.9%** | 45.1% | 64.9% | 66.0% | 86.8% |
| In more than 2% | 51.2% | 72.6% | 41.0% | 62.2% | 56.9% | 83.6% |

- **For the crate, leaving out words didn't clearly help.** At 5% it gave 1.4 points more right answers [−1.8, 6.1] and kept the main point 2.6 points more often [−0.4, 6.2]. Judging the same 385 answers a second time moved the share of right ones by 2.6 points, so this could be nothing.
- **The count of needed pieces promised far more.** The crate showed 54.6% of them at 5% instead of 43.9%, at 300 tokens. So more shown pieces don't have to mean more right answers.
- **Whole messages gained more:** 4.3 points more right answers at 5% [0.9, 7.6], and 6.8 for the main point [3.3, 10.5]. We think that is because the crate already forgets the pieces with the most common words first, so there is less left to gain. We haven't tested that reason.
- **So the crate's lead is smaller against whole messages that use the same trick:** +9.1 right answers at 5% [2.5, 16.0], against 11.9 points when both keep all words. Leaving out common words is easy, so a fair rival should have it.
- **Up to 5%, the words that go carry little.** With all needed messages shown, right answers fell by 0.5 points at 10% and 2.8 at 5%, and by 11.9 at 2%.

Kappa between Sonnet and Opus was 0.77 [0.71, 0.83] on 250 answers, and 0.79 [0.73, 0.85] between Sonnet and itself. The scores of every answer are in [`raw/`](raw), without any text of the conversations.

## What happens next

By the plan's rule the 5% version goes on, because it was ahead. It isn't worth a test of its own. The next test on unused conversations should have it for the crate and for whole messages, and judge all versions of a question in the same batch, which takes away some of the judge's noise. The crate doesn't leave out words until then.
