# What an agent talks to

`engram-conversation` turns messages into engrams and what woke into text.
`engram-actor` keeps a memory on disk. An agent still has to connect the two,
embed texts and count tokens, in the right order. `engram-companion` does that
in three calls:

| Call | When | What it does |
|---|---|---|
| `recall(question, budget)` | Before the model answers | Embeds the question, wakes the memory, and returns text to show |
| `learn(remembered, answer)` | After the answer | Credits the details that helped |
| `hear(speaker, text)` | For each message, the agent's own answers too | Adds the message to the memory, then makes room |

## Decisions

1. **It is a plain struct with async methods, not another actor.** An agent
   already has an owner for its conversation, and that owner can hold this. The
   memory stays an actor, so several agents can share it.
2. **The caller brings the models.** The trait `Senses` embeds texts, counts
   tokens and writes dates. Questions and statements are told apart, because many
   embedding models want a question to be marked.
3. **Nothing is recalled that the model can still read.** A message is
   remembered as soon as it is said, or a crash would lose it. But while it is in
   the chat, recalling it wastes tokens. So the companion knows which engrams are
   still in the chat. It wakes with the budget plus what those cost, and then
   drops them. The memory picks the likeliest details first, so everything it
   would have picked without them is still there.
   The agent says when older messages leave the chat, with `keep_in_chat`.
4. **It writes no files.** The memory's actor has its journal. How often each word
   was heard is in the `Listener`, and the caller saves that beside the journal.
   If a crash comes between the two, the listener misses one message, which only
   makes a few words look slightly rarer.

## With acton-ai

[An example chat](../../examples/acton-ai-chat) shows it. acton-ai is public and
this repository isn't yet, so a feature inside acton-ai can't depend on Engram for
now. The example depends on acton-ai instead. It is outside the workspace, because
acton-ai brings several hundred crates that the memory doesn't need.

## Leaving out what is unlikely (exploration, 2026-12-31)

In the example chat, each question fills its 300 tokens, even when one line would do. The rules have a setting that could stop that: `least_probability`, below which nothing wakes by itself. We asked if it spends tokens better than a lower limit does, on the 3 tuning conversations of LoCoMo (385 questions, 383 of them with known evidence, half of all tokens forgotten), without a model that answers. For each setting we compared the needed pieces shown with those of a plain limit that shows as many tokens on average, read off between the limits we ran.

| `least_probability`, at most 600 tokens | Tokens shown, mean | Needed pieces shown | Same tokens, plain limit |
| --- | --- | --- | --- |
| 0.01 | 289 | 42.7% | 42.3% |
| 0.02 | 155 | 37.0% | 36.1% |
| 0.03 | 111 | 33.0% | 32.4% |
| 0.05 | 73 | 27.1% | 26.3% |

It is worth less than a point, so `tested_rules` keeps 0.001 and the caller decides with the limit. The probability ranks the pieces of one question well enough, but says little about which question needs more of them. Every question here is about the conversation. In a real chat many messages need no memory at all, and this says nothing about those.
