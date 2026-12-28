# Plan: `acton-engram` and its simulations

Engram is a memory for AI agents that forgets details piece by piece and lets the model rebuild what matters. An old memory then costs fewer tokens before it disappears. This plan covers the memory itself and the simulations that check it.

## What gets built

| Crate | Purpose |
|---|---|
| `crates/acton-engram` | The memory. `no_std`, with no clock, randomness, files or model calls. |
| `crates/engram-sim` | A simulated clock, a seeded generator, and the checks that drive the memory. |

The experiment stays the root package. Its source, dependencies and `task` commands don't change.

## Rules for the memory

1. Time and random bytes are arguments. The same calls always give the same changes, including IDs.
2. An experience is a gist and one or more pieces. Each piece fades separately. The gist lasts as long as any piece.
3. `strength now = strength then × e^(−elapsed ÷ (fade time × viscosity))`. A piece is gone at the first millisecond its strength is at or below the floor.
4. Credit from 0 to 1 adds `boost × credit`, up to a ceiling. Credit never brings a piece's end closer, and zero credit changes nothing.
5. An end date always wins. Credit can't move a piece past it.
6. A call that returns an error changes nothing.
7. Changes carry IDs and times, never text.
8. Recall reads. It never strengthens, and it never spends more than its token budget.

## Types

One newtype per file under `types/`, each checked when it is built, each with its own error.

| Type | Holds | Valid when |
|---|---|---|
| `Time` | Unix milliseconds | It fits the 48 bits a UUIDv7 has for time |
| `ExperienceId` | `MagicTypeId`, prefix `engram` | The prefix matches |
| `PieceNumber`, `PieceId` | A piece's place in its experience | Always |
| `RandomBytes` | Ten bytes for an ID | Always |
| `MemoryText` | A gist or a piece | It isn't blank |
| `Embedding`, `EmbeddingLength` | What a text means, as numbers | Finite, not all zero; length above zero |
| `TokenCount` | A cost or a budget | Always |
| `Viscosity` | How slowly a piece fades | Finite and above 0 |
| `Strength` | How alive a piece is | Finite and at least 0 |
| `Probability`, `Credit` | Chance of being needed; share of the boost | From 0 to 1 |

`Rules` checks and joins `FadeSettings` (fade time, floor, boost, ceiling) and `MatchSettings` (slope, middle, lowest probability, embedding length). Neither has a default, because no setting has been measured yet.

## Functions

```rust
impl Engram {
    pub const fn new(rules: Rules) -> Self;
    pub fn remember(&mut self, now: Time, random: RandomBytes, new: NewExperience) -> Result<Vec<Change>, EngramError>;
    pub fn recall(&self, now: Time, cue: &Embedding, budget: TokenCount) -> Result<Vec<Recalled>, EngramError>;
    pub fn reinforce(&mut self, now: Time, credit: &[(PieceId, Credit)]) -> Result<Vec<Change>, EngramError>;
    pub fn forget(&mut self, now: Time, id: &ExperienceId) -> Result<Vec<Change>, EngramError>;
    pub fn fade(&mut self, now: Time) -> Result<Vec<Change>, EngramError>;
    pub fn next_fade(&self) -> Option<Time>;
}
```

The decisions are pure functions in private modules: `fading` (strength over time, when a piece ends), `matching` (similarity to probability) and `selection` (what fits the budget). `Engram` applies them.

## Tests

- **Unit tests** beside each type and pure function, with property tests where a rule covers every input.
- **Behavior tests** in `crates/acton-engram/tests`, using only the public functions.
- **Simulations** in `engram-sim`, over many seeds. A failure names its seed:
  1. The same seed gives the same run.
  2. A heartbeat gives the same run as no heartbeat.
  3. A second, separately written model of fading agrees on when every piece ends.
  4. Replaying the changes gives exactly the pieces that are alive.
  5. Recall stays within budget and never returns something gone.
- **No standard library:** build for `thumbv7em-none-eabihf`.

## Version

Both crates start at 0.1.0. The experiment stays at 0.1.0 because its source doesn't change.

## Not in this plan

Model runs, the acton-ai feature, saving and loading memories, a separate activity clock for fading, and picking a license. `publish = false` stays until the license is chosen.
