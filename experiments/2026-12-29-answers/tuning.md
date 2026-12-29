# Choosing the settings, on the three tuning conversations

These 497 questions choose the settings, so nothing here is proof. Each step says what it changed for the next one.

## First run, 2026-12-29, at commit `1032d4c`

Gemma 4 26B-A4B answered, and Qwen4 35B-A3B judged each answer right or wrong. 385 questions have an answer and 112 don't. "Wrong" counts all 497.

| Version | Right, 300 tokens | Wrong | Right, 120 tokens | Wrong |
|---|---|---|---|---|
| The crate | 55.1% | 19.7% | 38.4% | 19.7% |
| The crate without learning | 55.1% | 20.1% | 38.4% | 19.9% |
| The crate without links | 46.2% | 20.3% | 31.4% | 18.1% |
| Whole messages | 51.4% | 17.1% | 31.9% | 14.7% |
| Pieces | 46.0% | 18.9% | 31.9% | 17.1% |
| Pieces, favouring short ones (`thrift=0.5`) | 44.7% | 19.1% | 29.6% | 16.5% |
| The evidence | 50.9% | 20.1% | | |

The crate minus whole messages:

| Tokens | Right | Wrong |
|---|---|---|
| 300 | +3.6 [−1.0, 8.8] | +2.6 [−2.2, 7.2] |
| 120 | +6.5 [2.0, 11.4] | **+5.0 [0.7, 9.4]** |

**The crate gave more right answers and also more wrong ones.** Pieces alone don't help. The links between the pieces of a message do, by about 9 points at 300 tokens. Learning does nothing here, as expected from questions in no real order.

**The evidence scored lower than the crate, which can't be right for the best possible memory.** The model often answered "last week" as the memory says it, and gave no date. The judge doesn't see the memory's dates and called about half of those right. 61 of the evidence version's 90 questions about dates got such an answer.

Claude read 100 judgements and disagreed with 8, four in each direction. The four called right by mistake were all answers such as "last month".

**Changed for the second run, before its answers:**

- The model is told to turn such words into dates, using the dates it is shown.
- The judge can also say **incomplete**: nothing in the answer is false, but part is missing. Until now that counted as wrong, and leaving something out isn't inventing. An answer of "last week" is incomplete too.
- Stronger links are tried, and a gist that is the whole message, so that a message can also wake its pieces as a whole.
- "Pieces, favouring short ones" is dropped. The crate without learning, or without links, comes back in the test.

**How the crate's version is chosen:** the highest share of right answers minus wrong ones, both over all 497 questions, at 300 tokens. If two are within a point, the one that is better at 120 tokens.
