# Does a model answer better with it, and invent less?

**Final, 2026-12-29, before any test question was asked.** The settings were chosen on the tuning conversations, in two runs that [`tuning.md`](tuning.md) describes. The versions of the test are in [`versions.json`](versions.json).

## Question

[The last test](../2026-12-29-second-shape/learning/README.md) counted details that were found. Our goal is about answers: more correct answers for the same number of tokens than memory that keeps or drops whole facts, without inventing more details. This test puts a model behind the memory.

## Data

LoCoMo: 10 long conversations with 1,986 questions. In 446 of them the question assumes something that nobody said, so the right answer is that the memory doesn't say. Those show inventions.

- Conversations 1 to 3 are for tuning, and 4 to 10 for the test, as before.
- **Not unused data.** We have scored what memories *find* on all ten, and chose settings on them. No model has answered from the seven test conversations. If the result is good, it needs repeating on conversations we have never used.
- Its licence forbids commercial use, so neither its text nor anything written from it goes into the repository.

**LongMemEval-S is the second data set**, added on 2026-12-29 before any answer. It has 414 questions that we can use, each with a history of its own of about 50 sessions. In 30 of them nobody ever said the answer.

- Only what the person said is stored, as in [the fair test](../2026-12-29-second-shape/plan.md#a-fair-test). So the 56 questions about the assistant's words are left out. So are the 30 about preferences, because their answers describe a good reply and aren't facts.
- We have scored once what memories find on it, and chose no settings on it. No model has answered from it here.
- Each history has one question, so nothing can be learned from use. It uses the versions chosen on LoCoMo, unchanged. Only the first 4,000 characters of a long message are embedded, for every version.

## What is stored

Every version stores the same messages, and each shown message pays for its speaker and date.

- **Whole messages** keep each message as one text.
- **Pieces** split a message at the ends of sentences and clauses. A piece never cuts a name, date, amount or dose. Text without any such place in 40 words, which is mostly pasted, is cut there. For the crate, a message is an engram, its pieces are the details, and its gist is the embedding of the whole message. Gists are never shown and cost nothing.

## Versions

| Version | What it answers |
|---|---|
| Nothing remembered | What the model gets right by guessing |
| **Whole messages**, by similarity plus keywords | The comparison in our goal |
| Pieces, by similarity plus keywords | What small pieces alone are worth |
| **The crate** | What we built |
| The crate without learning | What learning is worth here |
| The crate without links | What the links between a message's pieces are worth |
| The messages marked as evidence, whole | The best that any memory could do |

Questions are asked in LoCoMo's order, and the crate learns between them. **A piece counts as used only if the answer contains a word from it that the question doesn't.** That uses no correct answer, so an agent could do the same. LoCoMo's order isn't a real person's, so little learning is expected.

## Answers

- The model is Gemma 4 26B-A4B on llama-server, without sampling. The file's checksum and the server's version are recorded.
- It is told to answer from the memory alone, to turn words such as "last week" into dates, and to reply with one fixed sentence if the memory doesn't say.
- 300 tokens of memory is the main budget, and 120 the second.

Every answer is **right**, **incomplete**, **wrong** or **doesn't know**. Incomplete means that nothing in it is false but part is missing. We added that after [the first tuning run](tuning.md), where it had counted as wrong. The fixed sentence is found by comparing text. A second model, from another maker, judges the rest. It is Qwen4 35B-A3B. It sees the question, the correct answer and the answer, and not which version it came from. We check 100 of its judgements by hand and report how often we disagree. LoCoMo's own word score is reported beside it, because it needs no judge.

## Main measures

At 300 tokens, the crate minus whole messages, for each data set:

1. The share of right answers, on questions that have an answer.
2. The share of wrong answers, on all questions. A wrong answer is an invention. An incomplete one isn't. On questions without an answer, every reply but the fixed sentence is wrong.

The 95% ranges come from drawing conversations again, and then questions within them. In LongMemEval every question has its own conversation.

**It counts as a gain** on a data set if the range for right answers stays above 0. **It counts as inventing more** if the range for wrong answers stays above 0. If that range contains 0, we give it and say how much more inventing it still allows. We don't call it "no more".

Both are reported whatever they show, with every version and both budgets.

## Limits known now

- With seven test conversations of LoCoMo the ranges will be wide.
- Nothing here has long gaps or changes of mind, so it says little about fading.
- One answering model.
- One judge, which is sometimes too kind with dates. That should touch every version alike.
- In LongMemEval many messages are longer than the budget, so whole messages can't show them. That is part of what we test, but it isn't about forgetting.
