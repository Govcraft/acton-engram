# Plan: one actor for each memory

`acton-engram` is plain synchronous Rust. It has no clock, randomness or files, and a `Memory` has one owner. This plan covers that owner: `crates/engram-actor`, an actor on [acton-reactive](https://github.com/Govcraft/acton-reactive) 12. It supplies the clock and the randomness, saves to disk, and carries on after a restart.

The first version kept every call and nothing else. On 2026-12-29 a journal that keeps only the newest calls was added, once `acton-engram` could save a whole memory.

## The boundary

One actor owns one memory. Separate memories share nothing, so any number of them can run side by side. Nothing inside a memory is an actor, because messages that arrive in another order would change what is remembered.

## Checked in acton-reactive 12.0.1

| Question | Answer | What follows |
|---|---|---|
| What must a message implement? | `DynClone + Any + Send + Sync + Debug`, through a blanket implementation. A reply also needs `Clone` | `Woken` can't be a message, because it can't be cloned |
| In what order do handlers run? | A `mutate_on` handler and the future it returns finish before the next message is taken | Every message to a memory uses `mutate_on`, waking included |
| What does a supervisor restore? | It builds a new actor from a blueprint. It restores no state | The actor has to rebuild its memory from disk |
| What does a handler panic do? | By default it is caught, and the actor carries on with whatever state is left | The memory is taken out while a message is handled, so a panic loses it and it is rebuilt from disk |
| Can the durable actors in acton-reactive hold a memory? | Their state is limited to 32 or 64 KiB | The crate has its own journal |
| Where can file work run? | `runtime::task::spawn_blocking`, which acton-reactive uses for its own journals | A slow disk holds up one memory and none of the others |

## Rules

1. **Inputs are recorded, not state.** The journal holds what the memory was told: the settings, then each call with its time, activity and random bytes. Replaying it through `acton-engram` gives the same memory. The same file therefore serves restarts and repeatable experiments. A memory in daily use replaces its older calls by a copy of what they led to (see "How much history to keep").
2. **Written before done.** A call is in the journal before it reaches the memory. A call that changes the memory is also flushed to the disk before the caller gets an answer. A waking changes nothing, so it is written without waiting for the disk.
3. **One path.** Live calls and replayed calls go through the same function.
4. **Replay is checked.** Each entry carries a fingerprint of every result before it. If a new version of `acton-engram` would remember something else from the same inputs, opening the journal fails and names the line. It never continues with a different memory.
5. **The clock never goes back.** Computers correct their clocks. A reading earlier than the last one is replaced by the last one. A new engram is at least a millisecond later than the one before (added on 2026-12-31). Otherwise two of the same millisecond would be in the order of their random bytes, and an answer could come before its question.
6. **The actor keeps the total of activity.** Several agents can share a memory, and none of them knows the total. Each says how much more has happened, once, with `Advance`.
7. **Settings are fixed when the memory is made.** They are in the first line of the journal. Opening it with other settings is an error, because the same inputs would then mean something else.

## Tickets

`Woken` stays with the actor. The caller gets a copy of the text and a `Ticket`, and settles with the ticket.

| Case | What happens |
|---|---|
| Settled once | The traces are strengthened, and the ticket can be used to form a new engram alongside them |
| Settled again | Refused, and nothing is credited |
| Never settled | The memory stays as it was. The oldest ticket is dropped when there are more than the limit in the settings |
| Settled after it was dropped | Refused, and nothing is credited |
| Open during a restart | It still works. The waking is in the journal, or what woke was saved with the copy of the memory |

A limit by number and not by age is used because it needs no timer and replays the same way.

## Forgetting on disk

`acton-engram` drops the words of a trace that fades. The journal still has them, so it is rewritten without them: after every `Forget`, before the caller gets an answer, and whenever a journal is opened. Replay never needs the words, only their place.

In a journal that keeps every call, cues do have to stay, because the results of earlier wakings depend on them. A cue is an embedding, and part of a text can sometimes be guessed from its embedding. A journal that keeps only the newest calls loses them too.

## How much history to keep

`Settings::history` is fixed when a memory is made, like the other settings. Otherwise a journal that promised to hold everything could lose some of it.

- **`Everything`** keeps every call. It is for experiments that others can repeat.
- **`Newest { calls }`** is for daily use. The first line of the journal holds a copy of the memory, its open and settled tickets, the moment of the last call and the fingerprint so far. When there are `calls` calls after it, the next call first replaces them all by a new copy.

| Question | Answer | Why |
|---|---|---|
| Why are the tickets in the copy? | A later call can use a ticket from before it. With several conversations at once there may never be a moment without one | Dropping them would lose credit, or stop the journal from ever getting shorter |
| Why is it part of the first line? | A journal without its first line can't be used. So one that lost its copy is an error and never looks like a new memory | The same rule already held for the settings |
| What if the copy can't be written? | The call that needed the room is refused before anything has changed, and the old file stays as it was | The caller can safely try again |
| How is a file replaced? | The new one is written beside it, flushed, and renamed over it | After a crash, one of the two is there in full |
| When is it replaced? | When there are enough calls, after every `Forget`, and on opening if the memory has lost words that the file still has | What is forgotten leaves the disk at once |

What a forgotten engram said isn't kept by an open ticket either. The saved copy has no words for what is awake, only which traces woke.

## Types

| Type | Purpose |
|---|---|
| `MemoryActor` | The actor's state. `MemoryActor::blueprint(home)` sets one up, and can be run again for each restart |
| `Home` | Where the journal is, the settings, and the sources of time and randomness |
| `Settings` | The rules, the most tickets kept, and how much history to keep |
| `Wake`, `Settle`, `Form`, `Forget`, `Advance` | The messages. Each has one type of reply |
| `Awake`, `Settlement`, `Formed` | What comes back. All can be cloned |
| `Ticket` | An `mti` ID with the prefix `ticket` |
| `WallClock`, `Randomness` | Traits, with one implementation each for the real thing. Tests supply their own |
| `Refused`, `JournalError` | Errors that say what to do |
| `replay` | Rebuilds a memory from a journal, with no actor |

`Form` can't take an engram that was already associated with a settlement by hand, because that can't be read back out of a `NewEngram` and so couldn't be recorded. It takes a ticket instead.

## Tests

- The conversations of `engram-sim`, played through the actor, give the same changes as the crate called directly. They are played with every call kept, and with a new copy after every 1, 7 and 100 calls.
- A journal cut off at any byte opens, and holds exactly the calls that were completely written.
- Callers that all send at once: whatever order they arrive in, replay gives the same memory.
- A supervised actor that stops comes back with the same memory and its open tickets.
- Each row of the ticket table.
- After `Forget`, the words are not in the file. With only the newest calls kept, the embeddings aren't either, not even while something of that engram is awake.
- A copy that can't be written, one that was damaged, and one that belongs to other settings or tickets.
- Two journals recorded on one machine, one of each kind, are kept in the repository. Linux and macOS have to write the same bytes and open them.
- Everything recorded reads back exactly, for generated values.
- The code was broken on purpose in 12 ways, one at a time. The tests caught 11. The other removes the step that closes the journal before a supervisor hears that the actor stopped. It only matters when the next actor starts within that moment, so no test triggers it. The step is there because acton-reactive tells the supervisor before it drops the actor's state.
- The code for keeping only the newest calls was broken on purpose in 11 ways. The tests caught 9 at first, and all 11 after they were improved.

## What a restart costs

Measured on 2026-12-29 with [`restart_time`](../../crates/engram-actor/examples/restart_time.rs), a release build on a 4-core x86-64 Linux virtual machine, one run each. Every turn adds activity, wakes, settles and forms an engram of five traces, which makes four calls, with made-up embeddings of 1,024 numbers.

| Turns | Kept | Calls to repeat | Time for each turn | Slowest turn | Journal | Time to come back |
|---|---|---|---|---|---|---|
| 250 | Everything | 1,000 | 4.2 ms | 9 ms | 8.5 MB | 0.6 s |
| 250 | Newest 256 | 232 | 4.1 ms | 33 ms | 7.7 MB | 0.3 s |
| 1,000 | Everything | 4,000 | 9.6 ms | 46 ms | 33.9 MB | 7.2 s |
| 1,000 | Newest 256 | 160 | 10.4 ms | 104 ms | 21.7 MB | 0.6 s |
| 2,000 | Everything | 8,000 | 11.9 ms | 41 ms | 67.9 MB | 16.9 s |
| 2,000 | Newest 256 | 64 | 12.5 ms | 108 ms | 20.3 MB | 0.3 s |
| 2,048 | Newest 256 | 256, the most there can be | 12.2 ms | 102 ms | 21.9 MB | 0.9 s |

Keeping the newest calls costs one slower turn in 64, when the copy is written. The time to come back no longer grows with the age of the memory. It still grows with how much the memory holds, and a real memory may hold more or less than this one.
