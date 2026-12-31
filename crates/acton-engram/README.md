# acton-engram

Memory for AI agents, made of engrams: remembered patterns of associations that stay dormant until something triggers them.

A cue wakes the details that match it, and waking spreads along associations to details that don't sound like it. What is used lasts longer. What isn't used fades, detail by detail, so an old memory costs fewer tokens before it disappears.

The crate has no clock, randomness, files or network, and builds without the standard library. The caller passes in the time, activity, random bytes, embeddings and token counts, so the same calls always give the same memory.

Most agents want [`engram-companion`](https://github.com/Govcraft/acton-engram/tree/main/crates/engram-companion), which wraps this crate in three calls. Use this one directly for your own rules, or for simulations. The crate documentation has a complete example.

## Status

Early research: the API and the saved files will change. [What the tests show](https://github.com/Govcraft/acton-engram#what-the-tests-show) lists gains and failures.

## License

MIT or Apache 2.0, as you prefer.
