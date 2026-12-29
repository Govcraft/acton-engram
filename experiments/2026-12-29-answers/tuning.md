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

## Second run, 2026-12-29, at commit `7d039ab`

The same models. 100 judgements read by Claude, 11 disagreements: 7 where the judge was too kind and 4 where it was too strict.

"Right" and "wrong" are shares of all 497 questions here:

| Version | Right, 300 tokens | Wrong | Right − wrong | Right, 120 tokens | Wrong | Right − wrong |
|---|---|---|---|---|---|---|
| Message gist, link 1 | 62.6% | 12.9% | 49.7 | 52.7% | 11.1% | 41.6 |
| **Message gist, link 0.5** | 61.4% | 12.3% | 49.1 | 53.3% | 9.9% | 43.5 |
| Link 1 | 62.0% | 13.9% | 48.1 | 53.3% | 10.5% | 42.9 |
| Message gist | 60.2% | 12.5% | 47.7 | 53.3% | 10.3% | 43.1 |
| Link 0.5 | 60.8% | 13.5% | 47.3 | 50.7% | 11.3% | 39.4 |
| Whole messages | 58.1% | 12.1% | 46.1 | 44.7% | 8.9% | 35.8 |
| The crate as in the first run | 59.8% | 14.7% | 45.1 | 51.1% | 11.5% | 39.6 |
| Pieces | 55.1% | 12.7% | 42.5 | 47.5% | 9.7% | 37.8 |
| The evidence | 66.6% | 6.4% | 60.2 | | | |

**Chosen by the rule above: the gist is the whole message, and links have strength 0.5.** The version with link 1 is 0.6 points better at 300 tokens, which is within a point, and 1.9 worse at 120.

On the questions with an answer, the chosen version minus whole messages:

| Tokens | Right | Wrong, of all questions |
|---|---|---|
| 300 | +4.7 [−0.8, 10.1] | +0.2 [−3.2, 3.2] |
| 120 | +10.9 [4.4, 17.9] | +1.0 [−3.0, 5.1] |

It is the best of six on these questions, so we expect less in the test.

**Inventing went down by about as much in every version**, mostly because incomplete answers count apart now.

**Still wrong with dates:** the model sometimes gives an exact day where the memory only says "last year", and sometimes counts wrongly. The judge accepted most of those. It happens about equally often in every version. For the test:

- The model is told never to be more exact than the memory.
- The judge is told that a date outside the time that the correct answer gives is wrong. An exact day inside it still counts as right, because the memory may have had it. The judge can't see that, so some invented days will be missed, in every version.
- An answer may have 200 tokens and not 80, because a few long lists were cut off.

These change every version alike. A short run on the tuning conversations checks that the new words work. It changes no version and no setting.
