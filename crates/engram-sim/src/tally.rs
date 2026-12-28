use std::fmt;
use std::ops::Add;

use acton_engram::{Change, TokenCount};

use crate::run::Run;

/// What happened in one or more runs, counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    /// Messages, each of which recalled once.
    pub messages: usize,
    /// Experiences that formed.
    pub formed: usize,
    /// Pieces that earned credit, counting each time.
    pub reinforced: usize,
    /// Missed chances that weakened a piece.
    pub weakened: usize,
    /// Pieces that faded.
    pub faded: usize,
    /// Experiences that were replaced or forgotten.
    pub removed: usize,
    /// The most tokens that any recall spent.
    pub most_tokens: TokenCount,
}

impl Tally {
    /// Counts what happened in a run.
    #[must_use]
    pub fn of(run: &Run) -> Self {
        let recalls = run.recalls().map(|found| Self {
            messages: 1,
            most_tokens: found.iter().fold(TokenCount::ZERO, |total, experience| {
                total.saturating_add(experience.tokens)
            }),
            ..Self::default()
        });
        run.changes()
            .map(Self::of_change)
            .chain(recalls)
            .fold(Self::default(), Add::add)
    }

    fn of_change(change: &Change) -> Self {
        let mut tally = Self::default();
        match change {
            Change::Formed { .. } => tally.formed = 1,
            Change::Reinforced { .. } => tally.reinforced = 1,
            Change::Weakened { .. } => tally.weakened = 1,
            Change::PieceFaded { .. } => tally.faded = 1,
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
            reinforced: self.reinforced + other.reinforced,
            weakened: self.weakened + other.weakened,
            faded: self.faded + other.faded,
            removed: self.removed + other.removed,
            most_tokens: self.most_tokens.max(other.most_tokens),
        }
    }
}

impl fmt::Display for Tally {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "messages               {}", self.messages)?;
        writeln!(f, "experiences formed     {}", self.formed)?;
        writeln!(f, "pieces strengthened    {}", self.reinforced)?;
        writeln!(f, "missed chances         {}", self.weakened)?;
        writeln!(f, "pieces faded           {}", self.faded)?;
        writeln!(f, "replaced or forgotten  {}", self.removed)?;
        write!(f, "largest recall         {}", self.most_tokens)
    }
}
