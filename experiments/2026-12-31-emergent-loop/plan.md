# Does the memory do as well inside a live loop as in our scripts?

**Final, 2026-12-31, before Gemma answered any question in the loop.** Two questions were tried with a small model, to see that the parts work together. Their answers aren't used.

## Question

So far, Python scripts played conversations to the memory and wrote the prompts. An agent uses other code: [`engram-conversation`](../../crates/engram-conversation) splits messages and writes what woke, [`engram-companion`](../../crates/engram-companion) runs the turns, and [`engram-actor`](../../crates/engram-actor) keeps the memory on disk. [The chat on Emergent](../../examples/emergent-chat) puts all of them behind real events and a real model. Does that give as many right answers as the scripts did?

**This is no new proof that the memory helps.** The questions have been used: [the test on 2026-12-29](../2026-12-29-answers/result.md) scored them, and settings of the crate were chosen after it.

## Data

The same 414 questions of LongMemEval-S as on 2026-12-29, chosen by the same code. Each has its own history of about 244 messages of the person, and 30 have no answer.

## What runs

[`run.py`](run.py) starts Emergent once for each question, with [`loop.toml`](loop.toml) and an empty memory. The loop tells the memory one message at a time, each with its own date, and waits until it was heard. Then it asks the question in a new chat, so nothing can be read except what the memory brings back.

These are as on 2026-12-29: the messages, the embedding model, the first 4,000 characters of a long text as the most that is embedded, the prompt, the limit of 300 tokens counted by the model that answers, that model, and no sampling. Nothing is forgotten, because the memory has room for more than any history.

These differ, because they are how the crates work now:

| | Scripts, 2026-12-29 | Loop |
|---|---|---|
| How rare a word is | Counted on other conversations | Counted in the same conversation so far |
| Passed on by a link | 0.5 | 0.75 |
| Dates in the prompt | `2023/05/20 (Sat) 02:21` | `20 May 2023`, which costs fewer tokens |
| Gaps inside a message | Two "…" | One "…" |

So a difference can come from any of these. This test doesn't tell them apart.

## Comparison

The earlier answers of **the crate**, **whole messages** and **pieces** at 300 tokens are used as they are, and Gemma isn't asked again. The judge then was Qwen. Now Claude Sonnet 5.6 judges all four versions, with [the instructions](../2026-12-31-filling-in/judging.md) of the last test. It reads every different answer once, in a random order, without its version. Its verdict "incomplete-lost" counts as incomplete and "detail" as wrong. It reads 100 answers twice, and Claude Opus 5.6 reads the same 100, for Cohen's kappa.

If the earlier answers no longer exist, Gemma answers again from the same scripts at their commit, and the result says so.

## Measures

On the 384 questions with an answer, the share of right answers. On all 414, the share of wrong ones. On a question without an answer, everything but the fixed sentence is wrong. The 95% ranges come from drawing questions again, 10,000 times.

1. **The loop minus the crate in the scripts, right answers.** If the whole range is below 0, the loop loses something, and we look for the cause. If the range contains 0, we give it and say how large a loss it still allows. We don't call them equal.
2. **The loop minus whole messages, right answers.** The gain holds in a live loop if the range stays above 0.

Wrong answers are reported for both. The comparison with pieces is reported too, but decides nothing. All questions count. One that the loop fails on is run again, and the result names it.

## Limits known now

- Only what the person said is told, as before. A real agent also hears its own answers.
- There is one question for each memory, so nothing is learned from use.
- One data set, one answering model, one run.
