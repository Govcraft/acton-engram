# Result: the live loop does as well as our scripts did, as far as this test can tell

Run once in the night of 2026-12-30 to 31 (local time) by [the plan](plan.md), at commit `f307319`: 414 questions of LongMemEval, each with a history of its own, of which 30 have no answer. At most 300 tokens of memory were shown. All 414 were answered at the first try.

**No loss was found in the loop.** It gave 57.3% right answers, and so did the crate in our scripts: **+0.0 points [−3.1, 3.1]**. A loss of up to about 3 points is still possible, so this doesn't show that the two are equal.

**The gain over whole messages holds in a live loop.** Whole messages gave 45.3%, so the loop is **+12.0 points [7.3, 16.7]** ahead.

**This is no new proof that the memory helps.** The questions had been used in [the test on 2026-12-29](../2026-12-29-answers/result.md), and the crate's settings were chosen after it. What is new is that the code an agent would use gets there too, with real events, a memory on disk, and messages arriving one at a time.

## Scores

Right and incomplete are shares of the 384 questions with an answer, and wrong is a share of all 414.

| At 300 tokens | Right | Incomplete | Wrong | Tokens shown |
|---|---|---|---|---|
| **The loop on Emergent** | **57.3%** | 0.8% | 9.7% | 289 |
| The crate in the scripts | 57.3% | 1.3% | 9.9% | 290 |
| Whole messages, scripts | 45.3% | 1.6% | 13.5% | 288 |
| Pieces, scripts | 56.0% | 0.8% | 8.0% | 288 |

| The loop minus | Right | Wrong |
|---|---|---|
| The crate in the scripts | +0.0 [−3.1, 3.1] | −0.2 [−2.7, 2.2] |
| Whole messages | **+12.0 [7.3, 16.7]** | −3.9 [−7.5, −0.2] |
| Pieces (decides nothing, by the plan) | +1.3 [−2.6, 5.2] | +1.7 [−0.7, 4.3] |

- **Equal shares, but not the same answers.** 301 of the 414 answers are word for word those of the scripts. The loop was right on 18 questions where the scripts weren't, and the other way around on 18. The plan lists what differs between them.
- **Most of the gain comes from storing small pieces**, as before. Plain search over the same pieces is level with the loop.
- **Fewer wrong answers than whole messages is a borderline finding.** In the first round of judging, below, that range touched 0.
- **Questions without an answer:** the loop made one up for 2 of 30, and the others for 1 each. That is too few to compare.

## How well the judges agree

Claude Sonnet 5.6 judged 522 different answers without knowing their version. On 100 of them, Cohen's kappa over right, incomplete and wrong was 0.97 when Sonnet read them again, and 0.95 with Claude Opus 5.6.

**The answers were judged twice, and the second round counts.** The first ran on another version of Claude Code (2.1.354) than the earlier tests (2.1.334). That was noticed before any score was seen, and the same batches were judged again with 2.1.334. The rounds differ in 5 of the 522 verdicts. The first gives the same two conclusions: −0.3 [−3.4, 2.9] against the scripts and +11.5 [7.0, 16.1] against whole messages. Its kappas were 0.80 with itself and 0.95 with Opus.

Sonnet is a little kinder than Qwen, which judged the earlier answers on 2026-12-29. It called 12 more of those 1,152 right and none fewer.

## What ran

| | |
|---|---|
| Loop | Emergent 0.18.0 with its primitives, and `engram-memory` built at `f307319` (SHA-256 `b08b17c2f04616f2b70d83db0ed9901b5ff1b25542e51ef69c140bdb53909c3e`) |
| Answers | Gemma 4 26B-A4B, Q4_K_M (SHA-256 `f2c28b3dc4776931ac6f879e11f203dec637ea0f14267a86ec8f6165f63f293f`), the same running server as on 2026-12-29: llama-server 1.1.1-dev (commit unknown), `-np 6 --kv-unified --reasoning off`, a writing adapter at strength 0, temperature 0 |
| Embeddings | Harrier 0.6B, Q8_0, on the same llama-server version: `--embedding --pooling last -c 8192 -b 4096 -ub 4096 -np 4 --kv-unified -ngl 99` |
| Verdicts | `claude-sonnet-5-6` and `claude-opus-5-6` through Claude Code 2.1.334 |
| Computer | NVIDIA RTX PRO 5000 Blackwell laptop GPU with 24 GB, driver 615.78.08, Linux 7.2.15 |
| Time | 49 minutes for all 414, with six at once. A history has about 244 messages |
| Data | `longmemeval_s_cleaned.json` at revision `98d7416c`, SHA-256 `d6f21ea9d60a0d56f34a05b609c79c88a451d2ae03597821ea3d5a9678c3a442` |

The options of the embedding server matter: with a context of 2,048 tokens, several long messages at once made it fail, and other batch sizes can change slightly which detail comes back.

```bash
EMBEDDINGS=http://127.0.0.1:18899 MODEL=http://127.0.0.1:18892 \
  uv run run.py longmemeval_s_cleaned.json <work folder> <engram-memory> 6
```

[`score.py`](score.py) says how to judge and score. The verdicts for every question are in [`raw/longmemeval.csv`](raw/longmemeval.csv), SHA-256 `730a8b3e19e1a8806667d8c1d007f7a3f3ad2b18e30fac39abee1de7a3f9d0d4`, without any text. This repeats the scores from it, without a model:

```bash
uv run ../2026-12-29-answers/rescore.py raw/longmemeval.csv loop-300 crate-300 loop-300 whole-messages-300
```

**Changes of plan:** none, except the second round of judging. Six questions ran first, to see how long all would take. Their answers count.

## Limits

- Used questions, one data set, one answering model, one run.
- Only the person's messages were told. A real agent also hears its own answers.
- One question for each memory, and room for everything, so neither learning from use nor forgetting took part.
- Claude wrote the crate, the loop and the scripts, and other Claude models judged. No person has checked the verdicts.
