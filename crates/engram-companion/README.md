# engram-companion

Gives an AI agent a memory in three calls:

1. `recall` before the model answers, for what the message needs, within a token budget.
2. `learn` from the answer, so that what helped lasts longer.
3. `hear` for each message, to remember it.

You bring an embedding model and a tokenizer. The memory forgets detail by detail to stay within the room you give it, and it survives restarts.

The crate documentation has the calls in order, and [an example chat](https://github.com/Govcraft/acton-engram/tree/main/examples/acton-ai-chat) runs on acton-ai.

## Status

Early research: the API and the saved files will change. [What the tests show](https://github.com/Govcraft/acton-engram#what-the-tests-show) lists gains and failures.

## License

MIT or Apache 2.0, as you prefer.
