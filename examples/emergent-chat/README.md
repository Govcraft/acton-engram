# A chat on Emergent that remembers, and can be replayed

This is a small chat loop on [Emergent](https://github.com/Govcraft/emergent), with Engram as its memory. Each step is an event, and Emergent stores every event. So you can live through a recorded chat again: with the same answers, to see if the memory brings back the same things, or with a model that answers again.

Only the memory is new code, [about 500 lines](src). It is one Emergent handler around [`engram-companion`](../../crates/engram-companion). Everything else comes ready-made from Emergent's marketplace.

| Event | What became true | Published by |
|---|---|---|
| `chat.received` | A request came in | `http-source` |
| `chat.said` | Someone said something, at this time | a line of `jq` |
| `memory.recalled` | The memory brought back what the message needs | the memory |
| `model.requested` | The prompt is ready | a line of `jq` |
| `model.replied`, `model.failed` | The model is done | `llm-handler` |
| `chat.answered`, `chat.unanswered` | The turn has an answer, or won't get one | a line of `jq` each |
| `memory.learned` | The memory gave credit to what helped, and heard both messages | the memory |

## Chat

You need [Emergent](https://github.com/Govcraft/emergent) 0.18, `jq`, the `sqlite3` command from 3.38 on, and two model servers, which can be the same program:

- **A chat model** behind `/v1/chat/completions` on port 8080. For another server or a hosted model, change the `model` handler in [`chat.toml`](chat.toml).
- **An embedding model** behind `/v1/embeddings` on port 8199. Our settings fit Harrier 0.6B. See [how we chose it](../../experiments/embedding_models/README.md).

```bash
llama-server -m your-model.gguf --port 8080
llama-server -m harrier-oss-v1-0.6b.Q8_0.gguf --embedding --pooling last --port 8199
```

Then, in this folder:

```bash
emergent marketplace install http-source exec-source exec-handler exec-sink stream-runner llm-handler sse-sink
cargo build --release
emergent --config chat.toml
```

Listen in a second terminal, and talk in a third. Wait for each answer before you say more.

```bash
curl -N http://127.0.0.1:8788/events
curl --json '{"chat": "monday", "text": "My daughter is allergic to peanuts."}' http://127.0.0.1:8787/say
```

The model reads the newest 8 messages of a chat in full. Another name after `chat` begins a new one, with the same memory. So does starting the engine again.

## Replay

```bash
emergent --config replay.toml
```

This reads the recording in `log/events.db` and lives through it with an empty memory in `replay/memory`, one turn at a time. Each turn prints `same` or `different`, by comparing what the memory brought back with the recording. With the recorded answers no chat model is needed. Stop it with Ctrl+C after `replay.finished`, and delete the `replay` folder before the next one.

| To | Do this |
|---|---|
| Replay another recording | `RECORDING=path/to/events.db emergent --config replay.toml` |
| Let the model answer again | `ASK_AGAIN=1 emergent --config replay.toml` |
| Try other settings of the memory, or a changed crate | Change the arguments of `memory` in [`replay.toml`](replay.toml), such as `"--budget", "120"`, or build again |
| See what changed | `sqlite3 replay/events.db "SELECT payload_json FROM events WHERE message_type = 'replay.compared'" \| jq 'select(.same \| not)'` |

If the model answers again, its new answers are what the memory hears, so later turns can bring back something else.

A replay repeats a chat exactly because nothing in the memory is left to chance. The time comes from `chat.said`, not from the computer's clock. IDs are random, but nothing that is recalled depends on them. The embedding server has to give the same numbers again. It did for us on the same computer with the same options. With another batch size and number of threads, 1 turn of 10 brought back one unlikely detail less.

## What to know

- **The recording forgets nothing.** The memory drops details, but `log/events.db` keeps every message and everything that was recalled, unencrypted. That is right for tests. For daily use, set `retention` in `[event_store]`.
- **Tokens are estimated**, at four letters each. If a llama-server answers, add `"--tokenizer", "http://127.0.0.1:8080"` to the arguments of `memory`, and its model counts them.
- **Only the first 4,000 letters of a text are embedded**, because embedding servers refuse longer ones. All of it is remembered.
- **Old conversations can be brought in.** A `chat.heard` event with `chat`, `turn`, `at`, `speaker` and `text` is remembered without an answer. [A test with LongMemEval](../../experiments/2026-12-31-emergent-loop/plan.md) uses that.
- **A turn that is cut off is lost to the memory.** If the engine stops before `memory.learned`, the message is in the recording but not in the memory, and a replay leaves it out too.

## What we saw

We tried it by hand on 2026-12-31 on a computer without a GPU, with Emergent 0.18.0, Harrier embeddings (Q8_0) and Qwen3 4B (Q4_K_M, thinking off, temperature 0). The chat had 10 turns under 3 names. We started the engine again in the middle, and took the chat model away for one turn.

| Replay | Turns that brought back the same |
|---|---|
| With the recorded answers | 10 of 10, in 4 seconds |
| With 120 tokens for each message in place of 300 | 4 of 10. The first 3 turns had nothing to bring back |
| With the model answering again | 8 of 10. The 2 came after the turn that had no answer the first time |

The parts work together, and a replay repeats what the memory did. This is no evidence that answers get better, and two of them were wrong. Asked what to tell a Thai restaurant, the model repeated an earlier tip about names, although the peanut allergy was in its prompt. Asked for the name of a dog that we never mentioned, it gave the cat's.
