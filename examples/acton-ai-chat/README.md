# A chat on acton-ai that remembers

This is a small chat in the terminal, on [acton-ai](https://crates.io/crates/acton-ai). It remembers earlier chats with [`engram-companion`](../../crates/engram-companion): before the model answers, it recalls what the message needs, and afterwards it learns from the answer and hears both messages. The memory holds 20,000 tokens and shows at most 300 for each message.

You need two servers, which can be the same program:

- **A chat model.** Any that acton-ai knows. Name it in `acton-ai.toml` in the folder you start the chat from:

  ```toml
  default_provider = "local"

  [providers.local]
  type = "openai-compatible"
  model = "your-model"
  base_url = "http://127.0.0.1:8080/v1"
  ```

- **An embedding model** behind `/v1/embeddings`. Our settings fit Harrier 0.6B. See [how we chose it](../../experiments/embedding_models/README.md). With llama.cpp:

  ```bash
  llama-server -m harrier-oss-v1-0.6b.Q8_0.gguf --embedding --pooling last --port 8199
  ```

Then:

```bash
cargo run --release --manifest-path examples/acton-ai-chat/Cargo.toml -- my-memory http://127.0.0.1:8199
```

Tell it something, end the chat with an empty line, and start it again. The folder `my-memory` holds the memory. Its files aren't encrypted.

## What to know

- What is remembered goes into the system prompt, which each turn replaces. As a message it would stay in the chat and cost its tokens again every turn. The price is that a server can't reuse its work on the start of the prompt.
- Tokens are estimated from the number of letters, as acton-ai does by default. For another budget than "about 300", count with the model's own tokenizer.
- A long chat can get shortened by acton-ai. This example doesn't notice, so what was cut can't be recalled until the next chat. An agent that knows calls `Companion::keep_in_chat`.

We tried it by hand on 2026-12-31 with Harrier embeddings and a small chat model (Qwen3 4B, Q4_K_M, thinking off, temperature 0), starting the program again for every chat. In the first chat we mentioned a daughter's peanut allergy and a new job with a boss called Teresa. In later chats the model told us to warn the restaurant about peanuts, knew the boss's name, and said that it didn't know our dog's name, which we had never mentioned. That shows that the parts work together, not that answers get better.

One thing to improve: each question fills its 300 tokens if the memory holds that much, even when one line would do. The boss's name came with a lot of the model's own advice. Leaving out unlikely details [didn't help](../../docs/plans/2026-12-31-companion.md#leaving-out-what-is-unlikely-exploration-2026-12-31) in a first try.
