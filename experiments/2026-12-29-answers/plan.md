# Does a model answer better with it, and invent less?

**Draft, written on 2026-12-29 before any answer.** The settings and the size of the pieces are chosen on the tuning conversations. This file then says which, and is committed again before a test question is asked.

## Question

[The last test](../2026-12-29-second-shape/learning/README.md) counted details that were found. Our goal is about answers: more correct answers for the same number of tokens than memory that keeps or drops whole facts, without inventing more details. This test puts a model behind the memory.

## Data

LoCoMo: 10 long conversations with 1,986 questions. In 446 of them the question assumes something that nobody said, so the right answer is that the memory doesn't say. Those show inventions.

- Conversations 1 to 3 are for tuning, and 4 to 10 for the test, as before.
- **Not unused data.** We have scored what memories *find* on all ten, and chose settings on them. No model has answered from them. If the result is good, it needs repeating on conversations we have never used.
- Its licence forbids commercial use, so neither its text nor anything written from it goes into the repository.

## What is stored

Every version stores the same messages, and each shown message pays for its speaker and date.

- **Whole messages** keep each message as one text.
- **Pieces** split a message at the ends of sentences and clauses. A piece never cuts a name, date, amount or dose. For the crate, a message is an engram and its pieces are the details.

## Versions

| Version | What it answers |
|---|---|
| Nothing remembered | What the model gets right by guessing |
| **Whole messages**, by similarity plus keywords | The comparison in our goal |
| Pieces, by similarity plus keywords | What small pieces alone are worth |
| **The crate** | What we built |
| The crate without learning | What learning is worth here |
| The messages marked as evidence, whole | The best that any memory could do |

Questions are asked in LoCoMo's order, and the crate learns between them. **A piece counts as used only if the answer contains a word from it that the question doesn't.** That uses no correct answer, so an agent could do the same. LoCoMo's order isn't a real person's, so little learning is expected.

## Answers

- The model is Gemma 4 26B-A4B on llama-server, without sampling. The file's checksum and the server's version are recorded.
- It is told to answer from the memory alone, and to reply with one fixed sentence if the memory doesn't say.
- 300 tokens of memory is the main budget, and 120 the second.

Every answer is **right**, **wrong** or **doesn't know**. The fixed sentence is found by comparing text. A second model, from another maker, judges the rest. It sees the question, the correct answer and the answer, and not which version it came from. We check 100 of its judgements by hand and report how often we disagree. LoCoMo's own word score is reported beside it, because it needs no judge.

## Main measures

At 300 tokens, the crate minus whole messages:

1. The share of right answers, on questions that have an answer.
2. The share of wrong answers, on all questions. A wrong answer is an invention. On questions without an answer, every reply but the fixed sentence is wrong.

The 95% ranges come from drawing conversations again, and then questions within them.

**It counts as a gain** if the range for right answers stays above 0. **It counts as inventing more** if the range for wrong answers stays above 0. If that range contains 0, we give it and say how much more inventing it still allows. We don't call it "no more".

Both are reported whatever they show, with every version and both budgets.

## Limits known now

- With seven test conversations the ranges will be wide.
- Nothing here has long gaps or changes of mind, so it says little about fading.
- One answering model.
