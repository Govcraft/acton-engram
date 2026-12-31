# engram-conversation

Turns what people say into engrams for [`acton-engram`](https://github.com/Govcraft/acton-engram), and what woke back into text for a model.

It splits messages into small pieces, gives rare words more weight, keeps dates and names within the token budget, and looks at the words of an answer to see which details helped. It has no clock, randomness, files or network, and calls no model. The caller embeds texts and counts tokens.

`tested_rules` has the settings of our experiments. They were fitted to the embedding model Harrier 0.6B, so another model may need others. The rules for splitting were only tested on English.

## Status

Early research: the API and the saved files will change. [What the tests show](https://github.com/Govcraft/acton-engram#what-the-tests-show) lists gains and failures.

## License

MIT or Apache 2.0, as you prefer.
