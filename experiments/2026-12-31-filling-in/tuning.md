# Tuning part: does it work, and what does it hint at?

**2026-12-31.** Three conversations, second prompt, judged by Sonnet 5.6. The numbers of every answer will be in `raw/` together with those of the test part. With three conversations, no permutation test is possible, so everything here is a hint.

## Can filled-in answers be noticed?

| Sign | Detail kept, against its words lost | Against its piece lost |
|---|---|---|
| Least likely word | AUC 0.70 [0.57, 0.73] | 0.65 [0.54, 0.70] |
| Share of the answer's words that are in the memory | 0.83 [0.79, 0.84] | 0.72 [0.68, 0.74] |

- For the same question, the model is surer with the detail in 74.9% of cases [61.0, 78.2]. Chance is 50%.
- **It is often sure of what it made up.** Among 116 answers that weren't right and had a word that isn't in the memory, 27% had no word below a probability of 0.95. Two wrong names had 0.99 and 1.00.
- Its probability doesn't tell right guesses from wrong ones: 0.53 [0.47, 0.56].
- In real memories it is the other way around: there the probability tells right answers from the others (0.64 to 0.67), and the share of words in the memory hardly does (0.52 to 0.59).

## Is the main point kept?

385 questions, 300 tokens, half forgotten unless the name says otherwise:

| Memory | Right | Main point kept |
|---|---|---|
| Crate that forgets by itself | 56.4% | 75.8% |
| Plain pieces | 54.5% | 72.5% |
| Whole messages | 44.4% | 62.1% |
| Whole messages, nothing forgotten | 51.9% | 71.2% |
| All the evidence | 66.2% | 88.1% |
| No memory at all | 3.1% | 13.5% |

The crate minus whole messages with as much forgotten: +13.8 points [8.0, 19.5] for the main point. The last tuning gains shrank to about half on other conversations.

## How well do the judges agree?

Kappa over five verdicts, on 250 answers: Sonnet with itself 0.85 [0.80, 0.90], Sonnet with Opus 0.83 [0.77, 0.88]. Most differences are between right and incomplete. Where a verdict changes, it changes for all versions that gave that answer.

## What this changed before the test part

- "I do not have enough information" counts as refusing now. 195 of the 385 answers without any memory said so. The table's right answers and main points aren't affected.
- The limit for the probability was the one with the best sum of both shares, 0.998. It doubted half of what was remembered, so nobody could use it. Now there are three limits, set by how many remembered answers they doubt here.
- The two signs are also tried together.
- Qwen judges 250 answers, not 1,000. It needs about an hour for those.
