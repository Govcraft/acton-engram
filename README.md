# Engram

A memory for AI agents that forgets details piece by piece, so that a model can rebuild what matters from the pieces left.

Most agent memories keep or drop whole facts. Engram stores an experience as a short gist and several phrase-sized pieces, and each piece fades separately. An old memory costs fewer tokens before it disappears, and details that keep proving useful last longer.

In neuroscience, an engram is the physical trace that a memory leaves in the brain. The name is an inspiration, not a claim that the software works like a brain.

## Status

This is early work.

| Part | State |
|---|---|
| The memory, in [`crates/acton-engram`](crates/acton-engram) | Works, and is checked by tests and simulations. The API will change. |
| Simulations, in [`crates/engram-sim`](crates/engram-sim) | Check that the memory follows its rules. They don't use a model. |
| Fading | In real conversations, it kept the memory about a third as large, and recall found as many needed pieces. It didn't find more. See [the result](experiments/2026-12-28-real-reuse/result.md). |
| Fading faster what was shown and not needed | Helped in [made-up conversations](experiments/2026-12-28-missed-chances/result.md) and not in [real ones](experiments/2026-12-28-real-reuse/result.md), so leave it off. |
| Recalling first what was used before | Found 5 to 7 points more of the needed pieces in [real conversations](experiments/2026-12-28-real-reuse/result.md). Not in the crate yet. |
| Choosing an embedding model for recall | Harrier 0.6B found the most needed messages in LoCoMo conversations. Similarity still misses links such as a restaurant booking and a peanut allergy. See [the comparison](experiments/embedding_models/README.md). |
| Better answers for the same number of tokens | **Not tested yet.** This is the claim that the project exists to test. |
| Losing words from a passage, the first experiment | Done. See [`experiment_one.md`](experiment_one.md) and [`EXPERIMENT_NOTES.md`](EXPERIMENT_NOTES.md), whose dated corrections narrow several early claims. |

Every experiment has a record of its plan, setup, outputs and results in [`experiments/`](experiments/README.md), with the rules each one follows. The design decisions, where the ideas came from and the prior work are in [`docs/design-decisions.md`](docs/design-decisions.md).

## How a piece fades

```text
strength = ceiling × e^(−age^curve)
```

Age goes up by `activity ÷ (fade activity × viscosity)`. On a curve of 1, a piece loses the same share of its strength for every unit of age. Below 1, strength drops fast and then levels off. Above 1, it holds and then drops.

- **Activity** is a running total that the caller keeps, such as the number of tokens in the conversation. Pieces fade as it goes up, so a project that nobody touches forgets nothing. Real time is only used for IDs and end dates.
- **Viscosity** slows fading. Doubling it makes an unused piece last twice as long.
- **Credit** makes a piece stronger when it helps. Recall gives each piece a probability that it is needed, and the simplest credit is that probability. It adds less to a piece that is near the ceiling or has earned a lot recently, and it moves the piece back along the curve to match.
- **A missed chance** makes a piece weaker when it was recalled and a check shows that the answer didn't depend on it. The rules can turn this off, and so far they should.
- **The floor** is where a piece is gone. The experience ends with its last piece.
- **An end date** removes a piece that stops being true, however strong it is.

The crate has no clock, randomness, files or network. The caller passes in the time, activity, random bytes, embeddings and token counts, so the same calls always give the same memory. The [crate documentation](crates/acton-engram/src/lib.rs) has a complete example.

## Run the checks

You need a stable Rust toolchain and [cargo-nextest](https://nexte.st).

```bash
cargo nextest run -p acton-engram -p engram-sim
cargo run --release -p engram-sim -- --seeds 1000 --days 90
```

The second command plays 90 simulated days for each of 1,000 seeds. Activity is the tokens of the made-up messages, with a cap on each one so that a pasted log doesn't age everything at once. Each seed must give the same run twice, and the same run with and without an hourly heartbeat. Every fade, strength and recall is also compared with a second model of fading that shares no code with the memory. A failure prints its seed.
