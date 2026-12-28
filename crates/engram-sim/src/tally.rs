use std::fmt;
use std::ops::Add;

use acton_engram::{Change, TokenCount};

use crate::run::Run;

/// What happened in one or more runs, counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    /// Messages, each of which woke the memory once.
    pub messages: usize,
    /// Engrams that formed.
    pub formed: usize,
    /// Traces that earned credit, counting each time.
    pub strengthened: usize,
    /// Missed chances that weakened a trace.
    pub weakened: usize,
    /// Pairs of traces that became associated through use.
    pub associated: usize,
    /// Pairs that were used together again.
    pub reassociated: usize,
    /// Associations that faded, not counting those that went with an engram.
    pub dissociated: usize,
    /// Details that fell silent.
    pub silenced: usize,
    /// Engrams that faded to the end.
    pub ended: usize,
    /// Engrams that were replaced or forgotten.
    pub removed: usize,
    /// The most tokens that any waking spent.
    pub most_tokens: TokenCount,
}

impl Tally {
    /// Counts what happened in a run.
    #[must_use]
    pub fn of(run: &Run) -> Self {
        let wakings = run.wakings().map(|seen| Self {
            messages: 1,
            most_tokens: seen.tokens,
            ..Self::default()
        });
        run.changes()
            .map(Self::of_change)
            .chain(wakings)
            .fold(Self::default(), Add::add)
    }

    fn of_change(change: &Change) -> Self {
        let mut tally = Self::default();
        match change {
            Change::Formed { .. } => tally.formed = 1,
            Change::Strengthened { .. } => tally.strengthened = 1,
            Change::Weakened { .. } => tally.weakened = 1,
            Change::Associated { .. } => tally.associated = 1,
            Change::Reassociated { .. } => tally.reassociated = 1,
            Change::Dissociated { .. } => tally.dissociated = 1,
            Change::Silenced { .. } => tally.silenced = 1,
            Change::Ended { .. } => tally.ended = 1,
            Change::Superseded { .. } | Change::Forgotten { .. } => tally.removed = 1,
            _ => {}
        }
        tally
    }
}

impl Add for Tally {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            messages: self.messages + other.messages,
            formed: self.formed + other.formed,
            strengthened: self.strengthened + other.strengthened,
            weakened: self.weakened + other.weakened,
            associated: self.associated + other.associated,
            reassociated: self.reassociated + other.reassociated,
            dissociated: self.dissociated + other.dissociated,
            silenced: self.silenced + other.silenced,
            ended: self.ended + other.ended,
            removed: self.removed + other.removed,
            most_tokens: self.most_tokens.max(other.most_tokens),
        }
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "messages               {}", self.messages)?;
        writeln!(f, "engrams formed         {}", self.formed)?;
        writeln!(f, "traces strengthened    {}", self.strengthened)?;
        writeln!(f, "missed chances         {}", self.weakened)?;
        writeln!(f, "associated by use      {}", self.associated)?;
        writeln!(f, "associated again       {}", self.reassociated)?;
        writeln!(f, "associations faded     {}", self.dissociated)?;
        writeln!(f, "details fallen silent  {}", self.silenced)?;
        writeln!(f, "engrams ended          {}", self.ended)?;
        writeln!(f, "replaced or forgotten  {}", self.removed)?;
        write!(f, "largest waking         {}", self.most_tokens)
    }
}
