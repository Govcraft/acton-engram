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
- A p-value says nothing about the judge. That is a separate question:

## Does the judge agree with others?

`kappa.R` computes Cohen's kappa: 0 is the agreement that chance would give, and 1 is full agreement. The verdicts are in [`raw/agreement.csv`](raw/agreement.csv).

| Qwen's verdicts against | Verdicts | Equal | Kappa |
|---|---|---|---|
| Its own, in another run | 774 | 98.2% | 0.97 [0.95, 0.98] |
| Claude's reading, BEAM | 100 | 96% | 0.93 [0.85, 0.98] |
| Claude's reading, LongMemEval | 100 | 97% | 0.94 [0.87, 1.00] |
| Claude's reading, LoCoMo test | 100 | 88% | can't be computed |
| Claude's reading, six tuning checks | 50 to 100 each | 84 to 96% | 0.75 to 0.93 |

**The agreement with Claude is probably too high.** Claude saw Qwen's verdict next to each answer while reading, though not which version it came from. Only the disagreements were written down, and the table counts every other answer as agreed. For LoCoMo's test, five disagreements were recorded without the better verdict. And no person has judged anything.

So these numbers show that Qwen is repeatable, and that few of its verdicts look wrong on a second look. They don't show that two independent readers agree. [The next test](../2026-12-31-filling-in/plan.md) has two readers who don't see each other's verdicts.
