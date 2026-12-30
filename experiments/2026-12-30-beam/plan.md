# Does forgetting piece by piece keep more correct answers?

**Final, 2026-12-30, before any question of BEAM was answered.** The [second forgetting run](../2026-12-30-forgetting/result.md#result-of-the-second-run) chose the rule for what goes first.

## Question

Our goal: more correct answers for the same number of tokens than memory that keeps or drops whole facts, without inventing more details. On the tuning conversations, [forgetting pieces kept more answers](../2026-12-30-forgetting/result.md) than forgetting whole messages. Tuning has promised too much before. So this test repeats it, once, on conversations that we have never used.

## Data

[BEAM](https://huggingface.co/datasets/Mohammadta/BEAM), by Tavakoli and others, CC BY-SA 4.0, at revision `3205395e`. Long conversations between a person and an assistant, written by models. We have looked at its structure and counted its messages, and no version has been scored on it.

- **86 of its 90 conversations.** In the other four, the messages' numbers repeat, so the marks don't say which message a question needs.
- **572 questions about facts** of four kinds: facts that were told, facts that changed, reasoning over several sessions, and times. Questions that need what the assistant said are left out, because only the person's words are stored. So are the kinds that ask for a summary, an order or a style, or that have two conflicting answers.
- **172 questions whose answer nobody ever said.** Every reply but "the memory doesn't say" is an invention there.
- A message has 27 words in the median and 71 at the ninth decile. So whole messages fit the budget, which many didn't in LongMemEval.

## Versions

Whole messages, plain search over pieces, and the crate. Each with everything kept, and with half of the tokens kept, at 300 and at 120 tokens. Also the evidence, and nothing. All settings come from LoCoMo's tuning conversations, and none is chosen here.

What has the most common words goes first, counted in the conversation itself, by the same rule for every version. The scripts, prompts, models and shorter dates are those of the runs before.

## Main measure

**With half of the tokens kept, at 300 tokens, the crate minus whole messages:**

1. The share of right answers, on questions that have an answer.
2. The share of wrong answers, on all questions.

**It counts as a gain** if the 95% range for right answers stays above 0. **It counts as inventing more** if the range for wrong answers stays above 0. If that range contains 0, we give it and say how much more inventing it still allows. The ranges come from drawing conversations again, and then questions within them.

**Added on 2026-12-30, still before any question of BEAM was answered:** `crate-itself-keep50`. The crate can now [forget by itself](../2026-12-30-forgetting/result.md#the-crate-does-it-itself), so this version doesn't get a memory that a script has already cut. It has room for half of all tokens, sets viscosity from the words of the conversation so far, and forgets after every message. The main measure stays as it was.

**Second measures**, reported with their ranges and called second:

- The same at 120 tokens.
- The same with nothing forgotten, which repeats [the last test](../2026-12-29-answers/result.md).
- The crate minus plain pieces, with as much forgotten. It shows what the crate adds to storing small pieces. On the tuning conversations, it added nothing at 300 tokens and gave 3.2 points more wrong answers [0.4, 6.5].
- The crate that forgets by itself minus whole messages, with as much forgotten. The whole messages keep the advantage of a choice made at the end, with every word counted.
- The crate with half kept minus whole messages with everything kept. We saw that comparison only after the scores last time.

Everything is reported whatever it shows. We check 100 judgements by hand, without knowing the versions.

## Limits known now

- Models wrote the conversations. Real people repeat themselves and ramble more, and we can't tell which way that moves the result.
- In all versions but `crate-itself-keep50`, what goes is chosen once, at the end. In an agent, forgetting happens while the conversation goes on, and use protects what it needs. Here all questions come after the conversation, so no version shows that protection.
- The answers are longer than LoCoMo's, so more of ours will be incomplete.
- The crate learns between the questions of a conversation, as on LoCoMo. Their order isn't a real person's, so that says little about learning.
- One answering model and one judge.
