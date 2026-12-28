# Plan: `acton-engram` and its simulations

> **Replaced in part** on 2026-12-28 by [the engram as the primitive](2026-12-28-engram-as-primitive.md). The rules for fading, credit, missed chances and end dates still hold. Experiences and pieces are now engrams and traces, and recall is now waking and settling.

Engram is a memory for AI agents that forgets details piece by piece and lets the model rebuild what matters. An old memory then costs fewer tokens before it disappears. This plan covers the memory itself and the simulations that check it.

## What gets built

| Crate | Purpose |
|---|---|
| `crates/acton-engram` | The memory. `no_std`, with no clock, randomness, files or model calls. |
| `crates/engram-sim` | A simulated clock, a seeded generator, and the checks that drive the memory. |

The experiment stays the root package. Its source, dependencies and `task` commands don't change.

## Rules for the memory

1. Time, activity and random bytes are arguments. The same calls always give the same changes, including IDs.
2. An experience is a gist and one or more pieces. Each piece fades separately. The gist lasts as long as any piece.
3. Pieces fade with activity, a running total that the caller keeps. `strength = ceiling × e^(−age^curve)`, where age goes up by `activity ÷ (fade activity × viscosity)`. A curve of 1 is a plain exponential. A piece is gone once its strength reaches the floor. The memory doesn't care what one unit is, so callers can count messages or tokens without a change here.
4. Credit from 0 to 1 adds `boost × credit × (1 − strength ÷ ceiling) ÷ (1 + recent credit ÷ boost_halves_at)`. Recent credit fades too. Age is always worked out from strength, so credit moves a piece back along the curve and never restarts it. A piece in constant use never fades. Credit never brings a piece's end closer, and zero credit changes nothing.
5. A missed chance ages a piece as if extra activity had gone by. A setting says how much, and 0 turns it off.
6. End dates go by real time and always win. Credit can't move a piece past one. Between two calls, time is taken to pass before activity goes up.
7. A call that returns an error changes nothing.
8. Changes carry IDs and moments, never text.
9. Recall reads. It never strengthens, and it never spends more than its token budget.

## Types

One newtype per file under `types/`, each checked when it is built, each with its own error.

| Type | Holds | Valid when |
|---|---|---|
| `Time` | Unix milliseconds | It fits the 48 bits a UUIDv7 has for time |
| `Activity` | A running total, or an amount | Finite and at least 0 |
| `ExperienceId` | `MagicTypeId`, prefix `engram` | The prefix matches |
| `PieceNumber`, `PieceId` | A piece's place in its experience | Always |
| `RandomBytes` | Ten bytes for an ID | Always |
| `MemoryText` | A gist or a piece | It isn't blank |
| `Embedding`, `EmbeddingLength` | What a text means, as numbers | Finite, not all zero; length above zero |
| `TokenCount` | A cost or a budget | Always |
| `Viscosity` | How slowly a piece fades | Finite and above 0 |
| `Strength` | How alive a piece is | Finite and at least 0 |
| `Curve` | The power on age | From 0.1 to 10 |
| `CreditTotal` | Credit added up over several uses | Finite and at least 0 |
| `Probability`, `Credit`, `MissedChance` | Chance of being needed; share of the boost; chance to help not taken | From 0 to 1 |

`Rules` checks and joins `FadeSettings` (fade activity, curve, floor, boost, the recent credit that halves it, ceiling) and `MatchSettings` (slope, middle, lowest probability, embedding length). `Now` joins a time and an activity, and neither may go back between calls. Rules have no defaults, because no setting has been measured yet.

## Functions

```rust
impl Engram {
    pub const fn new(rules: Rules) -> Self;
    pub fn remember(&mut self, now: Now, random: RandomBytes, new: NewExperience) -> Result<Vec<Change>, EngramError>;
    pub fn recall(&self, now: Now, cue: &Embedding, budget: TokenCount) -> Result<Vec<Recalled>, EngramError>;
    pub fn reinforce(&mut self, now: Now, credit: &[(PieceId, Credit)]) -> Result<Vec<Change>, EngramError>;
    pub fn weaken(&mut self, now: Now, missed: &[(PieceId, MissedChance)]) -> Result<Vec<Change>, EngramError>;
    pub fn forget(&mut self, now: Now, id: &ExperienceId) -> Result<Vec<Change>, EngramError>;
    pub fn fade(&mut self, now: Now) -> Result<Vec<Change>, EngramError>;
    pub fn next_end_date(&self) -> Option<Time>;
    pub fn next_faint(&self) -> Option<Activity>;
}
```

The decisions are pure functions in private modules: `fading` (strength at an activity, how much is left), `matching` (similarity to probability) and `selection` (what fits the budget). `Engram` applies them.

## Tests

- **Unit tests** beside each type and pure function, with property tests where a rule covers every input.
- **Behavior tests** in `crates/acton-engram/tests`, using only the public functions.
- **Simulations** in `engram-sim`, over many seeds. A failure names its seed:
  1. The same seed gives the same run.
  2. A heartbeat, which moves time but not activity, gives the same run as no heartbeat.
  3. A second, separately written model of fading agrees on when every piece ends, on curves below, at and above 1.
  4. Replaying the changes gives exactly the pieces that are alive.
  5. Recall stays within budget and never returns something gone.
- **No standard library:** build for `thumbv7em-none-eabihf`.

## Version

Both crates start at 0.1.0. The experiment stays at 0.1.0 because its source doesn't change.

## Not in this plan

Model runs, the acton-ai feature, saving and loading memories, and picking a license. `publish = false` stays until the license is chosen.
