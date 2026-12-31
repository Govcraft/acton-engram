# Plan: details without their commonest words

Written on 2026-12-31, before any answer. Exploration, on LoCoMo's 3 tuning conversations, which many earlier runs have used. It can choose a design and prove nothing.

- **Question:** does a memory give more right answers for the same tokens if it stores each detail without its commonest words?
- **Where the idea came from:** this project began with it. On single passages, [dropping the commonest words](../2026-12-28-gemma-simple-rules/record.md) kept 98% of the full-text score with 25% of the text gone, and 74% with half of it gone. That was never tried in the memory. Shortening a prompt by dropping words is a known method (Selective Context, LLMLingua). New here is only that a memory that forgets gets the room back.
- **The rule:** a word goes if more than a share of the pieces heard so far had it, 10%, 5% or 2%. It is decided when the piece is stored, from the conversation up to then. Words that turn a sentence around, such as "not", stay. Details are still found by all their words, because the embedding is made before the words go. [`shorter.py`](../2026-12-29-answers/shorter.py) has the details. Example at 5%: "I started a new job at a bakery in Lisbon, and my boss is called Teresa." becomes "started new job at bakery Lisbon, boss called Teresa."
- **Equal terms:** every version that forgets holds half of the tokens of the whole conversation *as it was said*. So shorter details mean that fewer are forgotten. The limits on what is shown count the shorter words.
- **Versions** ([`versions-tuning.json`](versions-tuning.json)), at 120 and 300 tokens: the crate and whole messages, both half forgotten, each with all words and at 10%, 5% and 2%, and whole messages with nothing forgotten. Whole messages get the same treatment, because they could use the same trick. Also every needed message in full, with all words and at each share: that shows what leaving out words costs when nothing else is missing.
- **Sample and settings:** the same 385 questions, prompt (the model may fill in), answering model and judge as [the fill-in test's tuning part](../2026-12-31-filling-in/tuning.md).
- **Measures:** share of right answers, and share with the main point kept, over the questions that have an answer. Main comparison for each share: the crate against itself with all words, as the mean of both limits, with `compare.R`. Next: the crate against whole messages at the same share.
- **What happens next:** the share with the most right answers over both limits goes on to a proof on unused conversations, if it is ahead of all words there. With 3 conversations no test can be significant (the lowest possible p is 0.25), so the choice is by the scores, and tuning gains have shrunk before. If no share is ahead, the idea is dropped.

## What was seen before this was written

Counted without a model that answers ([`answers.py`](../2026-12-29-answers/answers.py) with a stand-in), on the 383 questions with known evidence. Share of needed pieces shown (for whole messages, of needed messages):

**Corrected on 2026-12-31: the rows for 5% and 2% are void**, for the crate and for whole messages. The versions shared files ([the audit](../2026-12-31-audit/README.md#the-mistake)). The repeat counted them again, on the answers themselves. The first table came from a stand-in for the model, so all its rows differ a little:

| Version, half forgotten | 120 tokens | 300 tokens |
| --- | --- | --- |
| Crate, all words | 31.9% | 40.5% |
| Crate, 10% | 34.1% | 43.3% |
| Crate, 5% | 39.3% | 50.0% |
| Crate, 2% | 47.9% | 61.2% |
| Whole messages, all words | 37.5% | 49.1% |
| Whole messages, 10% | 43.4% | 56.6% |
| Whole messages, 5% | 54.9% | 67.6% |
| Whole messages, 2% | 58.2% | 74.4% |

[`pieces.py`](../2026-12-31-audit/pieces.py) counts them. This is the first table, as it was:

| Version, half forgotten | 120 tokens | 300 tokens |
| --- | --- | --- |
| Crate, all words | 32.5% | 43.9% |
| Crate, 10% | 34.9% | 47.5% |
| Crate, 5% | ~~40.8%~~ | ~~54.6%~~ |
| Crate, 2% | ~~49.0%~~ | ~~64.5%~~ |
| Whole messages, all words | 37.8% | 49.1% |
| Whole messages, 10% | 44.1% | 56.9% |
| Whole messages, 5% | ~~47.0%~~ | ~~58.5%~~ |
| Whole messages, 2% | ~~49.2%~~ | ~~59.6%~~ |

The needed messages in full cost 82 tokens on average with all words, and 71, 60 and 51 at the three shares. So there is more to show, and each detail says a little less. Which of the two weighs more is what the answers have to tell.

We looked at links between memories first, which a background pass could write. With perfect links, taken from the answer key, the crate showed 42.9% of the needed pieces at 300 tokens instead of 42.3%. For the 92 questions that need more than one message it was 38.7% instead of 31.1%. So on these questions the forgotten half matters more than missing links.

**Corrected on 2026-12-31, while Gemma was answering:** this said 224 questions at first, which is the number in part 1 of the fill-in test. Its real memories are asked 385.
