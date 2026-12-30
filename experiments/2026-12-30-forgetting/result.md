# Result: forgetting pieces keeps more answers than forgetting whole messages

**This is exploration on LoCoMo's three tuning conversations, and proves nothing yet.** Run on 2026-12-30 by [the plan](plan.md), at commits `c72603b` and, for the crate, `66427fa`. What had the most common words went first.

**With as much forgotten, the crate gave 10.6 to 11.7 points more right answers than whole messages**, in all four comparisons. More wrong answers weren't shown, but the ranges still allow up to 6 points more.

| Kept | Tokens shown | Whole messages, right | Pieces | The crate | The crate minus whole messages: right | wrong |
|---|---|---|---|---|---|---|
| 50% | 300 | 40.5% | 49.1% | **51.4%** | +10.9 [3.1, 19.7] | −0.2 [−5.4, 4.1] |
| 50% | 120 | 31.9% | 39.2% | **43.6%** | +11.7 [3.7, 20.0] | −0.4 [−3.6, 2.7] |
| 25% | 300 | 25.7% | 34.3% | **36.4%** | +10.6 [4.8, 20.4] | +2.0 [−2.5, 6.0] |
| 25% | 120 | 21.0% | 28.1% | **32.7%** | +11.7 [5.5, 18.9] | +0.6 [−2.6, 3.6] |

- **With half of it forgotten, the crate did about as well as whole messages with nothing forgotten:** 51.4% against 48.6% at 300 tokens, and 43.6% against 35.3% at 120. The second numbers are from [the run before](../2026-12-30-finishing/result.md), on the same questions. We chose this comparison after seeing the scores, and it has no range.
- **Forgetting does cost answers.** With nothing forgotten, the crate had 55.8% at 300 tokens and 45.7% at 120.
- **Plain search over the same pieces** gains 7.0 to 8.6 points. At 300 tokens with half kept, the crate isn't better than that: right minus wrong is 240 against 242 of 497 questions.

**How exact this is:** the version that shows the evidence had the same input as in the run before. Still, 33 of its 497 answers differed, and its right minus wrong moved by 1.4 points. So a difference of a point or so means little. That includes the choice of 0.75 in the run before.

The judge gave a clear verdict on all 1,135 different answers. Claude read 50 without knowing the versions and disagreed with 8, more than before: the judge was too strict in 5 and too kind in 3. The models are those of [the last test](../2026-12-29-answers/result.md). Scores for every question are in `raw/forgetting-tuning.csv`, SHA-256 `dd85f01ec4f6551d7d5e2c40c8915a1c659c081233eff69bf1f376b1d686828c`, which isn't in the repository yet.

## What was unfair about the rule

How common a word is came from the same three conversations. That suits LoCoMo, and no other data. Counted without a model, as in the plan, with half of the tokens kept:

| How common words are, from | Whole messages | Pieces |
|---|---|---|
| All three conversations, as run | 66.6% | 78.9% |
| The other two conversations | 63.2% | 76.3% |
| The conversation itself | 68.9% | 76.6% |

An agent has its own conversation at hand and no other, so the last one is what a memory could really use. The advantage of pieces is smaller with it: 7.7 points and not 12.3.

## Second run, planned before its answers

[`versions-2.json`](versions-2.json), with half of the tokens kept, on the same questions:

1. Whole messages, pieces and the crate, with word counts **from the conversation itself**. If the crate still gives more right answers than whole messages, this is the rule for the test on unused conversations. If it doesn't, we need another rule first.
2. Whole messages and the crate with what goes chosen **by chance**. It shows whether it matters what goes, or only how small the pieces are.

## Result of the second run

Run on 2026-12-30 at commit `827c4a2`. Half of the tokens kept, 497 questions.

| What goes first | Version | Right, 300 tokens | Wrong | Right, 120 tokens | Wrong |
|---|---|---|---|---|---|
| The commonest words, by the conversation itself | Whole messages | 40.3% | 10.7% | 30.9% | 10.1% |
| | Pieces | 49.9% | 8.9% | 39.0% | 10.7% |
| | **The crate** | 49.6% | 12.1% | 42.9% | 10.7% |
| Chance | Whole messages | 27.8% | 9.7% | 21.6% | 9.5% |
| | The crate | 26.5% | 10.9% | 21.8% | 8.2% |

1. **The crate still gives more right answers than whole messages:** +9.4 points [2.5, 14.7] at 300 tokens and +11.9 [6.1, 18.9] at 120. So this is the rule for the test on unused conversations. Wrong answers were +1.4 [−2.8, 5.7] and +0.6 [−2.8, 4.2].
2. **It matters what goes.** With the commonest words first, the crate gave 23.1 [11.5, 31.8] and 21.0 [15.6, 26.5] points more right answers than by chance. By chance, it was no better than whole messages: −1.3 [−7.2, 7.0] and +0.3 [−5.9, 8.6].

So forgetting piece by piece helps because a memory can then choose better what to keep.

**A warning about the crate:** plain search over the same pieces gave as many right answers at 300 tokens (−0.3 [−4.8, 3.5]), and the crate gave 3.2 points more wrong ones [0.4, 6.5]. That is one of several comparisons we looked at, so it may be chance. The first run pointed the same way, with +1.8 [−1.0, 5.0]. The test on unused conversations compares them too.

Every one of the 1,110 different answers got a clear verdict. Claude read 50 without knowing the versions and disagreed with 3. Scores for every question are in `raw/forgetting-tuning-2.csv`, SHA-256 `f44542e480c1d968850dbf57e159ed4463fc5e5dfad2474ade8730df51d62fdd`, which isn't in the repository yet.

## How a memory can use this rule

The crate can now make room (`Memory::make_room`): the detail that would become too faint first goes first. That depends on age as well as on viscosity, and the tests above left age out. So we counted, without a model, how often the words of an answer survive when half of the tokens go, with `viscosity = (rarity ÷ mean rarity)^power`. This is exploration on the same three conversations. A life of 1 means that a detail of average rarity lasts as long as the whole conversation. [`ageing.py`](ageing.py) makes the table.

| Life | 0.5 | 1 | 2 | 4 | 16 |
|---|---|---|---|---|---|
| Power 1 | 51.8% | 55.9% | 65.6% | 71.9% | 76.9% |
| Power 2 | 55.2% | 64.2% | 71.9% | 76.6% | 76.3% |
| Power 4 | 65.9% | 72.2% | 76.6% | 76.9% | 76.3% |

By rarity alone, it is 76.6%. So age must count for little: either details fade slowly compared with the length of what is remembered, or viscosity rises steeply with rarity. With a short life, the memory mostly drops what is oldest, and most of the advantage is lost.

LoCoMo asks about all parts of a conversation alike. Where people mostly ask about recent things, age may deserve more weight. This count can't show that.

## Forgetting during the conversation

Everything above forgot once, after the conversation, and knew by then how rare each word was. A real memory has to choose while the conversation goes on. [`during.py`](during.py) imitates that without a model, on the same three conversations (exploration again). The memory has room for a share of all tokens. After each message, the piece or message with the most common words goes until the rest fits. This is how often the words of an answer survive:

| Room | Kept as | Rarity from the finished conversation | Counted again whenever something goes | Counted once, when stored | Counted once, and divided by the mean so far |
|---|---|---|---|---|---|
| 50% | Whole messages | 68.9% | 68.9% | 59.5% | 67.6% |
| 50% | Pieces | 76.6% | 76.6% | 70.9% | 78.9% |
| 25% | Whole messages | 43.5% | 42.8% | 36.5% | 41.1% |
| 25% | Pieces | 50.5% | 50.5% | 46.8% | 48.2% |

- **Choosing during the conversation costs nothing** if rarity is counted again each time.
- **Counting it once costs 4 to 9 points**, because every word looks less rare while little has been said, so what is old goes too early. Dividing by the mean so far repairs most of that. A viscosity is set once, so this is the way to set it.
- **Pieces stay ahead of whole messages** in every column, by 7 to 11 points.

`Memory::make_room` also looks at age. With `viscosity = (rarity ÷ mean so far)²`, it depends on how long an unused detail of average rarity lasts, here in tokens of conversation as a multiple of the room:

| Room | Kept as | 1 | 2 | 4 | 8 | 16 | 64 |
|---|---|---|---|---|---|---|---|
| 50% | Whole messages | 48.8% | 53.2% | 64.5% | 66.9% | 67.9% | 67.9% |
| 50% | Pieces | 55.9% | 63.9% | 75.3% | 78.9% | 78.3% | 79.3% |
| 25% | Whole messages | 29.1% | 31.1% | 31.1% | 35.5% | 40.8% | 40.8% |
| 25% | Pieces | 30.4% | 34.4% | 42.1% | 44.1% | 46.2% | 48.2% |

So a memory with a size should fade slowly, over 8 to 16 times its room or more, and let the size decide. Nobody used a detail in between, which would make it last longer.

## The crate does it itself

`engram-replay` can now give the crate a size (`room`), and a recording can give each detail a viscosity. So the crate forgets during the conversation, with no script choosing for it. This is again without a model.

- **It keeps what the count predicted:** with viscosity as above, 79.3% of answers survive with room for 50% and 48.2% with room for 25%. The imitation gave 79.3% and 48.2%.
- **It finds as much as before.** For 495 questions, this is the share of needed messages of which it showed at least a piece, with the 1,024-number embeddings of the runs above:

| Kept | Tokens shown | Whole messages | Pieces | The crate, cut at the end | The crate, forgetting by itself |
|---|---|---|---|---|---|
| 50% | 300 | 52.8% | 70.5% | 74.1% | 74.9% |
| 50% | 120 | 40.1% | 57.9% | 61.5% | 61.0% |
| 25% | 300 | 37.2% | 55.9% | 68.2% | 65.8% |
| 25% | 120 | 28.4% | 46.9% | 57.0% | 56.0% |

A piece isn't the whole message, so this favors small pieces and says nothing about right answers.

**Third run, planned before its answers:** [`versions-3.json`](versions-3.json), half of the tokens kept, on the same questions. It asks one thing: does the crate that forgets by itself still give more right answers than whole messages, and about as many as the crate that was cut at the end? Two runs with the same input differ by a point or two, so we call it worse only if the range against the cut crate stays below 0. It fades over 640,000 tokens, so its size decides what goes, and age hardly does.

## Result of the third run

Run on 2026-12-30 at commit `22f4f8a`. Half of the tokens kept, 497 questions, 385 of them with an answer. **The crate that forgets by itself does about as well as the one that was cut at the end, and still gives more right answers than whole messages.**

| Version | Right, 300 tokens | Wrong | Right, 120 tokens | Wrong |
|---|---|---|---|---|
| Whole messages | 40.0% | 11.5% | 29.9% | 11.1% |
| Pieces | 49.1% | 9.5% | 38.4% | 9.9% |
| The crate, cut at the end | 51.4% | 11.9% | 42.9% | 10.3% |
| **The crate, forgetting by itself** | 51.2% | 10.9% | 41.8% | 11.9% |

| The crate that forgets by itself, minus | Right, 300 tokens | Wrong | Right, 120 tokens | Wrong |
|---|---|---|---|---|
| Whole messages | +11.2 [6.1, 16.2] | −0.6 [−5.4, 3.1] | +11.9 [3.6, 20.2] | +0.8 [−2.6, 4.2] |
| The crate, cut at the end | −0.3 [−3.9, 4.1] | −1.0 [−5.2, 2.6] | −1.0 [−5.4, 3.1] | +1.6 [−1.2, 3.9] |
| Pieces | +2.1 [−2.1, 6.7] | +1.4 [−2.2, 4.4] | +3.4 [−1.1, 8.3] | +2.0 [−2.5, 5.8] |

- **Most of the gain comes from storing small pieces.** The lead over plain search on the same pieces isn't clear at either budget.
- **The warning about wrong answers is weaker.** The crate that was cut at the end gave +2.4 points [−0.5, 5.7] more of them than pieces at 300 tokens, after +3.2 [0.4, 6.5] in the second run and +1.8 [−1.0, 5.0] in the first. It points the same way each time, on the same questions.
- **Runs differ.** For seven versions that ran before, 25 to 52 of 497 answers changed, and 4 to 20 verdicts. The crate learns from each answer, so it then showed something else for 107 questions at 300 tokens. With the saved answers of either run, the old and the new program reproduce that run's files exactly.

Every one of the 957 different answers got a clear verdict. Claude read 50 without knowing the versions and disagreed with 3: the judge was too strict in 2 and too kind in 1. Scores for every question are in `raw/forgetting-tuning-3.csv`, SHA-256 `db24f7dbffcf8a37cdfe0fa2dd5150e2997a2a7a2eeb44b3cbdbcd5fd87d9276`, which isn't in the repository yet.
