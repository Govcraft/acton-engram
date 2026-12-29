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

## Part 2, later real chats

Not scored yet.
