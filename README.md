# Engram

Memory for AI agents, made of engrams: remembered patterns of associations that stay dormant until something triggers them back into existence.

Most agent memories store facts and look them up by similarity. That misses what matters most. Nothing about booking a table sounds like a peanut allergy, unless the allergy was learned at a dinner. In Engram, a cue wakes the traces that match it, and waking spreads along associations to traces that don't. Traces that are used together become associated.

Engrams also fade, detail by detail, unless they are used. An old memory costs fewer tokens before it disappears, and the idea is that a model can rebuild what matters from what is left.

The name comes from neuroscience, where an engram is the physical trace that a memory leaves in the brain. It is an inspiration, not a claim that the software works like a brain.

## Status

This is early research. The API will change, and the crates are not on crates.io yet.

| Part | State |
|---|---|
| The memory, in [`crates/acton-engram`](crates/acton-engram) | Works, and is checked by tests and simulations. |
| Simulations, in [`crates/engram-sim`](crates/engram-sim) | Check that the memory follows its rules. They don't use a model. |
| One actor for each memory, in [`crates/engram-actor`](crates/engram-actor) | Works, and gives the same memory as the crate called directly. It carries on after a restart, within a second for a simulated memory of 2,000 turns. |
| Turning a conversation into engrams and back into text, in [`crates/engram-conversation`](crates/engram-conversation) | Works, and finds as much in three LoCoMo conversations as the scripts of the experiments did. It calls no model: the caller embeds and counts tokens. |
| An agent's memory in three calls, in [`crates/engram-companion`](crates/engram-companion) | Works in tests with made-up embeddings: recall what a message needs, learn from the answer, hear what was said. [An example chat](examples/acton-ai-chat) on acton-ai uses it. [Another](examples/emergent-chat) runs on Emergent, and can replay a recorded chat. |

## What the tests show

Gains and failures are both listed. On 2026-12-31 all of them were [checked again](experiments/2026-12-31-audit/README.md), after a mistake had spoiled part of two runs. That list says which results are sound, which need repeating and which are withdrawn.

| Question | Result |
|---|---|
| Forgetting piece by piece, in new chats between real people | [Tested once on REALTALK](experiments/2026-12-31-new-people/plan.md), ten chats and 400 questions that we had never used, with half of everything forgotten and 60 to 1,200 tokens shown. **The lead isn't confirmed**: right answers +0.7 points against whole messages (95% range −3.0 to 4.6), main point kept +1.2 (−2.9 to 5.8). Whole messages with nothing forgotten were 4.1 points better than the crate. The comparison with plain pieces was spoiled by the mistake and is being repeated. |
| Forgetting piece by piece, against forgetting whole messages | [Tested once on BEAM](experiments/2026-12-30-beam/result.md), 744 questions that we had never used, at 300 tokens with half of everything forgotten. A **gain**: 26.7% right answers against 21.3%. Wrong answers were level overall. Where nobody ever said the answer, the crate invented one more often in this sample (15.1% against 10.5%), which could be chance and needs its own test. |
| Keeping the main point when the model may fill in what was lost | [Tested](experiments/2026-12-31-filling-in/result.md) on seven LoCoMo conversations that earlier tests had used, with half of everything forgotten and 60 to 1,200 tokens shown. A **gain**: the main point survived in 61.7% of the answers, against 48.5% for whole messages, and 44.6% were right, against 32.9%. Most of it comes from storing small pieces. Letting the model fill in gives more right answers and many more wrong ones. A low probability is a weak sign that a word was filled in. |
| Better answers for the same number of tokens | [Tested with a model](experiments/2026-12-29-answers/result.md) on two data sets, at 300 tokens. On LongMemEval, a **gain**: 55.7% right answers against 44.8% for whole messages. On LoCoMo, **no gain**: 44.4% against 43.7%. Most of the gain comes from storing small pieces, which plain search over them has too. More invented answers weren't shown. Nothing faded in these tests. |
| The same answers when an agent's code runs the memory | [Tested](experiments/2026-12-31-emergent-loop/result.md) in a live loop on Emergent, with the LongMemEval questions of the test above. **No loss found**: 57.3% right answers, as many as in our scripts (+0.0 points, 95% range −3.1 to 3.1), and 45.3% for whole messages. The questions had been used, so this is no new proof that the memory helps. |
| Learning from use, and recognizing what is told again | In [real conversations of people never scored before](experiments/2026-12-29-second-shape/learning/README.md), at 120 tokens, the crate found 61.4% of the needed details. Similarity plus keywords found 57.9%, and memory that keeps whole messages 48.4%. No model took part, so this says nothing yet about better answers or invented details. |
| Associations, and waking that spreads along them | [Tested](experiments/2026-12-28-associations/result.md). The whole engram found **fewer** needed details than a published recipe without associations, mostly because every engram that woke had to pay for its gist. That rule and others have changed since. Associations inside an engram [add nothing now](experiments/2026-12-29-second-shape/learning/README.md) in real conversations. For LoCoMo's questions they [do help](experiments/2026-12-29-answers/result.md): 44.4% right answers with them, and 37.8% without. Associations inside an engram don't find hints that similarity misses, such as an allergy that matters for a restaurant booking. We first reported that they do, and [corrected it](experiments/2026-12-28-associations/result.md). |
| Fading | In real conversations, it kept the memory less than half as large. It found [as many needed pieces](experiments/2026-12-28-real-reuse/result.md) in one test and [about 1 point fewer](experiments/2026-12-28-associations/result.md) in the next. |
| Fading faster what was shown and not needed | Helped in [made-up conversations](experiments/2026-12-28-missed-chances/result.md) and not in [real ones](experiments/2026-12-28-real-reuse/result.md), so leave it off. |
| Waking more easily what was used before | The crate's setting for it, `ease`, found 1 to 2 points more of the needed details in [real conversations](experiments/2026-12-28-associations/result.md). |
| Choosing an embedding model for recall | Harrier 0.6B found the most needed messages in LoCoMo conversations. Similarity still misses links such as a restaurant booking and a peanut allergy. See [the comparison](experiments/embedding_models/README.md). |
| Losing words from a passage, the first experiment | Done. See [`experiment_one.md`](experiment_one.md) and [`EXPERIMENT_NOTES.md`](EXPERIMENT_NOTES.md), whose dated corrections narrow several early claims. |

Every experiment has a record of its plan, setup, outputs and results in [`experiments/`](experiments/README.md), with the rules each one follows. The design decisions, where the ideas came from and the prior work are in [`docs/design-decisions.md`](docs/design-decisions.md).

## How it works

An **engram** is a gist and its details. Each of these is a **trace**: a short text, what it costs, and the cues that can trigger it. One cue stands for what the text says. Others stand for situations in which it matters, each with a weight, such as "booking a restaurant" for a peanut allergy. They can be added, reweighted and removed long after the engram formed, and a trace learns them by itself: when it turns out to have helped with a message, that message becomes a situation in which it matters. Every trace in an engram is associated with every other.

1. **Form.** The caller describes an engram, and it goes dormant. Nothing dormant can be read.
2. **Wake.** A cue wakes the traces that match it. Waking spreads along associations, and reasons to wake add up. What is most likely to be needed for each token comes back, within a budget. Details choose first, and gists get what they leave.
3. **Settle.** What woke goes dormant again, changed by its use. Traces that helped grow stronger and learn the cue they helped with, and traces that helped together become associated, also across engrams.
4. **Fade.** Traces and associations weaken with disuse. A detail that fades falls silent: its words are gone, but its cues can still wake the rest.

The compiler enforces the parts that define an engram. It takes at least two traces to make one, only waking shows text, only what woke can earn credit, and each waking can be settled once. [The plan](docs/plans/2026-12-28-engram-as-primitive.md) lists every rule and what enforces it.

The crate has no clock, randomness, files or network. The caller passes in the time, activity, random bytes, embeddings and token counts, so the same calls always give the same memory. The [crate documentation](crates/acton-engram/src/lib.rs) has a complete example.

## Running it in an agent

Add it from this repository:

```bash
cargo add --git https://github.com/Govcraft/acton-engram engram-companion
```

An agent talks to [`engram-companion`](crates/engram-companion). It has three calls: `recall` before the model answers, `learn` from the answer, and `hear` for each message. You bring an embedding model and a tokenizer. It connects the two crates below. [The plan](docs/plans/2026-12-31-companion.md) has the decisions.

[`engram-conversation`](crates/engram-conversation) makes engrams from what people say, and writes what woke as text for a model. It splits messages into small pieces, gives rare words more weight, keeps dates and names within the budget, and looks at the words of an answer to see which details helped. [Its documentation](crates/engram-conversation/src/lib.rs) has a complete example.

A memory needs a clock, a disk and a way to survive a crash. [`engram-actor`](crates/engram-actor) adds those with [acton-reactive](https://github.com/Govcraft/acton-reactive). One actor owns one memory, such as that of a person or a project, and many can run side by side.

It writes down everything the memory is told before carrying it out. After a restart it repeats the calls, which gives the same memory. In daily use it replaces older calls by a copy of the memory, so that the file stays small and what was forgotten leaves the disk. For an experiment it can keep every call. Anyone with that file can repeat the whole run, and each line checks that the results so far are the ones that were recorded. [The plan](docs/plans/2026-12-28-engram-actor.md) has the rules, and what happens to a waking that is never settled.

## How fading works

```text
strength = ceiling × e^(−age^curve)
```

Age goes up by `activity ÷ (fade activity × viscosity)`. On a curve of 1, a trace loses the same share of its strength for every unit of age. Below 1, strength drops fast and then levels off. Above 1, it holds and then drops.

- **Activity** is a running total that the caller keeps, such as the number of tokens in the conversation. Memories fade as it goes up, so a project that nobody touches forgets nothing. Real time is only used for IDs and end dates.
- **Viscosity** slows fading. Doubling it makes an unused trace last twice as long. An association has the viscosity of its more viscous end.
- **Credit** makes a trace stronger when it helps. The simplest credit is the probability that it was needed. It adds less to a trace that is near the ceiling or has earned a lot recently, and it moves the trace back along the curve to match.
- **A missed chance** makes a trace weaker when it woke and a check shows that the answer didn't depend on it. The rules can turn this off, and so far they should.
- **The floor** is where a detail falls silent. The engram ends once its details are silent and its gist is too faint.
- **An end date** silences a detail that stops being true, however strong it is.
- **Making room** gives a memory a size. When its words cost more than that, the detail that would become too faint first goes first. What goes matters: give a detail a higher viscosity the rarer its words are compared with those before it, which `Vocabulary` works out, and let details fade slowly. By chance alone, small pieces keep no more answers than whole messages ([the test](experiments/2026-12-30-forgetting/result.md)).

## Run the checks

You need a stable Rust toolchain and [cargo-nextest](https://nexte.st).

```bash
cargo nextest run -p acton-engram -p engram-sim -p engram-actor -p engram-conversation -p engram-companion
cargo run --release -p engram-sim -- --seeds 200 --days 45
RUSTC_BOOTSTRAP=1 cargo test --doc -p acton-engram
```

The second command plays 45 simulated days for each of 200 seeds. Activity is the tokens of the made-up messages, with a cap on each one so that a pasted log doesn't age everything at once. Each seed must give the same run twice, and the same run with and without an hourly heartbeat. Every change, strength and probability is also compared with a second model of the memory that shares no code with it. A failure prints its seed.

The third command checks that uses which break the rules don't compile, and that each fails with the expected error.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

The data sets that the experiments download have [their own licenses](experiments/README.md#data-sets).
