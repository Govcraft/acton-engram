# Plan: one actor for each memory

`acton-engram` is plain synchronous Rust. It has no clock, randomness or files, and a `Memory` has one owner. This plan covers that owner: `crates/engram-actor`, an actor on [acton-reactive](https://github.com/Govcraft/acton-reactive) 12. It supplies the clock and the randomness, saves to disk, and carries on after a restart. `acton-engram` doesn't change.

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

1. **Inputs are recorded, not state.** The journal holds what the memory was told: the settings, then each call with its time, activity and random bytes. Replaying it through `acton-engram` gives the same memory. The same file therefore serves restarts and repeatable experiments.
2. **Written before done.** A call is in the journal before it reaches the memory. A call that changes the memory is also flushed to the disk before the caller gets an answer. A waking changes nothing, so it is written without waiting for the disk.
3. **One path.** Live calls and replayed calls go through the same function.
4. **Replay is checked.** Each entry carries a fingerprint of every result before it. If a new version of `acton-engram` would remember something else from the same inputs, opening the journal fails and names the line. It never continues with a different memory.
5. **The clock never goes back.** Computers correct their clocks. A reading earlier than the last one is replaced by the last one.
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
| Open during a restart | It still works. The waking is in the journal, so replaying it makes the same `Woken` again |

A limit by number and not by age is used because it needs no timer and replays the same way.

## Forgetting on disk

`acton-engram` drops the words of a trace that fades. The journal still has them, so it is rewritten without them: after every `Forget`, before the caller gets an answer, and whenever a journal is opened. Replay never needs the words, only their place.

Cues do have to stay, because the results of earlier wakings depend on them. A cue is an embedding, and part of a text can sometimes be guessed from its embedding. Removing them, and keeping the journal from growing without limit, needs a saved copy of the memory's state. That needs a new function in `acton-engram`, so it isn't part of this plan.

## Types

| Type | Purpose |
|---|---|
| `MemoryActor` | The actor's state. `MemoryActor::blueprint(home)` sets one up, and can be run again for each restart |
| `Home` | Where the journal is, the settings, and the sources of time and randomness |
| `Settings` | The rules, and the most tickets kept |
| `Wake`, `Settle`, `Form`, `Forget`, `Advance` | The messages. Each has one type of reply |
| `Awake`, `Settlement`, `Formed` | What comes back. All can be cloned |
| `Ticket` | An `mti` ID with the prefix `ticket` |
| `WallClock`, `Randomness` | Traits, with one implementation each for the real thing. Tests supply their own |
| `Refused`, `JournalError` | Errors that say what to do |
| `replay` | Rebuilds a memory from a journal, with no actor |

`Form` can't take an engram that was already associated with a settlement by hand, because that can't be read back out of a `NewEngram` and so couldn't be recorded. It takes a ticket instead.

## Tests

- The conversations of `engram-sim`, played through the actor, give the same changes as the crate called directly.
- A journal cut off at any byte opens, and holds exactly the calls that were completely written.
- Callers that all send at once: whatever order they arrive in, replay gives the same memory.
- A supervised actor that stops comes back with the same memory and its open tickets.
- Each row of the ticket table.
- After `Forget`, the words are not in the file.
- A journal recorded on one machine is kept in the repository and opened on Linux and macOS.
- Everything recorded reads back exactly, for generated values.
- The code was broken on purpose in 12 ways, one at a time. The tests caught 11. The other removes the step that closes the journal before a supervisor hears that the actor stopped. It only matters when the next actor starts within that moment, so no test triggers it. The step is there because acton-reactive tells the supervisor before it drops the actor's state.

## What a restart costs

Measured on 2026-12-28 with [`restart_time`](../../crates/engram-actor/examples/restart_time.rs), a release build on a 4-core x86-64 Linux virtual machine, one run each. Every turn adds activity, wakes, settles and forms an engram of five traces, with made-up embeddings of 1,024 numbers.

| Turns | Time for each turn | Journal | Time to come back |
|---|---|---|---|
| 250 | 4.9 ms | 8.5 MB | 0.6 s |
| 1,000 | 10.2 ms | 33.9 MB | 7.4 s |
| 2,000 | 12.1 ms | 67.9 MB | 16.7 s |

That is fine for experiments and for a memory that is still small. One in daily use needs a saved copy of its state, so that only the calls since then are replayed.
