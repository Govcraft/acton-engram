# Contributing

Engram is early research. The API changes often, so please open an issue before you write a larger change.

## Code

You need a stable Rust toolchain and [cargo-nextest](https://nexte.st). [Run the checks](README.md#run-the-checks) in the README lists the commands. CI also runs these, with every crate named by `-p`:

```bash
cargo fmt -p acton-engram -p engram-sim -p engram-actor -p engram-replay -p engram-conversation -p engram-companion --check
cargo clippy -p acton-engram -p engram-sim -p engram-actor -p engram-replay -p engram-conversation -p engram-companion --all-targets -- -D warnings
```

- `acton-engram` has no clock, randomness, files, network or model calls. The caller passes in everything that can't be predicted, so the same calls always give the same memory. A change must keep that.
- Library code returns errors and doesn't panic. Don't silence a lint. Fix its cause.
- Tests check behavior. If a simulation fails, include the seed that it prints.

## Experiments

[The rules](experiments/README.md#the-rules) say how an experiment is planned, recorded and corrected. Two matter most:

- Commit the plan before the first result.
- Keep text from the data sets out of the repository. [Data sets](experiments/README.md#data-sets) lists their licenses. Numbers that we computed from them are fine.

Correct a wrong claim in the open, with a dated note. Don't rewrite the record.

## License

Unless you say otherwise, any contribution that you submit for inclusion, as defined in the Apache-2.0 license, is dual licensed as in the [README](README.md#license), without any additional terms.
