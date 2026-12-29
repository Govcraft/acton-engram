# Plan: do associations wake what is needed?

Written on 2026-12-28, before any of these arms had been run on any data.

## Why

`acton-engram` is now built on associations: a cue wakes what it resembles, and waking spreads to what that is associated with. The crate's tests show that this works with made-up embeddings. Nothing shows yet that it finds more of what is needed with real ones, or that it doesn't wake too much else.

This tests what wakes. No language model answers anything here, so it can't say whether answers get better.

## The versions

Each version adds one part to the one before it.

| Version | What it adds |
|---|---|
| Plain search | Details ranked by similarity alone. No engrams, no gists, nothing fades |
| 1. Similarity | Engrams with gists. An engram that wakes has to pay for its gist |
| 2. Within | Waking spreads inside an engram |
| 3. Use | Details used together become associated across engrams, more strongly each time. Nothing fades |
| 4. Strength | Well-used traces wake more easily |
| 5. Fading | Traces and associations fade with activity. This is the whole engram |

And three to compare them with:

| Version | What it is |
|---|---|
| Lasting graph | The links of version 3, all equally strong for ever, searched with Personalized PageRank. This follows the closest earlier work, [HippoRAG](https://arxiv.org/abs/2405.14831), without its language model |
| No associations | Version 5 with waking that doesn't spread |
| Random links | Version 2 on LoCoMo, with details dealt at random to engrams of the same sizes. If this does as well as version 2, the pattern doesn't matter |

Version 3 is also a graph that never fades, searched by the crate's own rules.

## Data

### Real conversations: WildChat

The people, sessions and details are those of [the last experiment](../2026-12-28-real-reuse/plan.md): 340 people to tune on and 1,425 to test on, with the same embedding model (`potion-base-8M`). There are over a million texts, too many for a larger model on this computer.

- A message forms an engram of its new details, up to six. Its gist is the first 12 words that aren't details.
- Before each message, the memory wakes on the message without the details that it needs. A needed detail counts as found if it woke.
- Then the memory settles. A needed detail that woke earns full credit, because the person did use it. Everything else that woke is unchecked.
- A needed detail that didn't wake becomes part of the new engram, as it would for an agent that hears it as news.

This is the only set with use and time in it, so it is the only one that can test versions 3 to 5.

### Long conversations with questions: LoCoMo

1,536 questions about 10 conversations, embedded with Harrier 0.6B and its "memory" prompt, as [the comparison of embedding models](../embedding_models/README.md) advises.

- Six messages in a row from one session form an engram. The gist is the first 12 words of the first one, and the details are the messages.
- Conversations 1 to 3 are for tuning, and 4 to 10 for testing.
- A message that LoCoMo lists as evidence is needed.

Nothing settles between questions, so only plain search, versions 1 and 2, the lasting graph and random links are run.

### Hints that aren't alike: LoCoMo-Plus

401 messages that each need a hint from earlier. The hint forms an engram of its own in one of the conversations. No memory links it to the message, so associations have nothing to follow. We expect no gain, and run it to see whether they do harm.

### The restaurant and the allergy

[`stories.json`](stories.json) has the 12 requests of the embedding comparison, such as "Can you book a restaurant for Friday night?". It tells how each needed detail was learned, twice:

- **Related:** in a situation like the request. The allergy came up at a dinner.
- **Unrelated:** in a situation unlike it. The allergy came up while filling in a school form.

We wrote these stories, so they show how the mechanism behaves and not how often it helps. We expect a gain only for the related ones.

## Scores

1. **Needed details found**, as a percentage, within a token budget: 120 and 50 tokens for WildChat, 500 and 200 for LoCoMo, whose details are whole messages, and 60 for the stories.
2. **Wrong wakes**: the details that woke and weren't needed, for each message.
3. **Found at equal wrong wakes.** A budget gets filled whether or not anything useful is left, so the first two scores can hide a version that is good at staying quiet. For this score, each version gets the least probability at which it makes 2 wrong wakes for each message on the tuning data, at the larger budget.

Every person counts the same in WildChat, if they have at least 5 needed details. Every question counts the same in LoCoMo. The intervals are 95%, from 10,000 resamples of people or of whole conversations, and always of the difference between two versions on the same data.

## What counts as a result

Each part is judged against the version before it, and version 5 also against plain search and the three comparisons. A part **helps** if the whole interval of its difference in score 1 is above zero at both budgets. It **hurts** if the whole interval is below zero at both. Anything else is **no clear effect**, and we report the interval. Score 3 is reported beside it. If the two disagree, we say so and don't pick one.

The intervals aren't adjusted for the number of comparisons.

## Settings

Everything is chosen on the tuning data only, by the mean of score 1 over both budgets, one part at a time in the order above. A setting stays fixed once it is chosen.

| Setting | Values tried |
|---|---|
| Slope and middle | Fitted by logistic regression, for each data set |
| Hops and strength of a new association | 1 or 2, with 0.1, 0.25, 0.5, 0.75 or 0.95 |
| Boost of an association | 0.1, 0.25 or 0.5 |
| Ease | 0.25, 0.5, 1 or 2 |
| Fade activity of traces | 20,000, 40,000 or 80,000 tokens |
| Fade activity of associations | 20,000, 40,000 or 80,000 tokens |
| Chance to go on along a link, in the lasting graph | 0.15, 0.5 or 0.85 |

Least probability is 0.001 for scores 1 and 2. All viscosities are 1. Missed chances are off, because they didn't help in the last experiment. The rest is as in the crate's simulator. LoCoMo-Plus and the stories use the settings from LoCoMo.

## What we expect

- **Within** helps on LoCoMo, because the answer to a question often stands beside the message that sounds like it.
- **Use** and **strength** help on WildChat. Strength should help most, since ranking by past use gained 7.2 points there.
- **Fading** makes no clear difference to what is found, and keeps the memory smaller.
- **Similarity** does worse than plain search, because it pays for gists.

## Limits known in advance

- Gists are the first words of a message. A model would write better ones.
- A rare word typed again stands in for a detail that was needed.
- LoCoMo's conversations were written by language models, and its questions ask directly about the past.
- The engrams are cut by simple rules, not by a model that knows what belongs together.

## Changes on 2026-12-28, before any version had been run

**1. A published recipe as a rival.** SurrealDB describes [how to add agent memory to an agent loop](https://surrealdb.com/blog/how-to-add-agent-memory-to-an-agent-loop-with-surrealdb) (24 November 2026). It is likely to be widely used, and it has decay, importance and use, but no associations. We write it again from the article, without SurrealDB, so this is our reading of the recipe and not their code:

- The 20 best details by embedding and the 20 best by BM25 are merged by reciprocal rank: each list adds `1 / (60 + rank)`.
- That score is multiplied by `importance × 0.5^(days since last used ÷ half-life)`.
- Everything that is recalled counts as used now.
- What falls below 0.05 is deleted.

Its half-lives go by kind of memory, and our details have no kinds. So every detail gets importance 0.6, as for the lessons that the article's loop writes, and the half-life is the best of 14, 90 and 180 days on the tuning data. Details are taken in order of score until the budget is full. They pay for no gist, as in plain search. It needs dates and use, so it runs on WildChat. On LoCoMo, where nothing is used, the merged search runs without strength.

The article names its text analyzer but doesn't give its settings. We use lower case, English stemming, and BM25 with k1 1.2 and b 0.75.

**2. Keywords as well as meaning, in our own first step.** The crate compares embeddings and nothing else, but a caller can put keywords into them. The embedding becomes two parts side by side: the model's, and a vector of 1,024 numbers in which each stemmed word has its place by hash, weighted by how rare it is. The similarity is then a weighted mean of both. Keywords get a share of 0.25 or 0.5, chosen on the tuning data, and slope and middle are fitted again. We compare it with the same version without keywords: version 5 on WildChat, and version 2 on LoCoMo.

**3. Credit for everything that wakes.** The recipe strengthens whatever it recalls. Our rule gives unchecked traces only their probability. To compare the two rules inside the same system, version 5 also runs with full credit for everything that woke.

**4. Random links** run on LoCoMo only. In WildChat, the details arrive over time, and dealing them out would move some to before they were typed.

## Change on 2026-12-28, after a first look at LoCoMo's tuning data

**How much tokens count when choosing.** The crate chose what to wake by probability ÷ tokens. We had tuned on LoCoMo's conversations 1 to 3 and saw that plain search does better when it ignores tokens: it found 73.3% instead of 70.0% within 500 tokens, and 58.5% instead of 55.1% within 200. With probability ÷ √tokens it was 72.2% and 58.3%. LoCoMo's details are whole messages, and the long ones are needed more often.

So the crate has a new setting, `thrift`: traces are chosen by probability ÷ tokens^thrift. We try 0, 0.5 and 1, before any other setting. Plain search, version 1 and the lasting graph each get their own best value, and versions 2 to 5 keep the one from version 1. The published recipe still goes by its score alone, as described.

Nothing had been run on WildChat yet, nor on any test data, by any version.

## Change on 2026-12-29, during tuning

**What do gists cost?** On the tuning part of WildChat, version 1 found 28.4% within 120 tokens and plain search 43.8%. The two rank details in the same way, but version 1 pays for the gist of every engram that wakes, and in WildChat a gist is as long as a detail or two. This may hide what associations do. So three more versions run with gists that cost nothing: version 1, the whole engram (version 5 on WildChat, version 2 on LoCoMo) and the lasting graph. They keep the settings of the versions that pay. They aren't fair rivals of plain search as they are, because a model would have to read those gists. They show how much of a difference comes from paying for them.

By then, tuning had finished on LoCoMo, and on WildChat for plain search and version 1. Nothing had been run on test data.
