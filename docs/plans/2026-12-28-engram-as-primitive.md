# Plan: the engram as the primitive

This replaces the rules and types in [the first plan](2026-12-28-acton-engram.md). The two crates and their purposes stay the same, and so do fading, credit, missed chances, end dates and the two clocks.

An engram is a remembered pattern of associations, dormant until something triggers it back into existence. The first version of the crate stored experiences as lists of pieces and found them by similarity alone. Associations weren't in it. Now they are what it is made of.

## The words

| Word | Meaning |
|---|---|
| Trace | A short text, what it costs, the cues that can trigger it, and how alive it is |
| Engram | A gist and one or more details. Each is a trace, and each is associated with every other |
| Association | A link between two traces, with its own strength. It can cross from one engram to another |
| Dormant | Held in memory. Its text can't be read |
| Woken | Triggered back into existence by a cue, directly or through associations |
| Silent | A detail that has lost its words and kept its cues |
| Settling | Letting what woke go dormant again, changed by its use |

## Rules

1. **Waking.** A trace's match is the similarity between the cue and the closest of its own cues, turned into a probability. Waking then spreads along associations for up to `hops` steps. A trace takes its best route: its own match, or another trace's match multiplied by the strength of every association on the way. **Changed on 2026-12-29:** the similarity first becomes a standing, which is how far it lies above the average of the cue's best matches, counted in spreads. In a small memory, that average leans on what is usual for the embedding model. **Changed again on 2026-12-29:** a trace has one cue for what it says, and any number of situations in which it matters, each with a weight. Situations are judged against each other and not against what traces say. A situation that is like the cue is one more reason for its trace to wake, worth its own chance times its weight, and reasons add up as independent chances do. All this comes before waking spreads. `Memory::weigh_situation` adds, reweights and removes situations at any time, for a caller that looks back over the memory in the background.
2. **Why the best route and not the sum.** (**Changed on 2026-12-29**, see below.) Two associated traces would echo each other, and a large engram would wake itself from nothing. With the best route, nothing ever wakes more than the best match. The cost is that several weak hints don't add up. That can be tried later. **Changed on 2026-12-29:** reasons to wake now add up, as independent chances do: a trace stays asleep only if its own match and all its neighbors leave it asleep. A trace passes on at most `passed_on` of its waking, shared among its associations by their strength, so one with many associations can't wake everything. Nothing can become more than certain or wake from nothing, so an echo stays bounded. On conversations that weren't used to choose the settings, this found about a point more than the best route ([scores](../../experiments/2026-12-29-second-shape/neurons/README.md)).
3. **Ease.** The odds are then multiplied by `strength^ease`. At 0, strength only decides when a trace fades.
4. **Choosing.** Traces are chosen by probability ÷ tokens^thrift, within the budget. With thrift 1, that is the probability that each token buys, and with 0 the likeliest traces come first whatever they cost. Until the same day it was always 1. An engram that wakes always shows its gist, which is paid for once. A gist can wake alone. **Changed on 2026-12-29:** a gist is chosen like any other trace, and a detail can wake without it, because [the test](../../experiments/2026-12-28-associations/result.md) showed what paying for gists costs. Later that day, gists were put last: they get the tokens that details leave, unless a gist is all that is left of its engram.
5. **Settling.** Each woken trace gets a verdict: unchecked, used or unused. Unchecked traces earn their probability. Credit makes traces stronger. Two traces that earned credit together become associated, or more strongly so, in proportion to the product of their credits. A new engram can be formed alongside what was just settled, which associates its gist with each trace that helped.
6. **Fading.** Traces and associations fade in the same way, each with its own settings. An association has the viscosity of its more viscous end, so the way to a trace isn't lost before the trace is.
7. **Silence.** A detail that fades loses its words for good. Its cues stay for as long as the engram does, and they can still wake the rest.
8. **Ending.** An engram ends when all its details are silent and its gist is too faint. Its associations end with it. Memory stays bounded.
9. **Switching parts off.** Every part above has a setting that turns it off, so that each can be measured by itself.

## What the compiler enforces

| Rule | How |
|---|---|
| An engram associates at least two traces | `NewEngram::new` takes a gist and a detail |
| A gist always has words | Only the type for a detail has a silent form |
| A gist has no end date | Only `NewDetail` can hold one, and a gist is a `NewTrace` |
| An association inside an engram can't lead outside it | Its ends are trace numbers, not full IDs |
| What is dormant can't be read | No method returns text except on `Woken`. `Debug` on `Memory` prints none |
| Only what woke can earn credit | Verdicts are given on `Woken`, which only `Memory::wake` can make |
| Nothing is credited twice for one waking | `Memory::settle` takes `Woken` by value, and it has no `Clone` |
| A memory has one owner | `Memory` has no `Clone` |
| Nothing hides a clock or randomness | The crate is `no_std`, and both are arguments |

[`guarantees.rs`](../../crates/acton-engram/src/guarantees.rs) holds a test for each rule that a caller could break. Every use that must not compile stands beside the closest use that must, and names the compiler error it has to fail with.

The compiler can't check these, so the crate returns errors: clocks that go back, embeddings of the wrong length, end dates in the past, more than 63 details, and settling in the wrong memory. Nothing can check whether a detail is true, or whether the caller's cues and token counts are right.

## Who owns a memory

`Memory` is plain synchronous Rust, and `Send`. What it returns borrows nothing from it. An actor can therefore own one, in a crate of its own on top of acton-reactive: one actor for each memory, which supplies the clock and the randomness. The primitive itself has no actors inside, because messages that arrive in another order would change what is remembered.

Messages in acton-reactive 12 must be cloneable (`ActonMessage: DynClone + Any + Send + Sync + Debug`), and `Woken` isn't. The actor will keep it, send the text out, and hand out a ticket that settles it once.

## Saving a memory

A memory has to survive a restart. `Memory::save` copies it into a `SavedMemory`, which is bytes, and `Memory::load` makes it again. The crate still opens no files: the caller keeps the bytes.

| Rule | How it is kept |
|---|---|
| A loaded memory behaves exactly like the one that was saved | Every number is kept as its exact bits. The simulator saves and loads after every call, also between a waking and its settling, and must get the same run |
| Nothing in the bytes is trusted | The version comes first and a checksum last. The checksum finds accidents, not forgeries, so the contents are checked too, and the error says what is wrong |
| Old saves are never misread | A save in another form is refused by its version. A recorded save must keep loading, and every machine must write the same bytes |
| `SavedMemory` doesn't show text | It has no function that returns a trace, and printing it shows only its length |

Three things to know:

- **The bytes hold text, and they aren't encrypted.** That dormant text can't be read is a rule about the crate's functions. Someone who opens the file can read it.
- **Loading can make a second owner.** Loading the same bytes twice gives two memories with one ID, and what woke in one can be settled in the other. The caller has to let go of the old one.
- **What is awake isn't part of a memory.** A `Woken` belongs to the caller, and `Memory::save` leaves it out.

A caller with several conversations may never have a moment with nothing awake. `Memory::save_with` therefore saves a memory together with any `Woken` and `Settled` that came from it, and `Memory::load_with` gives all of them back in the same order.

| Rule | How it is kept |
|---|---|
| Within one memory, a waking still settles at most once | What was awake can only be loaded together with a memory of its own, never into one that is in use |
| Nothing awake is lost by accident | `Memory::load` refuses bytes that hold something awake |
| Words that were forgotten stay forgotten | The words of what is awake aren't saved. They are read from the memory, and a trace that has lost its words comes back as `[forgotten]`. Settling skips it, as it did before |
| It settles exactly as it would have | The simulator saves and loads between every waking and its settling, and between every settling and what forms alongside it |

The list of changes in a `Settled` isn't saved. It is a report that the caller has had, and it can be thousands of lines long.

An embedding of 1,024 numbers takes 4 KB, so embeddings make up most of a save. Silent details keep theirs. Forgetting an engram removes its text and its embeddings from the next save.

## Checks

- Behavior tests for each rule, including the case that similarity alone can't solve: a cue about a restaurant brings back an allergy that was learned at a dinner.
- A second model in `engram-sim`, which shares no code with the memory. It keeps one list of associations, follows routes backward from each trace, and works with half-lives. It accounts for every reported change in order, and checks each strength, probability and moment, and that nothing likely enough and affordable was left out.
- Each simulated seed is played twice, again with a save and a load after every call, and again with an hourly heartbeat.
- Two fingerprints of long runs, compared between Linux on x86-64 and macOS on ARM.
