# Result

## LoCoMo: no gain at 300 tokens

Run once on 2026-12-29 at commit `deffea6`, with the versions, settings and prompts [planned](plan.md) before any test question. Conversations 4 to 10: 1,489 questions, of which 334 have no answer.

**Main measures, the crate minus whole messages, at 300 tokens:**

1. Right answers: **+0.7 points [−2.8, 4.0]**. By the plan's rule this isn't a gain.
2. Wrong answers: **+0.9 points [−1.0, 2.9]**. More inventing isn't shown. The range still allows up to 2.9 points more.

| Version | Right, 300 tokens | Incomplete | Wrong | Right, 120 tokens | Incomplete | Wrong |
|---|---|---|---|---|---|---|
| **The crate** | 44.4% | 11.6% | 11.1% | 32.4% | 9.4% | 8.9% |
| **Whole messages** | 43.7% | 11.0% | 10.2% | 23.8% | 7.9% | 7.5% |
| Pieces | 37.7% | 11.0% | 10.1% | 26.7% | 7.4% | 7.7% |
| The crate without learning | 43.9% | 11.3% | 10.7% | 32.3% | 9.5% | 8.5% |
| The crate without links | 37.8% | 11.1% | 10.9% | 28.2% | 7.4% | 8.5% |
| The evidence | 54.5% | 13.6% | 6.7% | | | |
| Nothing remembered | 0.0% | 0.0% | 0.0% | | | |

Right and incomplete are shares of the questions that have an answer. Wrong is the share of all questions.

**At 120 tokens the crate does give more right answers: +8.6 points [5.0, 12.2]**, and more in each of the seven conversations. Wrong answers there are +1.5 [−0.8, 3.9]. This was the second budget and not a main measure, so it doesn't change the verdict. It is a clear lead for the next test.

**What each part is worth, in right answers at 300 tokens:**

- **Small pieces alone do worse than whole messages**, by 6.1 points [2.0, 10.4].
- **The links between a message's pieces make up for it.** Without them the crate is 5.9 points behind whole messages [2.2, 9.7]. With them it is level.
- **Learning from use adds nothing here** (44.4% against 43.9%). LoCoMo's questions don't come in a real person's order, so this says little about learning in real use.

**On questions without an answer** the crate replies anyway for 15.3%, and whole messages for 11.7%, at 300 tokens. We planned no range for this difference.

**The tuning conversations promised more than the test held.** There the same version led by 4.7 points at 300 tokens, and by 7.3 in the short check with the final prompts.

[Why the gain disappears at 300 tokens](why.md) is explored separately.

### How it ran

- **Answers:** Gemma 4 26B-A4B (`gemma-4-26B-A4B-it-UD-Q4_K_M.gguf`, SHA-256 `f2c28b3dc4776931ac6f879e11f203dec637ea0f14267a86ec8f6165f63f293f`) on llama-server 1.1.1-dev, whose commit is unknown, with thinking off. The server also had a writing adapter loaded at strength 0, and a chat template of its own (`f569559d8868b12e484924833f021d644f0c26445d759437df62a5b9b174d3a2`).
- **Judge:** Qwen4 35B-A3B (`Qwen4-35B-A3B-UD-Q4_K_M`, in two files, `d37d19099ff3c2eebc58c0bea9e0919fb4a1a4697d61e6081660762489b5f433` and `419b93856e79a6f2338160d98d3b6b75042c57786af92c3010405b7b808dc4b4`), on the processor, with thinking off. It judged 2,486 different answers, and none was without a clear verdict.
- **Check by hand:** Claude read 100 judgements without knowing the versions and disagreed with 12. The judge was too strict in 10 and too kind in 2. Seven of the 12 were borderline.
- **One interruption:** the judge stopped for about 38 minutes, after all answers were complete. The 45 judgements it had saved were kept, and nothing was judged twice.
- **Scores for every question:** `raw/test.csv`, SHA-256 `c8f0529c751ffd8ffc57a83f94453caefd27c188f3ed150123c7c990a7a7e122`. It isn't in the repository yet.

## LongMemEval

Not finished yet.
