# Plan: does the engram find more once its two weak rules are gone?

Started on 2026-12-29, after [the first test of associations](../2026-12-28-associations/result.md), and before any of the data below was downloaded. The settings and the exact versions get added, with a date, before anything here is scored.

## Why

The first test found two rules that cost more than associations bring:

1. **An engram that wakes always shows its gist.** In real chats that lost 14 points.
2. **One fitted curve turns every similarity into a probability.** A similarity of 0.7 means something else for each cue. One cut-off for all of them silenced nearly every detail for requests that resemble nothing in the memory.

It also left a gap to SurrealDB's recipe that these two don't explain.

## What explains the gap to the recipe

Keywords. [`exploration.py`](exploration.py) takes the recipe apart on the tuning data of the first test:

| WildChat, tuning | Found, 120 tokens | Found, 50 tokens |
|---|---|---|
| Plain search | 43.8% | 26.0% |
| The recipe | 46.3% | 27.7% |
| The recipe without its half-lives | 46.6% | 27.8% |
| Plain search with keywords in the embedding (share 0.5) | 48.8% | 29.9% |

On LoCoMo's tuning part, plain search with keywords finds 76.0% and 62.7%, and the recipe 75.9% and 60.6%. So the recipe does well because it looks for words as well as meaning. Its decay adds nothing here.

## The two new rules

Also explored, and not settled: [keywords as neurons](neurons/README.md) with links between them.

**A gist earns its place.** It is chosen like any other trace, by its own probability and its own tokens. A detail can wake without it.

**A match is judged against its rivals.** The probability comes from how far a similarity stands out from those of the 50 most similar traces for the same cue, in units of their spread. This is what plain search finds when its cut-off gives 2 wrong wakes for each message on LoCoMo's tuning part, and the same cut-off is used everywhere:

| Judged by | LoCoMo, tuning | WildChat, tuning | LoCoMo, test | LoCoMo-Plus |
|---|---|---|---|---|
| Similarity itself | 32.6% (2.0 wrong) | 1.7% (0.6) | 35.9% (2.2) | 0.0% (0.0) |
| The 50 most similar | **53.7% (2.0)** | **9.9% (2.3)** | **51.0% (1.9)** | **17.0% (2.2)** |

One cut-off now means nearly the same thing in all four sets. The last two had been scored by the first test, so they can't confirm anything.

**Small memories.** Added on 2026-12-29, from LoCoMo's tuning part only ([`small.py`](neurons/small.py), run beside [`proto.py`](neurons/proto.py)). With fewer than 50 details, the rivals say little about the cue. The mean and the spread then each lean on the usual ones for the embedding model, by the share of rivals that are missing. The cut-off stays the one that gives 2 wrong wakes for each cue in the full memories:

| Details in the memory | 5 | 10 | 20 | 50 | 200 |
|---|---|---|---|---|---|
| Similarity itself | 31.7% | 31.7% | 31.8% | 32.2% | 32.6% |
| The rivals alone | 0.5% | 26.0% | 41.3% | 58.9% | 61.8% |
| **Leaning on the usual values** | **49.7%** | **47.9%** | **48.6%** | **58.9%** | **61.8%** |

It wakes about half a wrong detail for each cue in memories of up to 20, and up to 1.9 in larger ones. The usual values are a mean of 0.588 and a spread of 0.024 for Harrier 0.6B. A caller with another model has to measure its own.

Still to be settled on tuning data: how strong associations should be on the new scale.

## Exploration to come: associations written when an engram forms

Added on 2026-12-29, before any model had written one. Word vectors and words that appear together don't know that a nut allergy matters when booking a restaurant. A language model does. [`associate.py`](associate.py) shows a model each engram once, on its own, and asks when each message would matter, with a weight from 1 to 5 for how bad it would be to forget it then. It never sees a question, a hint's cue or another engram. Waking stays free of model calls.

It is tried on LoCoMo and LoCoMo-Plus with [every hint of a conversation in one memory](neurons/README.md), learned on conversations 0 to 2 and scored on 3 to 9. That data is used up, so this can only choose a design. All versions learn their overall weights in the same way:

1. similarity plus keywords
2. 1 and the written associations, all counted alike
3. 1 and the written associations, each times its weight
4. 3 and links within the engram
5. 4 and keyword neurons

Version 2 is a rival as much as a version: searching text that a model wrote for each memory is a known method (doc2query). The engram has to beat it, and the weights have to beat counting all alike. The cost of writing gets reported in tokens.

**A control, added before any association had been read.** A stand-in run with four made-up phrases scored up to 37.5% on hints, only because the phrases sat on the first message of each engram, where hints are. So each score is repeated with the phrases shuffled between messages, with counts and weights kept in place. Only the gain over the shuffled run counts as knowledge.

**The comparison that counts, fixed on 2026-12-29 before any written association was read or scored.** `neurons/written_links.py` scores them under the crate's own rule: a cue wakes a written phrase by how it stands among the 50 best phrases, and what wakes is passed to its message, times the weight. Written associations help if "written, by weight x1.0" finds more than "nothing written" and more than the same run shuffled, on conversations 3 to 9, for hints without a loss on questions. Both "share found" and "found at all" are reported, and the other rows are exploration. This data has been used before, so a gain still needs new data.

## After that: associations from a background pass, as in sleep

Added on 2026-12-29, before any written association had been scored. People are thought to rework the day's memories during sleep. An agent can do that as an ongoing background process: a model looks at several engrams together and adds, reweights or drops the links between them. Writing at formation sees one engram, so it can't link two.

If associations written at formation beat the shuffled control, the background pass is compared with them at an equal number of tokens spent on writing:

1. written once, at formation
2. written by the background pass alone
3. written at formation, then reworked by the background pass

The pass sees only engrams that already exist at that point, never a later question or cue. Which engrams it looks at together is part of its design, and gets written down here before it runs.

For the crate this means that links can arrive after an engram has formed. They come in as plain input, with the time given by the caller, so the crate still calls no model and a saved run replays the same. The actor that owns the memory would run the pass.

## A fair test

The new rules were chosen after seeing the first test's scores. So that data is used up, and from now on it counts as tuning data. The new versions are judged on data that nothing here has been run on:

| Data | What it shows | Why it is new |
|---|---|---|
| LongMemEval-S, cleaned (`xiaowu0162/longmemeval-cleaned` at `98d7416c`, MIT), 500 questions | Ordinary questions about long histories, with the needed turns marked | Never used in this project |
| WildChat-4.8M (`allenai/WildChat-4.8M` at `c827c6df`, ODC-BY), only conversations dated after the last one in WildChat-1M, from people who aren't in WildChat-1M | Real chats, with use and time | Later people and conversations |
| InMind, 125 tasks, if we can get the data | Needs that share no words or meaning with the memory, such as a nut allergy and macarons | Made by others for exactly this problem |

The first two are needed for a result. InMind ([arXiv:2607.24368](https://arxiv.org/abs/2607.24368)) reports that six memory systems brought back the needed memory in at most 12% of its tasks. Its memories are single remarks with nothing learned beside them, so we expect associations alone to help little there.

### Details, fixed on 2026-12-29 before any of this data was downloaded

**Memories.** For LongMemEval, one memory for each question: the sessions of its history in order, six messages to an engram, one detail for each message, as for LoCoMo. A message longer than 60 tokens is split at the ends of sentences into details of up to 60 tokens. If a message is marked as needed, all of its parts count as needed, and the score is the share of needed messages of which at least one part wakes. Abstention questions have nothing to find and are left out. WildChat is prepared exactly as in the first test.

**Changed on 2026-12-29, after counting the data's sizes and before scoring anything:** only what the person said is stored, not the assistant's answers. The answers hold 26 million words against 4 million, and the embedding model would need about half a day for them on our computer. So the 56 questions about what the assistant said have nothing to find and are left out. An engram is then up to six of the person's messages from one session. This matches the real chats, whose details also come only from what people typed. It says nothing about remembering the assistant's own words.

**Main measures.** All are the share of needed details found, at 500 tokens for LongMemEval and 120 for WildChat:

1. LongMemEval, all question types except preferences
2. **LongMemEval, preference questions.** They ask for advice without saying that a remark from long ago matters, which is the allergy problem. There are only about 30, so the range will be wide
3. WildChat, later people

**Added on 2026-12-29, before anything was scored:** for each measure we also count how often anything needed was found at all. On LoCoMo-Plus, links brought back more of the hints that similarity had found but found no more hints, and the first score hid that. A gain that shows only in the first score is described that way. The rivals also have no cut-off, because ours had held plain search back.

InMind becomes a fourth if we get it. Smaller budgets, 200 and 50 tokens, and the search at about 2 wrong wakes are reported too.

**Versions.** Weights that are learned come from data used before (LoCoMo, LoCoMo-Plus and WildChat's tuning part), by the same procedure for every version. Settings, weights and code are committed before the new data is scored, and it is scored once.

| Version | What it adds |
|---|---|
| Similarity | |
| **Similarity plus keywords** | The rival that counts |
| SurrealDB's recipe | |
| The lasting graph | Fixed links, and spreading as in HippoRAG |
| The crate as it is when the settings are committed | Whatever has earned its place by then |
| The crate with each of its parts switched off | What each part is worth |
| Similarity, keywords and written associations without an engram | Only if the crate uses written associations |

**The versions as they are scored** are in [`fair/settings.json`](fair/settings.json), fixed on 2026-12-29 with the crate as of `4d90de9` (PR 22) and before any score. Compared with the table above, there is no version with written associations, because they haven't earned their place yet. The graph is scored with keywords too, because without a cut-off it is the strongest rival we know of. The texts are embedded on a graphics card with the same model file, because our computer would need half a day.

**The versions for later real chats**, also in `settings.json`, were fixed on 2026-12-29 after LongMemEval was scored and before anything was scored on these chats. All settings come from the first test's 340 tuning people, of whom the 260 with 5 or more needed details count. LongMemEval's result changed none of them.

- The rival gets its own best share of keywords, half of the embedding. It finds 49.0% of the tuning people's needed details at 120 tokens. Until now we had compared the crate with a quarter, which finds 46.9%, so our earlier notes made the crate's lead look larger than it is. Those notes also said 160 people. It was these 260.
- The crate uses the same half, and finds 51.6%. A weaker link of 0.1 did as well (51.3% and 32.7%, against 51.6% and 32.3%), so we kept the 0.25 used everywhere else.
- `fair/chats.py` found 1,423 people with ten or more sessions by their times. 971 are left after leaving out repeated and pasted text, as in the first test, with 19,982 sessions. How rare a word is comes from the first test's tuning people.
- One message of 134,357 names 95 details, and an engram holds at most 63. The first try stopped there before it gave any score. The message now keeps its first 63 for every version (added on 2026-12-29, before any score).
- The score is per person, as in the first test, and people with fewer than 5 needed details don't count.

**What counts as a gain.** The crate finds more than similarity plus keywords, and the 95% range of the difference stays above 0. It is worked out for each measure by drawing questions or people again 10,000 times. With three main measures, one could pass by luck, so the result names all three whatever they show, and a range that only just clears 0 on one of them is called weak. If the crate gains on none, associations haven't earned their place, and we say so.

**What this can't show.** Whether a model answers better with what woke. That needs model runs, and comes after.
