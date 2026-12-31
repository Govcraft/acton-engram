# Plan: do missed chances earn their place?

Written on 2026-12-28, before the test was run. The commit that adds this file comes before the commit that adds the results.

## Question

A piece of a memory fades as the conversation goes on. A **missed chance** makes it fade faster: the piece was recalled, the answer was checked, and the answer didn't depend on it. Does that help a memory find the piece a question needs, for the same number of tokens?

## What is compared

All three memories play the same made-up conversations, with the same token budget and the same checks of the same answers.

| Memory | What ages a piece | What a check does |
|---|---|---|
| Never fades | Nothing | Sets the credit |
| Without missed chances | Conversation tokens, capped at 2,000 per message | Sets the credit |
| With missed chances | The same tokens, and missed chances | Sets the credit and the missed chances |

A quarter of the answers are checked, and a check gets 1 piece in 10 wrong. A checked piece that was needed earns full credit. A checked piece that wasn't needed earns none. An unchecked piece earns its probability.

## The made-up conversations

Each has 1,500 messages on 30 topics. Six messages in ten are questions, and a question needs one piece. Which piece depends on the pattern:

| Pattern | What is needed |
|---|---|
| Lasting | 3 pieces in 10 are useful, forever |
| Changing | 3 in 10 are useful, each for about 300 messages |
| Recent | Newer pieces are needed more |
| Even | Every piece is equally likely, so nothing about a piece predicts its use |
| Critical | Like changing, but 3 in 100 are critical: highest viscosity, rarely needed, on topics that keep coming up without needing them |

The code is in [`crates/engram-sim/src/need`](https://github.com/Govcraft/acton-engram/tree/8c24813/crates/engram-sim/src/need), at a commit from before it was removed.

## Measure

The percentage of questions whose piece was recalled, after the first 500 messages. The difference between two memories is worked out for each seed first. Intervals are 95%, from the spread between seeds, with no correction for looking at several patterns.

## How settings are chosen

One setting per memory, for all five patterns together, because a real user won't know which pattern applies. It is the one that finds the most on 20 tuning seeds, at each budget. The choices are:

- Fade activity: 20,000, 40,000, 80,000 or 320,000 tokens, or so high that nothing ages
- Missed chance: 1, 4, 8 or 16 ages

The comparison then uses 100 other seeds, starting at 1,000,000. The budgets are 120 and 50 tokens.

## What counts as earning its place

There is no minimum size, because we have no basis for one. Missed chances earn their place if both are true at both budgets:

1. Over all patterns together, the whole interval of "with − without" is above zero.
2. For critical pieces, the whole interval isn't below zero. Losing what is costly to forget would outweigh a better average.

If the first fails, missed chances stay turned off. A loss in the "even" pattern is reported but doesn't decide, because no rule can tell which pieces to drop there.

Two more runs show how much the result depends on the checks. They don't decide either. Both use 10 tuning seeds and 50 test seeds:

- Checks that get 3 pieces in 10 wrong
- 1 answer in 20 checked, instead of 1 in 4

## What this can't show

The conversations are made up, and so are the patterns. The test can show when missed chances help. It can't show that real conversations are like that, or that a model answers better.

## What we had already seen

A rough simulation came first, to see what a real test needs. It isn't evidence for the result. It used its own copy of the formulas instead of the crate, other random numbers, and settings chosen for each pattern separately. In it, missed chances helped in four patterns and did nothing in "even" when a quarter of the answers were checked. With every answer checked they cost 6.5 points in "even". Its code and output are in [`exploration`](exploration). We picked the choices of settings above after seeing it.

## Run it

```bash
cargo build --release -p engram-sim
./target/release/missed-chances --out <folder>
./target/release/missed-chances --out <folder> --wrong 0.3 --tuning-seeds 10 --test-seeds 50
./target/release/missed-chances --out <folder> --checked 0.05 --tuning-seeds 10 --test-seeds 50
```
