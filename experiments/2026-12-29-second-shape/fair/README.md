# The fair test

[The plan](../plan.md#a-fair-test) and [the versions](settings.json) were committed before any score. Each part is scored once.

## Part 1, LongMemEval: no gain

Scored on 2026-12-29 at commit `361b6a7`, with 419 questions. Each has its own memory of about 363 details.

Share of the needed messages found. The last column is the crate minus similarity plus keywords, with its 95% range:

| Questions | Tokens | Similarity | **Similarity plus keywords** | The recipe | The crate without links | **The crate** | Difference |
|---|---|---|---|---|---|---|---|
| All but preferences (389) | 500 | 94.4% | 95.1% | 93.4% | 95.1% | 93.9% | **−1.2 [−2.2, −0.1]** |
| All but preferences (389) | 200 | 82.3% | 83.4% | 83.0% | 83.4% | 82.3% | −1.1 [−2.5, +0.2] |
| Preferences (30) | 500 | 93.9% | 95.6% | 89.4% | 95.6% | 98.3% | **+2.8 [−3.3, +11.1]** |
| Preferences (30) | 200 | 84.4% | 77.8% | 63.3% | 77.8% | 77.8% | 0.0 [0.0, 0.0] |

The two bold differences are main measures. By the plan's rule neither is a gain, and on the first the crate is slightly worse.

**The links cause the loss.** Without them the crate finds exactly what similarity plus keywords finds. With them it loses most on questions that need several sessions (90.3% against 93.3%). A likely reason, not tested: here the needed messages sit in different sessions, with mostly unrelated messages beside them. Our links join every detail of an engram equally, so a detail that wakes brings its neighbours along, and they take tokens from what was needed. In LoCoMo the neighbours are often part of the answer.

**Two changes since the first test do help.** The crate with the first test's settings finds 87.4%, 6.6 points less [4.6, 8.8]. Without rivals it is 88.7%, 5.3 points less [3.7, 7.1]. They bring the crate level with plain search and not past it.

**This part leaves little room at 500 tokens.** Plain similarity already finds something needed for 98.5% of the questions. We didn't choose another budget after seeing this.

**What was counted.** All numbers, also for "anything needed at all" and for each kind of question, are in [`raw/longmemeval.txt`](raw/longmemeval.txt). The scores for every question are in the two CSV files beside it.

**How it ran.** `prepare.py`, then `score.py`, on an NVIDIA RTX PRO 5000 (Blackwell, laptop), with llama-server 1.1.1-dev. Its commit wasn't recorded, because the program reports it as unknown. One change was made there: the server's port, 8199 for 8099, because another program used 8099. The memories and texts matched ours by checksum:

- `memories.json`: starts `2410a8b3`
- `texts.json`: starts `caeef41a`

## Part 2, later real chats: no gain

Scored on 2026-12-29 at commit `131c4db`, with 971 people from WildChat-4.8M whom we hadn't used. The score counts the 801 with at least 5 needed details, as the plan says.

Share of the needed details found, with the 95% range of the crate minus similarity plus keywords:

| Tokens | Similarity | **Similarity plus keywords** | The recipe | The crate without links | **The crate** | Difference |
|---|---|---|---|---|---|---|
| 120 | 44.0% | 47.8% | 45.2% | 46.0% | 48.3% | **+0.5 [−0.3, +1.4]** |
| 50 | 27.1% | 30.1% | 28.1% | 29.2% | 30.5% | +0.4 [−0.3, +1.1] |

The bold difference is a main measure. By the plan's rule it isn't a gain. With part 1, the crate gains on none of the three.

**It finds something needed for fewer messages.** At 120 tokens that is 58.2% against 60.0%, 1.8 points less [0.8, 2.7]. At 50 tokens the two are level.

**It does beat the other versions.** At 120 tokens it finds 3.1 points more than SurrealDB's recipe [2.2, 4.1], 4.3 more than similarity alone and 12.8 more than the graph. It also wakes 9.3 details a message that weren't needed, against 11.3 for similarity plus keywords.

**The links help here.** They add 2.3 points [1.9, 2.8] at 120 tokens. In part 1 they cost 1.2.

**Fading costs the most.** With `fade` left out and everything else the same, the crate finds 51.8%, 3.5 points more than with it [2.8, 4.2], and 4.0 more than similarity plus keywords [3.5, 4.6]. That last number isn't a result: we chose the version with fading as the main one, and picked this one out afterwards.

**It costs in two ways.** A trace grows weaker with age, wakes less easily, and after 240,000 tokens without use it is gone. This was looked at after the score, so it is a lead and needs its own test:

| At 120 tokens | People | Fading costs | The crate minus similarity plus keywords |
|---|---|---|---|
| History too short for anything to be gone, so only the order changes | 673 | 1.8 [1.2, 2.4] | +2.2 [1.4, 3.0] |
| Longer history, so details are gone too | 128 | 12.6 [10.4, 15.0] | −8.2 [−10.6, −6.0] |

People often come back to old things. For the few with a long history, the crate had moved those down or forgotten them.

**What fading saves.** Added up over all people and wakings, the crate held 29% of the details that it holds without fading. Most of that saving comes from a few people with very long histories.

**What was counted.** All numbers are in [`raw/wildchat-later.txt`](raw/wildchat-later.txt), and those of every person in the two CSV files beside it. They hold no text and no identifiers from the data set. [`fading.py`](fading.py) made the table on fading.

**How it ran.** `chats.py`, `people.py`, then `score_chats.py`, with `engram-replay` built from that commit, on a cloud machine with 4 processors. One message has 95 details, and an engram holds at most 63, so the first try stopped before it gave any score. Every version then got that message's first 63 details. The plan records this.
