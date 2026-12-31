# Could chance explain the differences?

**2026-12-31.** The results gave a 95% range for each difference, but no p-value and no correction for looking many times. `compare.R` adds both. It reads the scores in `raw/`, so it needs no model:

```bash
Rscript compare.R ../2026-12-30-beam/raw/beam.csv crate-keep50-300 whole-messages-keep50-300
```

The files say what each number means. In short: both versions answered the same questions, so the test looks at the change in each question. Questions about one conversation aren't independent, so whole conversations are drawn again and flipped. **p** is how often a change at least as large comes out if chance decides which version is which. **Corrected p** is Holm's, for all the pairs in one table of `compare.R`. Neither these tests nor the correction were planned before the scores were known.

## Main measures: right answers at 300 tokens

| Test | Crate − whole messages | p | Corrected p | Mixed logistic model |
|---|---|---|---|---|
| BEAM, half forgotten | **+5.4** [1.4, 9.6] | **0.0012** | 0.006 of 8 | odds × 1.75, p = 0.004 |
| LongMemEval | **+10.9** [6.2, 15.6] | **0.00001** | 0.00004 of 4 | odds × 2.06, p = 0.0001 |
| LoCoMo | +0.7 [−2.8, 4.0] | 0.67 | 0.67 of 4 | odds × 1.07, p = 0.61 |

So the two gains aren't plausibly chance, and LoCoMo has none.

## Invented answers

On questions whose answer nobody ever said, at 300 tokens:

| Test | Crate − whole messages | p | Crate − pieces | p |
|---|---|---|---|---|
| BEAM, half forgotten | +4.7 [−0.6, 10.5] | 0.08 | +5.2 [0.6, 10.5] | 0.02 |
| LoCoMo | +3.6 [−2.0, 8.5] | 0.25 | +6.0 [1.4, 10.1] | 0.03 |

After correction, none of these is below 0.1. LongMemEval has 30 such questions and shows no difference at 300 tokens. But both sets point the same way, so chance isn't a good reason to forget about it.

## What this can't say

- **LoCoMo's test has 7 conversations.** With so few, the smallest p that flipping can give is 0.016. Its gain at 120 tokens, +8.6 [5.1, 12.1], has just that value.
- **The tuning conversations are 3,** where it is 0.25. No test is possible there, and none of the tuning results was tested.
- The correction covers one table each, not everything that we ever looked at.
- A p-value says nothing about the judge. How well the judge agrees with others is a separate question.
