# Finishing what has started to come back

**This is exploration on LoCoMo's three tuning conversations. It chooses settings for a later test, and proves nothing.** Written on 2026-12-30, after the first model test and before any answer of this run.

## Why

At 300 tokens the crate gave [no more right answers than whole messages](../2026-12-29-answers/result.md). It found the needed messages more often, but [showed many of them in part](../2026-12-29-answers/why.md), and the model answered worse from those. Dates and names also took over 40% of the crate's tokens, because it wakes details from more days.

## What changes

1. **Finishing.** `passed_on` says how much of a detail's waking is passed on to the others of its message. It was 0.5. At 1, the rest of a message comes back almost as easily as the detail that woke it.
2. **Shorter dates, for every version.** The memory shows "8 May 2023" and not "1:56 pm on 8 May, 2023". Whole messages gain from that too.

## What it finds, without a model

The share of the questions with an answer where something of every needed message was shown, and where all of it was, on the tuning conversations. Nothing is learned from use here, because no model answers:

| Version | Something, 300 | Complete, 300 | Something, 120 | Complete, 120 |
|---|---|---|---|---|
| Whole messages | 58.5% | 58.5% | 37.6% | 37.6% |
| The crate, as tested | 70.0% | 48.3% | 54.8% | 24.5% |
| The crate, finishing (0.75) | 69.5% | 53.0% | 54.6% | 28.2% |
| The crate, finishing (1) | 69.2% | 54.8% | 54.6% | 29.0% |
| Whole messages, short dates | 59.0% | 59.0% | 42.8% | 42.8% |
| The crate, finishing (1), short dates | 70.8% | 58.0% | 57.4% | 34.2% |

The run below counts these again: every row says how many needed messages it had, `started` and `complete`.

A stronger link instead (`link=1`) changes almost nothing.

## The run

- The [answer scripts](../2026-12-29-answers), models and prompts of the last test, with `ANSWERS_VERSIONS` set to [`versions.json`](versions.json) and a new work folder. 497 questions at 300 and at 120 tokens.
- **The version to test later** has the highest share of right answers minus wrong ones, over all questions, at 300 tokens. If two are within a point, the one that is better at 120 decides. That is the rule of the last test.
- Tuning promised +4.7 and +7.3 points last time and the test gave +0.7. So nothing here counts as a gain until it is repeated, once and planned first, on conversations we have never used.
