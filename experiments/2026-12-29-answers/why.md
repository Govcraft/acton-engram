# Why the gain disappears at 300 tokens

**This is exploration, made after [the result](result.md) was known. It proves nothing, and only suggests what to try next.** It uses the 1,153 test questions that have an answer and list the messages they need. The saved recordings were played again with the saved answers, and every row came out the same.

**The crate finds the needed messages more often, but shows many of them in part, and the model answers worse from those.**

| | Whole messages, 300 | The crate, 300 | Whole messages, 120 | The crate, 120 |
|---|---|---|---|---|
| Something of every needed message shown | 52.6% | 59.5% | 28.4% | 46.0% |
| Right answers among those | 75.1% | 68.7% | 74.3% | 64.7% |
| Every needed message shown completely | 52.6% | 39.4% | 28.4% | 18.5% |
| Right answers among those | 75.1% | 78.0% | 74.3% | 75.6% |

- **Cut messages:** at 300 tokens the crate was right for 117 of the 232 questions (50.4%) where it showed something of every needed message, but not all of it.
- **Only one was right, at 300 tokens:** the crate 89 times and whole messages 81 times. When only the crate was right, whole messages had mostly shown nothing needed (53 of 89). When only whole messages were right, the crate had mostly shown something of everything needed (44 of 81).
- **At 120 tokens** the crate finds so much more that the cut messages matter less. It was the only one right 152 times, against 53.

Each column's groups hold different questions, so the rates show a pattern and not a cause. Messages that are cut may simply belong to harder questions.

## What it suggests

1. **Finish a message that has started to come back**, when it is likely to matter, before waking a detail from yet another message. If the crate had answered as well as whole messages do where it found something of everything needed, it would have been right for about 48% and not 44%. That is a generous estimate, since the missing words cost tokens too.
2. **Find more.** Even at 300 tokens, the crate shows nothing of at least one needed message for 40.5% of the questions, and almost none of those are answered right. That is the larger loss.

Both have to be chosen on the tuning conversations, and tested on conversations we have never used.

## Answers can differ when repeated

2,638 of the 27,796 prompts in all parts so far were answered twice, because two versions asked the same thing at the same moment. In 120 of those (4.5%) the two answers differed, although the temperature is 0. So a second run can change a few answers. In the four versions compared here, that affects 9 of the 1,489 answers of "pieces" at 300 tokens, and none of the others.
