# Forgetting pieces or whole messages

[Result](result.md)

**This is exploration on LoCoMo's three tuning conversations. It proves nothing, and chooses how to forget in a later test.** Written on 2026-12-30, before any answer of this run.

## Question

Our goal says that a memory should forget piece by piece, and still give more correct answers than one that keeps or drops whole facts. In [the tests with a model so far](../2026-12-29-answers/result.md), nothing was forgotten. So: **if only half or a quarter of the words may stay, are answers better when pieces go, or when whole messages go?**

## What goes first

What has the most common words goes first: the mean of ln(1 + texts ÷ texts with the word), over the words of a piece or a message. It needs no model, and no knowledge of the questions. The rule and the number of tokens kept are the same for both.

This is not how the crate fades yet. In the crate, a detail fades with activity, and slower with a higher viscosity, which the caller sets. If this rule works, it is a way to set viscosity.

## First, without a model

[`count.py`](count.py) counts how often all the words of an answer that its needed messages contain are still stored. 299 questions:

| Dropped first | Kept | Whole messages | Pieces |
|---|---|---|---|
| The commonest words | 50% | 66.6% | **78.9%** |
| | 25% | 44.5% | **53.2%** |
| | 10% | 21.4% | **27.1%** |
| At random | 50% | 43.1% | 41.5% |
| | 25% | 25.8% | 22.7% |
| | 10% | 14.0% | 10.4% |

**Small pieces don't help by themselves. They help when the right ones go.** At random they do a little worse, because an answer's words can be spread over several pieces.

This count favours the rule a little: it looks for an answer's words, and those tend to be rare. An answer also needs more than its own words. That is why a model has to try.

## The run

- The [answer scripts](../2026-12-29-answers), models and prompts of the last test, with the versions of [`versions.json`](versions.json) and shorter dates: whole messages, plain search over pieces, and the crate, each with 50% and 25% of the tokens kept. 497 questions, at 300 and 120 tokens.
- The crate's cue for a message stays that of the whole message when some of its pieces are gone. Every version gives up a message completely when nothing of it is left.
- The crate passes on 0.75 of a detail's waking to the rest of its message, as [the run before](../2026-12-30-finishing/result.md) chose. This said 1 until that result. It was changed after whole messages and pieces had started, and before any answer of the crate.
- We look at right answers and wrong ones, against whole messages with as much forgotten. **More wrong answers would matter most here:** a model that fills gaps in what is left would be inventing.

A gain here has to be repeated, planned first, on conversations we have never used.
