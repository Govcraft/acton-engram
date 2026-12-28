# Plan: when are details needed again in real conversations?

Written on 2026-12-28, before looking at any test user beyond the counts named below.

## Why

[Missed chances](../2026-12-28-missed-chances/result.md) helped in four made-up patterns of need and hurt in a fifth, where any detail is as likely to be needed as any other. Which pattern real conversations follow decides whether that gain means anything. It also decides whether fading helps at all.

## Why not LoCoMo

[LoCoMo](https://arxiv.org/abs/2402.17753) can't answer this:

- Two language models wrote its conversations, and people then edited them. When a detail comes back in one, that shows how the models write.
- Its questions come with the turns that hold the answer, but not with a moment in the conversation when they are asked. They show which messages matter, and not when a detail is needed again.

It stays useful for testing whether recall finds the right message, as in [the comparison of embedding models](../embedding_models/README.md).

## Data

[WildChat-1M](https://huggingface.co/datasets/allenai/WildChat-1M) (ODC-BY) has dated conversations of real people with ChatGPT, from April 2023 to April 2024. That chatbot had no memory between conversations. So when people needed an earlier detail, they had to type it again, and we can see it.

A user is one browser at one hashed address, which can still be several people. We make no attempt to find out who anyone is. No text, address or identifier goes into this repository, and nor do the vectors.

## What is measured

- **Session:** a user's English conversations, until an hour passes without a message.
- **Detail:** a rare word, which at most 50 of the 24,812 tuning users typed. Names, products and technical terms are typical.
- **Needed again:** the user types the detail in a later session. Only the first time in a session counts.
- **Left out:** a message sent before, a message that mostly repeats an earlier session's text, and one over 2,000 characters, which is mostly pasted text. Their tokens still count as activity.
- **A chance:** a later session with a message like the one where the detail was last typed (TF-IDF cosine of at least 0.1, not counting the detail itself). If the detail isn't typed there, that is a missed chance.

A user belongs to the tuning group if a hash of their key is divisible by 5, and to the test group otherwise. The method, all settings and all weights come from the tuning group.

## Question 1: which pattern is it?

On test users with at least 5 sessions, each comparison is a Mantel-Haenszel risk ratio: how much likelier a detail is to be needed in one group than in another, for the same user and session. The 95% intervals resample users.

| Comparison | Also the same | What it tells |
|---|---|---|
| Last typed 5 or more sessions ago, against 1 | uses, similarity | Below 1: needs fade with time |
| 2 or more missed chances in a row, against 0 or 1 | uses, chances so far | Below 1: recent use counts for more than old use |
| 2 or more uses, against 1 | missed chances, similarity | Above 1: past use predicts need |
| 2 or more missed chances, against 0 or 1 | uses, similarity, sessions since last use | Below 1: a missed chance says more than time alone |

If all four intervals include 1, needs follow the "even" pattern. If only the third doesn't, they follow "lasting". If the first or second is below 1, needs change over time, as in "changing" and "recent".

## Question 2: does fading help the crate find them?

The `replay` program plays each history through the crate, for test users with at least 10 sessions.

1. A detail becomes a piece: up to five words on each side, with a small embedding model (`potion-base-8M`). A message forms at most 6 new pieces, all with viscosity 1.
2. Before each message, recall gets the message without the details that it needs, and a budget of 120 or 50 tokens.
3. The score is the share of needed details that recall supplied.
4. A detail that is typed again gets full credit, or is remembered again if it had faded. One answer in four is checked, and 1 check in 10 is wrong, as in the last test.

| Setting | Fade activity | Missed chance |
|---|---|---|
| Never fades | 1,000,000,000,000 tokens | off |
| Tokens | 40,000 tokens | off |
| Tokens and missed chances | 40,000 tokens | 16 ages |

The last two were the best of 25 settings on the tuning users, over both budgets together. The other settings of the crate are as in the last test, except the match curve (slope 5.92, middle 1.265, fitted on tuning users) and the least probability (0.001).

- **Tokens** against **never fades** says whether fading helps.
- **Tokens and missed chances** against **tokens** says whether missed chances help.

An idea helps if the whole 95% interval of its gain is above zero at both budgets. It hurts if the whole interval is below zero at both. Anything else is no clear effect, and we report the interval.

## Question 3: is strength better used to rank than to delete?

In the crate, strength only decides when a piece is gone. Recall never looks at it. Here nothing is deleted. Each piece's chance comes from logistic regression on its similarity and one or more of:

- **recency**: tokens since the detail was last typed
- **uses**: how many sessions typed it
- **missed chances**: the probability it had each time and wasn't needed, added up since its last use

The weights come from the tuning users ([`weights.json`](weights.json)). The rest works as in question 2, with the same rule for what helps. There are three comparisons: similarity and uses against similarity alone, then recency added to that, then missed chances added to all three.

For questions 2 and 3, every person with at least 5 needed details counts the same. The intervals resample people. Intervals aren't adjusted for the number of comparisons.

## What had been seen before this was written

- All of the above on the tuning users: [`tuning`](tuning) and [`exploration`](exploration). There, needs changed over time. Neither kind of fading moved the score by more than 0.2 points. Ranking by uses gained 8.0 points at 120 tokens and 5.5 at 50, while recency and missed chances added nothing to that.
- Of the test users: how many there are (98,281), and how many have at least 5 sessions (3,830).

## Limits known in advance

- A rare word typed again stands in for a detail that was needed. A person can need a detail without typing it, or type it when a memory wouldn't have helped.
- People with 10 or more sessions are the heaviest users of one free chatbot in 2023 and 2024.
- The score is whether recall supplied a detail, not whether an answer got better.

## Commands

```bash
E=experiments/2026-12-28-real-reuse
uv run $E/reuse.py prepare --work <folder outside git>
uv run $E/reuse.py fit --work <folder>            # after replay-files, on tuning users
uv run $E/reuse.py rank --work <folder>           # on tuning users: writes weights.json
for step in replay-files pattern rank; do uv run $E/reuse.py $step --work <folder> --users test; done
cargo run --release -p engram-sim --bin replay -- --events <folder>/test.events \
  --out <folder>/test-outcomes.csv --slope 5.92 --middle 1.265 --arms 1e12:0,40000:0,40000:16
uv run $E/reuse.py compare --work <folder> --users test --settings 1000000000000:0 40000:0
```
