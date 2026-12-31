# engram-actor

An actor that owns one [`acton-engram`](https://github.com/Govcraft/acton-engram) memory, saves it, and carries on after a restart. It runs on [acton-reactive](https://github.com/Govcraft/acton-reactive).

Everything the memory is told goes into a file before it is carried out. After a restart the actor makes the same calls again, which gives the same memory. In daily use a copy of the memory replaces older calls, so the file stays small. For an experiment it can keep every call, so that others can repeat the whole run.

**The file isn't encrypted.** Anyone who can read it can read the memory. The crate documentation says what else to know before relying on it.

## Status

Early research: the API and the saved files will change. [What the tests show](https://github.com/Govcraft/acton-engram#what-the-tests-show) lists gains and failures.

## License

MIT or Apache 2.0, as you prefer.
