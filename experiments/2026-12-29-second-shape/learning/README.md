# Learning from use

After [the fair test](../fair/README.md) found no gain, the owner asked for associations that are weighted like those between neurons. This part builds them from use, without a model. First we explored on chats we had already used. Then comes a test on people nobody has scored, planned below before any of its scores.

## A test on people never scored

Written on 2026-12-29 before anything was scored on these people.

**The people.** WildChat-4.8M, the same later months as in the fair test, and prepared the same way. The fair test took everyone with ten or more sessions. This one takes people with 5 to 9. Nobody has scored them, for any version. As before, people with fewer than 5 needed details don't count.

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
