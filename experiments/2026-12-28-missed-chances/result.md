# Result: missed chances earn their place in made-up conversations

> **Added later on 2026-12-28:** this gain didn't carry over to real conversations. In [the test on real ones](../2026-12-28-real-reuse/result.md), missed chances made recall very slightly worse. The results below stand for the made-up conversations only.

Missed chances passed both rules in the [plan](plan.md), at both budgets. In the same test, fading by conversation tokens alone was no better than never fading.

## What the plan asked

| Budget | Rule 1: gain over all patterns | Rule 2: critical pieces |
|---|---|---|
| 120 tokens | 56.8% to 59.9%: **+3.1 ± 0.2** points | +14.3 ± 1.1 points |
| 50 tokens | 34.7% to 38.7%: **+4.0 ± 0.2** points | +14.5 ± 1.3 points |

The percentages are questions whose needed piece was recalled. Intervals are 95%, over 100 seeds.

## By pattern

Points gained with missed chances, compared with the same memory without them:

| What questions need | 120 tokens | 50 tokens |
|---|---|---|
| Lasting: some pieces, forever | +2.3 ± 0.4 | +2.0 ± 0.5 |
| Changing: some pieces, for a while | +7.8 ± 0.5 | +8.0 ± 0.5 |
| Recent: newer pieces more | +5.0 ± 0.4 | +6.7 ± 0.4 |
| Critical: as changing, with a few rare, costly ones | +7.5 ± 0.5 | +7.3 ± 0.5 |
| Even: any piece equally | **−7.0 ± 0.5** | **−4.1 ± 0.4** |

Missed chances help when a piece that wasn't needed before is less likely to be needed again. In the "even" pattern that isn't so, and the memory forgets pieces it should have kept. Which pattern real conversations follow is the next thing to measure.

## Fading by tokens alone didn't help

The tuning could choose how fast pieces fade with conversation tokens. Without missed chances, it chose never to fade, at both budgets and in all three runs. So "without missed chances" and "never fades" are the same memory in every table here.

These are the tuning results at 120 tokens, without missed chances. The plan didn't ask this question, so treat them as a lead and not as a finding:

| Pattern | 20,000 | 40,000 | 80,000 | 320,000 | Never |
|---|---|---|---|---|---|
| Lasting | 52.4% | 55.0% | 56.2% | 56.8% | 56.8% |
| Changing | 56.1% | 55.7% | 55.8% | 55.7% | 55.7% |
| Recent | 53.0% | 55.4% | 56.2% | 56.2% | 56.2% |
| Even | 43.7% | 50.6% | 54.9% | 56.9% | 56.9% |
| Critical | 58.3% | 58.1% | 58.1% | 57.8% | 57.8% |

Two things limit this. A conversation has 1,500 messages, and a longer one gathers more clutter. Strength also only decides when a piece is gone here, not which pieces are recalled first.

## With worse checks, or fewer

Points gained over all patterns, from 50 seeds each:

| Checks | 120 tokens | 50 tokens |
|---|---|---|
| As planned: 1 answer in 4 checked, 1 piece in 10 wrong | +3.1 ± 0.2 | +4.0 ± 0.2 |
| 3 pieces in 10 wrong | +2.7 ± 0.3 | +3.0 ± 0.3 |
| 1 answer in 20 checked | +2.4 ± 0.3 | +1.7 ± 0.2 |

## Limits

- The conversations and patterns are made up. No model was used, and finding a piece isn't the same as answering well.
- The checks here are right or wrong at random. Real checks could be wrong in the same way each time, such as for two pieces that say the same thing. Near-duplicates weren't tested.
- At 50 tokens the tuning chose 16 ages for a missed chance, the highest value offered. A higher one might do better.
- The gain over all patterns depends on how many of the patterns favor missed chances. We chose that mix, so the results by pattern say more than the average.

## How it was run

- Code: commit `aafa8b622ea63b17ec3596ed8d6ff7271d623fb5`, which also holds the plan
- Compiler: rustc 1.101.0, on x86-64 Linux
- Time: 2026-12-28, 21:12 to 21:28 UTC
- Seeds: tuning from 0, test from 1,000,000
- Commands: as in the plan. Create each output folder first, because the program doesn't.
- Repeated: the main run again from the merged code (`d4d02ec`), on the same machine. Its `scores.csv` was identical, byte for byte.

Each folder holds every score (`scores.csv`) and the summary the program wrote: [`main`](main), [`wrong-checks`](wrong-checks) and [`few-checks`](few-checks).
