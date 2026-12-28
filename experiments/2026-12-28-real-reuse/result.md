# Result: past use predicts need, and missed chances don't help

In real conversations with ChatGPT, people needed a detail again less and less as time passed, and far more if they had used it before. Neither fading nor missed chances helped recall find needed details. Ranking pieces by past use did, by 5 to 7 points.

The [plan](plan.md) was committed first. These numbers come from test users that nothing was chosen on.

## Question 1: which pattern is it?

Needs change over time, as in the made-up "changing" and "recent" patterns, and not as in "even" or "lasting". These are 3,830 people and 144,834 repeated details.

| Comparison | Times as likely to be needed | 95% interval |
|---|---|---|
| Last typed 5 or more sessions ago, against 1 | 0.52 | 0.48 to 0.56 |
| 2 or more missed chances in a row, against 0 or 1, with equal use so far | 0.67 | 0.63 to 0.71 |
| 2 or more uses, against 1 | 3.31 | 3.15 to 3.48 |
| 2 or more missed chances, against 0 or 1, with equal time since last use | 0.97 | 0.92 to 1.03 |

The last row is about missed chances themselves. Once we know how long a detail has gone unused, it hardly matters whether its topic came up in between.

## Question 2: does fading help the crate find them?

These are the 1,060 people with at least 10 sessions and 5 needed details:

| Setting | Found, 120 tokens | Found, 50 tokens | Pieces kept |
|---|---|---|---|
| Never fades | 37.24% | 21.08% | 494 |
| Tokens | 37.25% | 21.03% | about 180 |
| Tokens and missed chances | 37.15% | 20.99% | about 177 |

| Change | 120 tokens | 50 tokens | By the plan's rule |
|---|---|---|---|
| Tokens, against never | +0.01 (−0.10 to +0.10) | −0.05 (−0.14 to +0.02) | No clear effect |
| Missed chances, against tokens | −0.09 (−0.20 to −0.01) | −0.04 (−0.09 to −0.00) | Hurts, by very little |

So fading dropped about two thirds of the pieces at no measurable cost, but it didn't make recall better. About a quarter of the needed details were gone when they were needed. Recall found just as many, so those were mostly pieces that it would have missed anyway.

## Question 3: is strength better used to rank than to delete?

Yes, if it stands for past use. Nothing is deleted here.

| Ranking by | 120 tokens | 50 tokens |
|---|---|---|
| Similarity | 38.2% | 21.7% |
| Similarity and uses | **45.4%** | **27.2%** |
| Similarity, uses and recency | 45.1% | 26.8% |
| Similarity, uses, recency and missed chances | 43.5% | 25.5% |

| Added | 120 tokens | 50 tokens | By the plan's rule |
|---|---|---|---|
| Uses, to similarity | **+7.2 (6.6 to 7.8)** | **+5.5 (4.9 to 6.2)** | Helps |
| Recency, to similarity and uses | −0.3 (−0.7 to +0.1) | −0.4 (−0.8 to −0.1) | No clear effect |
| Missed chances, to all three | −1.7 (−2.2 to −1.2) | −1.3 (−1.7 to −0.9) | Hurts |

Two more comparisons weren't in the plan. Added to similarity alone, recency changed the score by +0.6 and −0.0 points, and missed chances by −0.6 and −1.1.

## What this means for the crate

- **Leave missed chances turned off.** The gain in [made-up conversations](../2026-12-28-missed-chances/result.md) didn't carry over to real ones.
- **Keep fading for what it does do.** It keeps the memory small. It isn't a way to better recall in this test.
- **Let past use raise a piece's chance in recall.** Today, strength only decides when a piece is gone.

## Limits

- **Past use was free to see here.** People had to retype what they needed, so every use was visible. With a working memory they wouldn't, and the memory would have to work out what was used. A real gain could be smaller.
- A rare word typed again stands in for a detail that was needed. Some needs don't show up this way, and some repeats aren't needs.
- Every piece had the same viscosity, so this says nothing about pieces that fade at different speeds.
- The embedding model is small. A better one would find more, and could change how much past use adds.
- These are the heaviest users of one free chatbot, writing in English in 2023 and 2024. A user can be several people at one address.
- The score is whether recall supplied a detail. No model answered anything.

## How it was run

- Code: commit `cfa20adb`. It differs from the plan's commit only in putting back the format of unrelated files.
- Time: 2026-12-28, 22:06 to 22:11 UTC
- Machine: x86-64 Linux, rustc 1.101.0, Python packages as listed in `reuse.py`
- Data: WildChat-1M at revision `f12f35c1`, with the SHA-256 of each file in `reuse.py`
- Embeddings: `potion-base-8M` at revision `bf8b0566`

**Changed after the run:** `compare` failed for the setting that never fades, because it wrote its name in another form than the scores file. The fix also added a third decimal to the intervals. Neither changes a number.

**Repeated:** every step ran again in an empty folder on the same machine, from the same downloads. The weights, the pattern numbers, the replay input and both score files were identical, byte for byte.

[`test`](test) holds the output: `pattern.json`, `compare.jsonl`, and the scores of each person and setting. People are numbered in order, with nothing that leads back to the dataset's identifiers. [`tuning`](tuning) holds the same for the tuning users.
