# Keywords as neurons: exploration, not a result

Written on 2026-12-29. Everything here was tried on data that earlier tests had already used, so it can suggest a design and can't confirm one.

**The idea.** Each keyword is a neuron with its own word vector. A cue wakes the neurons near its own keywords. That activity spreads through the engrams whose keywords match it best, and rarer keywords count for more. The few overall weights (how much meaning, exact words, neurons, spread, past use and the rest of the engram count) are learned from example cues, with the same procedure for every version ([`learn.py`](learn.py)).

## What we found

**1. Hints: most of the first gain came from the shape of the test.** LoCoMo-Plus plants one hint in a conversation, as one extra engram of one or two short details. The conversation's own engrams hold about 5.4 longer ones. Weights learned there can find the hint by its shape. With separate conversations for learning and scoring, `fair.py` gave 43.0% against 31.1% for similarity plus keywords, and `gate.py` up to 58.9% against 37.0%. **Don't quote those numbers.**

`joint.py` removes the giveaway. It puts all the hints of a conversation, about 40, into one memory and asks both the questions and the hints there. Learned on conversations 0 to 2, scored on 3 to 9, details found within 500 and 200 tokens:

| Version | Questions | Hints |
|---|---|---|
| SurrealDB's recipe | 72.0%, 57.5% | 29.6%, 20.4% |
| Similarity plus keywords | 71.7%, 59.0% | 31.2%, 22.5% |
| Links in the engram, two ways of waking | 73.4%, 62.1% | 32.3%, 24.6% |
| Links in the engram and neurons, two ways of waking | **74.4%, 62.9%** | **34.5%, 24.8%** |

Last row minus similarity plus keywords, with 95% ranges: questions +2.7 [0.8, 4.8] and +3.9 [1.2, 6.6], hints +3.2 [-1.2, 7.9] and +2.3 [-1.4, 6.6]. Neurons add +1.0 [-0.8, 2.6] and +0.7 [-0.8, 2.4] on questions, so their own share is unclear.

**2. Two ways of waking beat one.** Questions and hints want different weights. Learning one set for each and giving each half the probability (`gate.py`, `jointrun.py`) serves both better than one compromise. Letting the cue decide between them was worse on hints once the giveaway was gone.

**3. Real chats: past use brings the gain.** `wrun.py` learns on 160 people of WildChat's tuning part and scores 160 others. The 20 people with more than 600 details are left out to keep it quick. Details found within 120 and 50 tokens, with the difference to similarity plus keywords:

| Version | Found | Difference |
|---|---|---|
| Similarity plus keywords | 49.6%, 30.6% | |
| SurrealDB's recipe | 49.5%, 30.3% | -0.1, -0.4 |
| Past uses added | 52.8%, 33.3% | +3.2 [1.6, 5.0], +2.7 [1.0, 4.4] |
| Links in the engram and past uses added | 53.3%, 33.8% | +3.7 [1.7, 6.1], +3.2 [1.1, 5.2] |
| Neurons too, links fixed | 53.3%, 33.6% | +3.7, +2.9 |
| Neurons too, links learned from use | 54.0%, 32.7% | +4.4, +2.0 |

Links between keywords that are learned from use add +0.7 [-0.3, 1.7] at 120 tokens and lose 1.1 [0.1, 2.3] at 50, against the fourth row. Letting them fade changes nothing at 120 tokens. So here, keyword links that learn and fade don't beat fixed ones.

## The crate, step by step

The crate itself, on the first test's data with the first test's settings (`crate_steps.py`, scores in `crate_steps.txt`). It is the share of needed details found, and the last column compares the newest crate with the recipe, with its 95% range. The rules were changed after seeing these data, so this shows what each change does and doesn't prove a gain.

| Data, tokens | First test | A gist has to earn its place | Details choose first | Plain search | SurrealDB's recipe | Against the recipe |
|---|---|---|---|---|---|---|
| Real chats, 120 | 34.5% | 38.7% | **44.5%** | 43.7% | 45.5% | −1.0 [−1.9, −0.1] |
| Real chats, 50 | 16.5% | 22.0% | **27.1%** | 27.3% | 28.4% | −1.3 [−2.1, −0.5] |
| LoCoMo, 500 | 67.9% | 69.7% | **69.9%** | 69.9% | 72.2% | −2.3 [−4.2, −0.5] |
| LoCoMo, 200 | 52.6% | 54.8% | **55.0%** | 55.6% | 57.8% | −2.8 [−5.6, +0.5] |
| Hints, 500 | 22.2% | 22.6% | **23.1%** | 19.1% | 26.4% | −3.4 [−6.8, −0.1] |
| Hints, 200 | 18.5% | 19.3% | **19.7%** | 15.8% | 17.1% | +2.6 [−0.5, +5.9] |

What it finds more, it pays for with more details that weren't needed: 8.7 for each message in real chats at 120 tokens, against 5.2 in the first test. Its budget is the same. The gap to the recipe that is left is about what keyword search is worth, and these versions have none.

## The crate with its links weakened and keywords in its embeddings

On the joint memories, where questions and about 40 hints are asked of the same memory. The crate wasn't changed for this: it judges matches against their rivals (PR 19), and the caller mixes keywords into the embeddings it hands over. Each memory counts for itself how rare a word is.

Two settings were chosen on conversations 0 to 2: the strength of the links inside an engram (0.1, where the first test used 0.25), and how much keywords count in the embedding (15%). These are the scores on conversations 3 to 9, with the 95% range of the difference to SurrealDB's recipe:

| Version | Questions, 500 | Questions, 200 | Hints, 500 | Hints, 200 |
|---|---|---|---|---|
| SurrealDB's recipe | 72.0% | 57.5% | 29.6% | 20.4% |
| Crate, first test's rules for matching | 69.8% | 54.7% | 21.6% | 16.6% |
| Crate, no links, with keywords | 72.8%, +0.7 [−0.6, +2.1] | 60.5%, +3.0 [+1.1, +5.1] | 26.4%, −3.2 [−5.5, −1.4] | 18.9%, −1.4 [−3.0, +0.2] |
| Crate, links, no keywords | 70.8%, −1.3 [−3.0, +0.6] | 55.3%, −2.2 [−4.8, +0.7] | 34.1%, +4.5 [+2.7, +7.0] | 22.0%, +1.6 [−0.9, +4.5] |
| **Crate, links and keywords** | **74.8%, +2.8 [+1.0, +4.3]** | **60.8%, +3.3 [+1.1, +5.8]** | **30.9%, +1.2 [−1.4, +4.3]** | **21.2%, +0.9 [−2.1, +4.5]** |

**What the links are worth.** With keywords, adding links finds +2.1 [+0.7, +3.5] and +0.4 [−0.3, +1.1] points more for questions, and +4.5 [+2.3, +6.8] and +2.3 [+0.2, +4.6] for hints.

**Keywords help questions and hurt hints.** A hint shares no words with the message that needs it, so keywords only add noise there. One share for both is a compromise, as it was for the learned weights above.

**Why this isn't proof yet.** Conversations 3 to 9 weren't used to choose these two settings, but earlier versions were scored on them, and the rules were changed after that. There are only seven. The table's versions differ from the recipe in more than one way, so only the comparison with and without links isolates the associations.

**With waking that adds up, built into the crate.** An association passes on as much as it is strong (0.25), and a trace never passes on more than half of its waking in all. Both were chosen on conversations 0 to 2. On conversations 3 to 9:

| Version | Questions, 500 | Questions, 200 | Hints, 500 | Hints, 200 |
|---|---|---|---|---|
| **Crate** | **76.1%** | **62.5%** | 36.1% | 26.2% |
| Against SurrealDB's recipe | +4.1 [+2.4, +5.8] | +5.0 [+3.2, +7.2] | +6.4 [+2.9, +10.0] | +5.9 [+3.2, +8.8] |
| Against similarity plus keywords | +3.4 [+2.2, +4.6] | +2.0 [+0.7, +3.1] | +9.1 [+6.2, +12.1] | +7.0 [+4.8, +8.9] |

The gains for hints mean more of each hint, and not more hints found. See below.

**Real chats.** Settings were chosen on the 260 tuning people with enough needed details, with 25% keywords, and then scored once on the 1,425 test people. This is the crate as it was before waking added up. "Plain search" is the first test's, without keywords.

| Version | 120 tokens | 50 tokens |
|---|---|---|
| **Crate** | **48.0%** | **30.0%** |
| Against SurrealDB's recipe | +2.6 [+1.7, +3.4] | +1.7 [+0.9, +2.4] |
| Against plain search | +4.4 [+3.6, +5.1] | +2.7 [+2.2, +3.3] |
| Against itself without links | +1.4 [+0.9, +1.8] | +0.4 [+0.1, +0.8] |

The first test had already scored other versions on these people, so this isn't new data either.

With waking that adds up, the same settings that were chosen on the conversations (0.25, and half) are also the best of the four tried on the 260 tuning people. The crate finds 50.6% at 120 tokens and 31.7% at 50, where it found 49.2% and 30.1% before, the recipe 46.3% and 27.7%, and plain search with the same keywords 47.0% and 28.4%. **Corrected later that day:** plain search does better with half keywords, 49.0% and 30.0%, so that is the fair comparison. With half keywords the crate finds 51.6% and 32.3%. It hasn't been scored on the test people (`chats_crate_adds_up.txt`).

**Judging meaning and words separately doesn't help.** We also gave a cue two senses, meaning alone and meaning with 15% keywords, each judged against its own rivals, and took the better match. On the tuning conversations this looked good. On the other seven it only traded questions for hints: −0.8 to −3.3 points for questions, and +0.4 to +2.7 for hints that could be chance. So one embedding with both is enough (`senses.py`, `senses_test.py`).

**Hints that add up don't help either.** In the crate, a trace takes the best route to it. We tried letting the chances of its neighbours add up, and letting their drive add up as in a neuron, on the tuning conversations. The best of 13 ways averaged 48.6% over the four scores, against 48.3% for the best route, which is less than chance would give among so many tries. The best route stays (`add_up.py`, `add_up.txt`).

**What the links do and don't do.** We then counted whether anything needed was found at all, and tried a second way of spreading: each trace shares what woke it among its links, and what arrives adds up, as in HippoRAG's graph. On conversations 3 to 9, against the same version without links:

| Spreading | Questions, 500: share of the details | Found at all | Hints, 500: share of the details | Found at all |
|---|---|---|---|---|
| None | 72.8% | 80.8% | 27.0% | 45.0% |
| Best route, 0.1 (the crate) | +2.1 [+0.7, +3.5] | +1.6 [+0.1, +2.9] | +4.1 [+1.8, +6.6] | **−2.1 [−4.3, 0.0]** |
| Shared and added up, 0.5 | **+3.2 [+1.9, +4.4]** | **+2.4 [+1.2, +3.7]** | +10.5 [+7.9, +13.2] | **−2.5 [−4.6, −0.7]** |

- **For questions, the links are a real gain**, and sharing gives more of it than the best route: 76.0% at 500 tokens, and 62.4% at 200.
- **For hints, they aren't.** They bring back more of a hint that similarity had already found, and find slightly fewer hints. Every detail of a hint counts as needed, and hints are short, which a rule that shares among links favours. So the hint columns in the tables above overstate what the links do.
- **The hint has to be reached from outside its engram.** Something has to know that a restaurant and an allergy belong together. That is what the associations written by a language model are for, and they haven't been scored yet.

The full numbers are in `anyhit.txt`.

Scripts: `standing_fit.py` `flow.py`, `anyhit.py`, `plain1.py`, `plain2.py`, `jg.py`, `cfit.py`, `usual.py`, `joint_crate.py`, `joint_words.py`, `joint_words_score.py`; output in `joint_crate.txt`.

## Limits

- Only seven conversations are scored on LoCoMo. The ranges draw conversations again and then cues, and are rough with so few.
- The seven conversations had been seen in earlier explorations, which shaped the versions tried here.
- `wrun.py` learns from candidates that one hand-set version brought up.
- Several versions were tried and all are in the output files. No correction was made for that.

## Running it

**Links with weights that need no model.** `weighted_links.py` keeps the crate's rule and changes only how much each link inside an engram is worth. All of this data had been used before. Percentages at 500 and 200 tokens, with 15% keywords:

| What sets a link's weight | LoCoMo, seven conversations: questions | The same: hints | LongMemEval |
|---|---|---|---|
| No links | 72.8 / 60.5 | 26.4 / 18.9 | 95.1 / 83.0 |
| All equal, 0.25 | 76.1 / 62.5 | 36.1 / 26.2 | 94.2 / 82.0 |
| Closeness in time | 75.5 / 62.3 | 34.6 / 25.5 | 93.2 / 81.7 |
| Threshold: the neighbour must itself be near the cue (0.5, over 1) | 74.9 / 62.4 | 27.3 / 19.3 | 95.4 / 82.8 |

Weights from how alike two details are don't help either (three tuning conversations and LongMemEval). The threshold keeps most of the gain on questions, +2.2 [1.5, 2.9] and +2.0 [0.8, 2.9], and shows no harm on LongMemEval, +0.2 [−0.7, 1.2] and −0.2 [−1.7, 1.3]. It loses most of what links gave on hints. It was picked from 22 kinds on used data, so it needs new data before it counts.

**Links that act like a neuron.** Here everything that arrives is added up before the detail's own threshold, so a neighbour far from the cue stays asleep unless a lot arrives. Changes from having no links, at 500 and 200 tokens:

| Strength | LoCoMo, seven conversations: questions | The same: hints | LongMemEval |
|---|---|---|---|
| 16 | +1.5 / +1.0 | +1.4 / +1.2 | +0.6 / −0.4 |
| 32 | +2.8 / +1.9 | +3.0 / +1.6 | +0.3 / −1.9 |
| 64 | +3.5 / +1.9 | +6.2 / +5.5 | −1.0 / −6.8 |

The stronger the links, the better on LoCoMo and the worse on LongMemEval, as with equal links. A strength of 16 gains a little on LoCoMo without clear harm on LongMemEval (+0.6 [−0.2, 1.5] and −0.4 [−1.7, 0.8]). That is a safer rule than equal links, but a small gain.

So a link that knows only the engram's shape helps where neighbours belong together and hurts where they don't. Telling those apart may take knowing what the details mean, which a model's written associations could add.

## A model's written associations find what search misses

Scored on 2026-12-29 with [`written_links.py`](written_links.py), after [the plan](../plan.md) fixed the comparison that counts. Gemma 4 had written 7,474 associations when the engrams formed: for each message that matters, the situations in which it would matter, with weights from 1 to 5. It saw one engram at a time, and no question or hint.

Conversations 3 to 9, "by weight x1.0", without other links. Changes from nothing written, with 95% ranges over conversations:

| | Nothing written | Written | Shuffled |
|---|---|---|---|
| Hints, 500 tokens: share of what was needed | 26.4% | **31.1%**, +4.6 [2.1, 7.1] | 23.2% |
| Hints, 500 tokens: anything needed found | 44.3% | **53.6%**, +9.3 [5.7, 13.2] | 38.9% |
| Hints, 200 tokens: share | 18.9% | 20.9%, +2.0 [−0.2, 3.8] | 15.4% |
| Hints, 200 tokens: anything found | 34.3% | 37.1%, +2.9 [−2.1, 7.5] | 28.2% |
| Questions, 500 tokens: share | 72.9% | 72.6%, −0.3 [−1.4, 0.7] | 67.3% |
| Questions, 200 tokens: share | 60.3% | 58.5%, −1.8 [−3.3, −0.5] | 54.2% |

- **It passes at 500 tokens and not at 200.** Hints gain, and they gain over the shuffled phrases too, so the gain comes from what was written. At 200 tokens questions lose, and the gain on hints could be chance.
- **These are new hints.** Links inside an engram brought back more of a hint that had been found already. Written associations raise how often a hint is found at all, which nothing before them did.
- **They add to the other links.** With equal links, written associations add +3.4 [2.1, 4.8] to the share for hints and +8.2 [5.7, 11.1] to anything found, at 500 tokens.
- **The weights add nothing clear yet.** "All equal" does as well as "by weight".
- **A gentler rule costs less** (exploration). The weights squared, at half strength, was the best on hints in conversations 0 to 2. With equal links, on conversations 3 to 9, it keeps +2.9 [1.2, 4.5] on hints and +5.0 [2.5, 8.2] on anything found, and questions change by +1.0 [0.7, 1.3] at 500 tokens and −0.2 [−1.0, 0.5] at 200.

### With a scale of their own

The scores above judge situations on the scale fitted to memories. [`situation_scale.py`](situation_scale.py) fits one to situations, on conversations 0 to 2, by how likely it makes what was needed. It came out stricter: slope 0.607 and middle 9.163, against 1.106 and 4.184. Conversations 3 to 9, without other links, by weight, as changes from nothing written:

| | 500 tokens | Shuffled | 200 tokens | Shuffled |
|---|---|---|---|---|
| Hints: share of what was needed | +3.9 [1.4, 6.1] | −0.2 [−1.4, 0.7] | +1.6 [0.7, 2.9] | +0.2 [−0.4, 0.7] |
| Hints: anything needed found | +6.8 [3.6, 10.0] | +0.7 [0.0, 1.4] | +2.5 [1.1, 4.3] | −0.4 [−1.1, 0.0] |
| Questions: share of what was needed | +1.1 [0.3, 2.0] | −0.6 [−0.9, −0.3] | +0.5 [0.1, 1.1] | +0.1 [−0.3, 0.5] |
| Questions: anything needed found | +1.1 [0.1, 2.2] | −0.4 [−0.7, −0.2] | +0.4 [0.1, 1.0] | −0.1 [−0.6, 0.5] |

- **It gains on all of them and loses on none.** With the scale of memories, questions lost 1.8 points at 200 tokens. Hints gain a little less than they did.
- **Wrong associations do little harm.** Shuffled ones cost 3 to 6 points before, and now almost nothing.
- **With equal links** the gain at 500 tokens stays (hints +2.7 [1.1, 4.3], questions +1.0 [0.6, 1.5]) and at 200 tokens it is gone.
- **Whether a situation's waking also spreads makes little difference.** Hints gain +2.7 if it does and +2.0 if it doesn't.
- **Weights still add nothing.** All equal does as well.

This is exploration, on the same used data. It ran at commit `65d0864`, with the associations file whose SHA-256 begins `1637092f`. The output's SHA-256 begins `f9695d4e`, and it isn't in the repository yet.

**Limits.** These conversations have been used before, and there are only seven, so the ranges are rough. The hints were made for a benchmark by joining remarks and situations that belong together, and Gemma may be good at just that kind. It needs new data.

These are prototypes, kept as they ran. They read the work folder of [the first test](../../2026-12-28-associations/) at `/tmp/assoc`, and keep their own files in `/tmp/ll`. Order: `texts.py`, then `fair.py`, `gate.py`, `joint.py`, `jointrun.py`, `jointdiff.py`; for the chats `wtext.py`, `wprep.py`, `wrun.py`, `wdiff.py`. `wprep.py` and `wrun.py` need the texts of WildChat's tuning part, which aren't in this repository. The `.txt` files hold the output of each run. `crate_steps.py <data set> <engram-replay program>` scores a build of the crate.
