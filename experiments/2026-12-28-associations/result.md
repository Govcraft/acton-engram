# Result: associations help where similarity fails, but the engram loses more by paying for gists

> **Corrected on 2026-12-29.** Two things on this page about LoCoMo-Plus, the hints, are misleading.
>
> - **Associations didn't find more hints. They brought back more of each hint that similarity had already found.** Every detail of a hint's engram counts as needed there, so once one wakes, waking the others scores points. Counting whether any of a hint was found, waking that spreads inside an engram finds slightly fewer: 53.4% against 55.9% at 500 tokens, and 43.1% against 45.1% at 200, both without the cut-off below.
> - **Plain search was held back by our cut-off, and the recipe wasn't.** Everything below a probability of 0.001 stayed silent, except in the recipe. Without that cut-off, plain search finds 34.3% and 26.8% of the hints' details, and not 19.1% and 15.8%. That is more than the recipe's 26.4% and 17.1%. For LoCoMo's questions it makes no real difference (70.2% and 55.8%).
>
> The text below is as it was. The scripts are `plain1.py`, `plain2.py` and `anyhit.py` in [the next exploration](../2026-12-29-second-shape/neurons/README.md).

Associations found more of the hints that don't resemble the message that needs them. On ordinary questions about the past they made no clear difference. In real chats every part of the engram except fading helped at the same number of tokens, but with a limit on wrong wakes associations found fewer.

As built, the engram finds fewer needed details than SurrealDB's recipe on all three sets at the larger token budget, and at the smaller one on all but LoCoMo-Plus, where there is no clear difference. It finds fewer than plain similarity search on two of the three. The main cause is that an engram has to show its gist whenever any part of it wakes. In real chats those tokens cost 14 points, about twice what the other parts gain.

The [plan](plan.md) was committed first. Every setting was chosen on other data, and committed in `4236b69` before any test data was scored. No language model answered anything, so this is about what wakes and not about answers.

## Real chats: WildChat, 1,425 people

| Version | Found, 120 tokens | Found, 50 tokens | Not needed, 120 | Details kept |
|---|---|---|---|---|
| Plain search | 43.7% | 27.3% | 9.2 | 630 |
| 1. Similarity | 29.3% | 14.0% | 3.9 | 643 |
| 2. Within | 33.4% | 16.1% | 5.4 | 639 |
| 3. Use | 33.8% | 16.2% | 5.4 | 638 |
| 4. Strength | 35.9% | 17.3% | 5.4 | 637 |
| 5. Fading, the whole engram | 34.5% | 16.5% | 5.2 | 275 |
| Lasting graph | 35.5% | 17.7% | 5.0 | 637 |
| SurrealDB's recipe | **45.5%** | **28.4%** | 8.0 | 625 |
| Whole engram, free gists | 44.5% | 27.1% | 8.7 | 272 |
| Lasting graph, free gists | **47.0%** | **28.9%** | 9.1 | 627 |

"Not needed" counts the details that woke for nothing with each message.

| Part | 120 tokens | 50 tokens | By the plan's rule |
|---|---|---|---|
| Paying for gists (1 against plain) | −14.4 (−15.1 to −13.8) | −13.3 (−14.0 to −12.6) | Hurts |
| Waking spreads inside an engram | **+4.2 (3.5 to 4.9)** | **+2.1 (1.6 to 2.7)** | Helps |
| What is used together becomes associated | +0.3 (0.2 to 0.5) | +0.1 (0.0 to 0.1) | Helps, by very little |
| Used traces wake more easily | **+2.1 (1.8 to 2.5)** | **+1.1 (0.9 to 1.4)** | Helps |
| Fading | −1.4 (−1.9 to −1.0) | −0.8 (−1.2 to −0.4) | Hurts |
| All associations (5 against 5 without them) | +3.8 (3.2 to 4.4) | +1.9 (1.3 to 2.4) | Help, but see below |
| Credit by probability, against full credit for all that wakes | **+12.4 (11.4 to 13.4)** | **+6.0 (5.3 to 6.8)** | Helps |

| The whole engram against | 120 tokens | 50 tokens |
|---|---|---|
| Plain search | −9.2 (−10.0 to −8.4) | −10.8 (−11.5 to −10.0) |
| Lasting graph | −1.0 (−1.7 to −0.4) | −1.2 (−1.7 to −0.7) |
| SurrealDB's recipe | −11.0 (−11.9 to −10.1) | −11.9 (−12.7 to −11.1) |
| With free gists: plain search | +0.8 (0.0 to 1.6) | −0.2 (−0.8 to 0.5) |
| With free gists: lasting graph, also with free gists | −2.5 (−3.2 to −1.8) | −1.7 (−2.3 to −1.1) |
| With free gists: SurrealDB's recipe | −1.0 (−1.9 to −0.1) | −1.2 (−2.0 to −0.5) |

**The two scores disagree about associations.** With a cut-off that gives about 2 wrong wakes for each message ([staying quiet](#staying-quiet)), spreading inside an engram finds 2.0 points less (1.3 to 2.7) and not 4.2 more. All associations together find 2.5 less (1.8 to 3.2). The plan says not to pick one of the two scores. A likely reason for the gain at equal tokens is that once a gist is paid for, the other details of that engram are cheap to add. When gists are free, the whole engram gains nothing clear over plain search.

**Free gists are a design that can be built.** They stand for an engram that doesn't show its gist unless it earns its place. What we don't know is whether a model understands a detail without its gist.

## Long conversations: LoCoMo, 1,153 questions about 7 conversations

| Version | Found, 500 tokens | Found, 200 tokens | Not needed, 500 |
|---|---|---|---|
| Plain search | 69.9% | 55.6% | 10.8 |
| 1. Similarity | 67.3% | 52.2% | 8.2 |
| 2. Within | 67.9% | 52.6% | 9.5 |
| Lasting graph | 70.1% | 54.6% | 9.3 |
| SurrealDB's recipe | 72.2% | 57.8% | 12.0 |
| 2. Within, free gists | 69.9% | 55.0% | 11.6 |
| Lasting graph, free gists | 72.1% | 58.1% | 11.4 |
| 2. Within, with keywords | 67.1% | 51.8% | 11.7 |

- **Spreading inside an engram** has no clear effect here by the plan's rule: +0.6 (0.1 to 1.1) and +0.4 (−0.4 to 1.2). We expected it to help.
- **Which messages belong together matters.** Dealing the messages at random to engrams of the same sizes finds 4.6 points less (3.3 to 6.0) within 500 tokens and 2.7 less (1.3 to 4.3) within 200.
- **The lasting graph** finds 2 to 3 points more than version 2 at both budgets, with paid and with free gists.

## Hints that aren't alike: LoCoMo-Plus, 401 messages

| Version | Found, 500 tokens | Found, 200 tokens | Not needed, 500 |
|---|---|---|---|
| Plain search | 19.1% | 15.8% | 5.5 |
| 1. Similarity | 18.1% | 14.8% | 4.8 |
| 2. Within | 22.2% | 18.5% | 5.2 |
| Lasting graph | 25.2% | 21.4% | 5.1 |
| SurrealDB's recipe | 26.4% | 17.1% | 10.5 |
| 2. Within, free gists | 23.1% | 19.7% | 5.9 |
| Lasting graph, free gists | 26.6% | 21.6% | 5.8 |
| 2. Within, with keywords | 18.6% | 15.1% | 5.8 |

We expected associations to do nothing here. They helped: spreading inside an engram found +4.1 (3.0 to 5.2) and +3.6 (2.6 to 4.5) points more than version 1, and even with paid gists version 2 beat plain search by +3.1 (1.9 to 4.4) and +2.6 (0.9 to 4.2). The likely reason is that a hint can now be reached in two ways, through its own words and through its gist.

## The restaurant and the allergy

**The allergy stayed asleep in every version.** Of the 12 related stories, similarity found none, and spreading found two (the 7th and 12th). The recipe found 6, with 8.4 details for each request that weren't needed. It found almost as many of the unrelated ones, so that isn't association.

The probabilities were fitted to LoCoMo's questions, and by that measure a request such as "Can you book a restaurant for Friday night?" resembles nothing at all, not even "Dinner at the Thai place". Everything fell below the least probability of 0.001. We only saw this after the test, so what follows is exploration.

## Exploration, decided after seeing the results

[`exploration.py`](exploration.py) prints all of this, and [`exploration.txt`](exploration.txt) holds its output.

**1. Without a least probability, associations lead from the request to the detail.** These are the 12 stories within 60 tokens, with the number of details that weren't needed:

| Version | Learned in a related situation | In an unrelated one |
|---|---|---|
| Plain search | 7 (9.0) | 6 (8.8) |
| 1. Similarity | 4 (3.7) | 3 (3.7) |
| 2. Within | 9 (4.9) | 3 (5.2) |
| 2. Within, with stronger associations (0.75) | **12 (6.0)** | 3 (6.7) |
| SurrealDB's recipe | 6 (8.4) | 5 (8.5) |

The peanut allergy is among the 12. This is the effect that the engram is meant to have, and it appears only where the detail was learned in a related situation. But we wrote the stories, and the strength 0.75 was picked after the fact.

On LoCoMo-Plus, version 2 then finds 37.4% and 27.4%, plain search 34.3% and 26.8%, and the recipe 26.4% and 17.1%. Version 2 against the recipe is +11.0 (8.0 to 13.9) and +10.3 (7.1 to 13.2). Against plain search it is no longer clear.

**2. A probability can't say when to stay quiet, but rank can.** The cut-offs that gave 2 wrong wakes on the tuning data let plain search find 38.7% of what LoCoMo's test questions needed. Always waking the 3 most similar messages finds 51.7%, with 2.4 wrong. A similarity of 0.7 means something else for each cue, so one fitted curve doesn't fit them all. The recipe cuts off by rank, which probably explains why it does so well in the quiet scores.

**3. Keywords help, once their rarity is counted properly.** Our keyword option did nothing clear in the test. It had learned from the tuning conversations how rare each word is, so the names of new speakers counted as very rare, though they are in every message. When each conversation counts its own words, keywords add +5.9 (4.7 to 7.4) and +4.2 (2.0 to 6.3) points to version 2 on LoCoMo. Against the recipe that is +1.6 (−0.1 to 3.6) and −1.0 (−3.0 to 1.1), even with paid gists.

**4. One check was stopped.** To see whether associations gain anything in real chats without gists to share, versions 2 and 4 ran with free gists on WildChat's test part. We stopped them after 27 minutes, with no scores. When gists cost nothing, nearly all of them wake for every message and become associated with what comes next, so the memory swells. This also blurs what the free-gist versions above say about use. The question needs a crate in which gists wake only when they earn it.

## What this means for the crate

1. **Don't make an engram pay for its gist whenever it wakes.** A gist should wake when it earns its place, like any other trace. This is the largest loss by far.
2. **Judge a match against the other matches for the same cue**, and not by one fitted curve. Without this, unlike requests wake nothing.
3. **Try letting several weak routes add up.** The lasting graph does, and it found more than our best-route rule on all three sets. It differs in other ways too, so this is a guess.
4. **Keep credit by probability.** Strengthening everything that wakes was the worst choice of all.
5. **Let fading cost less.** It now loses about a point. It could make old details harder to wake before it silences them.
6. **Keywords belong in the first step.** The caller can already add them.

## What we expected, and what happened

| Expected | Happened |
|---|---|
| Spreading inside an engram helps on LoCoMo | No clear effect there. It helps on WildChat and LoCoMo-Plus |
| Use and strength help on WildChat, strength the most | Both help, by less than spreading does |
| Fading makes no clear difference to what is found | It costs about a point |
| Similarity does worse than plain search, because of gists | Yes, and by far more than we thought |
| Associations do nothing for LoCoMo-Plus | They help |
| Associations help in the related stories only | 2 of 12 in the test. Clearly so in the exploration |

## Staying quiet

This is score 3: what each version finds with the cut-off that gave 2 wrong wakes for each message on the tuning data. The cut-offs carried over badly to LoCoMo-Plus, where hardly anything woke. See the second point of the exploration.

| Version | WildChat | Wrong | LoCoMo | Wrong |
|---|---|---|---|---|
| Plain search | 11.4% | 2.0 | 38.7% | 2.2 |
| 1. Similarity | 17.4% | 2.0 | 38.9% | 2.1 |
| 2. Within | 15.4% | 2.1 | 37.4% | 2.4 |
| 3. Use | 15.5% | 2.1 |  |  |
| 4. Strength | 16.1% | 2.1 |  |  |
| 5. Fading, the whole engram | 16.3% | 2.0 |  |  |
| 5 without associations | 18.7% | 2.0 |  |  |
| 5 with full credit | 14.9% | 2.1 |  |  |
| Lasting graph | 16.3% | 2.1 | 37.5% | 2.2 |
| SurrealDB's recipe | 21.9% | 1.8 | 52.2% | 2.0 |
| The last version, with keywords | 15.7% | 2.1 | 52.4% | 6.1 |

## Limits

- The next version of the crate can't be judged on this test data, because these results will have shaped it.
- Everything in the plan's list of limits holds.
- The gists are the first words of a message, up to 12. In WildChat a gist costs 16 tokens and a detail 15 (medians), and an engram has 2.3 details on average. Shorter gists would cost less.
- Several settings ended at the edge of what was tried: the strength of associations, their boost, the ease and the fade activities on WildChat. Better values may lie further out.
- The recipe is our own version of a published article, run on data that it wasn't made for.

## How it was run

| Item | Value |
|---|---|
| Plan | committed in `329230e`, with dated changes in `3baf513`, `ea93004` and `696bec8` |
| Settings | [`settings.json`](settings.json), committed in `4236b69`. Every score behind them is in [`tuning.json`](tuning.json) |
| Test | 2026-12-29, 01:29 to 02:19 UTC, from commit `4236b69` |
| Running it again | Use commit `b462e4a` or earlier. After it, a gist has to earn its tokens in the crate, so the versions named `engram` find other things |
| Replay program | `engram-replay`, sha256 `c68e1cca…8578c`, built with rustc 1.101.0 |
| Machine | x86-64 Linux, 4 cores, 16 GB, no GPU |
| Inputs | [`inputs.sha256`](inputs.sha256), written by `associations.py`, which names every dataset and its version |
| Embeddings | `potion-base-8M` for WildChat, Harrier 0.6B for the rest, both as pinned in the earlier experiments' scripts |
| Seeds | 0 for the bootstrap. The replay uses no randomness |

[`test`](test) holds the scores for each person, conversation or hint, and [`tables.txt`](tables.txt) every table and comparison. People are numbered in order, with nothing that leads back to the dataset's identifiers.

**Repeated:** LoCoMo, LoCoMo-Plus and the related stories were scored a second time without the kept rows, and gave the same scores.

**Stopped runs:** tuning was started three times. The first run was stopped to add the free-gist versions, and the second ended with an error, because the program refused `hops=0`. The scores that they had in common were the same.
