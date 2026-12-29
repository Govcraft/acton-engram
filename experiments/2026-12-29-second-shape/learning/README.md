# Learning from use

After [the fair test](../fair/README.md) found no gain, the owner asked for associations that are weighted like those between neurons. This part builds them from use, without a model. First we explored on chats we had already used. Then comes a test on people nobody has scored, planned below before any of its scores.

## What we found on used chats

This chose the settings, so it proves nothing. The raw scores are in [`raw/`](raw). It uses the 260 of the first test's 340 tuning people who have 5 or more needed details.

**Learning.** When a detail turns out to have helped with a message, the message becomes a situation in which that detail matters. Each further use adds weight. A later message like it then wakes the detail, even if the detail itself is not like the message.

**Two things have to be right, or it doesn't work:**

- **Only checked use may teach.** At first every detail that woke learned its message. Then it kept waking because it had woken, and the crate found 39% where it had found 52%, on some of these people. That build wasn't kept.
- **What is told again must be recognized.** Our replay stored a detail again when the memory had missed it. The copy starts with nothing learned. Now the old detail learns the message instead.

**A mistake of ours.** A script outside the crate first put learning at 54.0% against 45.4%. It had left out details that nobody needed and only learning could wake, so learning looked far better than it is. Those numbers are wrong, and nothing here uses them.

**Memory that keeps whole messages** is a new rival, because our goal names it. It stores each message as one text and shows or drops all of it. We count only the tokens of the details in it, which favors it: a real message has more words.

**The versions of [`settings.json`](settings.json) on these people**, at 120 tokens:

| Version | Needed details found | The crate finds more by |
|---|---|---|
| **The crate** | **55.0%** | |
| Similarity plus keywords | 49.0% | 6.0 [4.6, 7.6] |
| SurrealDB's recipe | 46.3% | 8.7 [7.2, 10.3] |
| Whole messages | 43.3% | 11.7 [10.1, 13.5] |
| Whole messages with the recipe | 42.1% | 12.9 [11.1, 14.8] |
| The crate without learning | 50.3% | 4.8 [3.5, 6.0] |
| The crate without recognizing | 53.1% | 1.9 [1.4, 2.5] |
| The crate without links | 54.9% | 0.1 [−0.5, 0.8] |

Links inside an engram add nothing any more. In the fair test they helped here and hurt on LongMemEval, so leaving them out is worth a test.

**The 801 later people of the fair test**, scored again with this version: the crate 54.3%, similarity plus keywords 47.8%, whole messages 42.9%. No setting was fitted on them. But we changed the crate after seeing how it did on them, so this is a check and not proof.

**Fading.** The details that the fair test faded after 240,000 unused tokens were too often still needed. Shares found, all with learning:

| How long a detail lasts without use | 120 tokens | Found anything | 50 tokens | Details kept, against no fading |
|---|---|---|---|---|
| For ever | 55.1% | 64.3% | 35.2% | 100% |
| `trace_fade` 320,000 | 55.2% | 64.0% | 35.0% | 99% |
| `trace_fade` 160,000 | 55.0% | 63.7% | 35.1% | 90% |
| `trace_fade` 80,000, as in the fair test | 54.7% | 63.0% | 34.9% | 73% |

We chose 160,000. It costs almost nothing and still forgets. Forgetting didn't make anything better here. It saves space.

## A test on people never scored

Written on 2026-12-29 before anything was scored on these people.

**The people.** WildChat-4.8M, the same later months as in the fair test, and prepared the same way. The fair test took everyone with ten or more sessions. This one takes people with 5 to 9. Nobody has scored them, for any version. As before, people with fewer than 5 needed details don't count.

**How many, counted before scoring:** 4,084 people had five or more sessions by their times, with those of the fair test. After leaving out repeated and pasted text, 1,825 have 5 to 9, with 11,634 sessions.

**What is different about them.** Their histories are shorter, so there is less to learn from and less to forget. The test says little about long histories. For those there is only the exploration.

**The versions** are in [`settings.json`](settings.json). All settings come from the first test's tuning people. The crate is the one of the commit that adds this plan.

**The main measures** are the share of the needed details found at 120 tokens, by person:

1. The crate minus memory that keeps or drops whole messages (`whole-messages`). This is the comparison in our goal.
2. The crate minus similarity plus keywords over the same small details (`similarity-plus-keywords`). This was the strongest rival in the fair test.

**What counts as a gain.** The 95% range stays above 0, worked out by drawing people again 10,000 times. We name both, whatever they show. A range that only just clears 0 is called weak.

**Also reported, but not main:** 50 tokens, messages that found anything needed, the recipe for details and for whole messages, and the crate with each part switched off.

**What the test can't show.** It has no model in it. It counts whether the details a person typed again were found. It doesn't say whether a model answers better with them, or invents fewer details.

Run once with:

```
uv run fair/chats.py WORK 4
uv run fair/people.py WORK FIRST_TEST_WORK wildchat-few 5 9
uv run fair/score_chats.py WORK wildchat-few ENGRAM_REPLAY learning/raw learning/settings.json
```

The programs and texts stay in the work folders, never in the repository.

### Result: a gain on both main measures

Scored once on 2026-12-29 with the program of commit `de97ca5`. 728 of the 1,825 people have 5 or more needed details. Share of the needed details found at 120 tokens:

| Version | Found | The crate finds more by |
|---|---|---|
| **The crate** | **61.4%** | |
| **Whole messages** (main) | 48.4% | **13.0 [11.5, 14.5]** |
| **Similarity plus keywords** (main) | 57.9% | **3.5 [2.4, 4.5]** |
| SurrealDB's recipe | 54.1% | 7.3 [6.1, 8.5] |
| Whole messages with the recipe | 46.8% | 14.6 [13.1, 16.1] |
| The crate as in the fair test | 58.2% | 3.1 [2.2, 4.1] |
| The crate without learning | 59.1% | 2.2 [1.4, 3.1] |
| The crate without recognizing | 60.1% | 1.2 [0.8, 1.7] |
| The crate without links | 61.6% | −0.2 [−0.7, 0.3] |
| The crate without fading | 61.7% | −0.3 [−0.6, −0.1] |

**Most of the lead over whole messages comes from keeping small details.** Similarity plus keywords keeps them too, and already finds 9.5 points more than whole messages. The rest is the crate's own.

**It doesn't find something for more messages.** At 120 tokens the crate finds anything needed for 70.5% of the messages that need something, and similarity plus keywords for 70.4%. The difference is 0.2 [−1.0, 1.4]. There the crate finds more of what a message needs, not more messages. With only 50 tokens it does find something for more messages, 54.8% against 51.9%.

**Fading costs a little** and links add nothing, as on the used chats.

Checksums of the recording (SHA-256):

- `wildchat-few.events`: `201997b4d7091faef920b12935e55048ee93482174b14b7e390248bf56856670`
- `wildchat-few.terms`: `e1b5a7e52ea312453ac6c5cc1485d8cc62eb975175eb7de9085e170dc5918b9d`
- `wildchat-few.vectors`: `67790a1b4707b6f793987243c29535ad909461c608ec6fb1bddbd0c723290138`
- `wildchat-few-words0.5.vectors`: `23cd070d55675dead289463ab5fcd02b3f516ad5a5dba13c07901ac88fed5532`

All numbers, also at 50 tokens, are in [`raw/wildchat-few.txt`](raw/wildchat-few.txt). The scores for each person are in the two CSV files beside it.
