use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use acton_engram::Rules;

use crate::senses::{ComputerClock, ComputerRandomness, Randomness, WallClock};

/// What a memory is made with, and keeps for good.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// How the memory wakes and fades.
    pub rules: Rules,
    /// The most tickets to keep, settled ones included. When there are more,
    /// the oldest is dropped. What woke for a ticket is held in working memory
    /// for as long as the ticket is kept.
    pub most_tickets: NonZeroUsize,
    /// How much of what the memory was told stays on the disk.
    pub history: History,
}

/// How much of what a memory was told stays in its journal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum History {
    /// Every call, for good. The journal repeats the whole life of the memory,
    /// which an experiment needs. It only grows, opening it takes longer every
    /// time, and the embeddings of what was forgotten stay in it.
    Everything,
    /// The newest calls, and before them a copy of the memory that all the
    /// others led to. This is for a memory in daily use.
    Newest {
        /// How many calls to collect before they are replaced by a new copy.
        /// Fewer make a restart faster. Each copy writes the whole memory to the
        /// disk again, so more of them make the calls slower.
        calls: NonZeroUsize,
    },
}

/// Where one memory lives, and what its actor needs to run it.
///
/// Give every memory a path of its own. Only one actor can use a path at a
/// time, also across processes.
#[derive(Debug, Clone)]
pub struct Home {
    path: PathBuf,
    settings: Settings,
    clock: Arc<dyn WallClock>,
    randomness: Arc<dyn Randomness>,
}

impl Home {
    /// Describes a memory whose journal is at `path`, in a folder that exists.
    ///
    /// If there is no journal yet, the first message to the actor makes one. If
    /// there is, `settings` must be those it was made with. A lock and, now and
    /// then, a temporary file are kept beside it, with `.lock` and `.new` added
    /// to its name.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>, settings: Settings) -> Self {
        Self {
            path: path.into(),
            settings,
            clock: Arc::new(ComputerClock),
            randomness: Arc::new(ComputerRandomness),
        }
    }

    /// Replaces the computer's clock, for a test or a simulation.
    #[must_use]
    pub fn with_clock(mut self, clock: impl WallClock + 'static) -> Self {
        self.clock = Arc::new(clock);
        self
    }

    /// Replaces the computer's random bytes, for a test or a simulation.
    #[must_use]
    pub fn with_randomness(mut self, randomness: impl Randomness + 'static) -> Self {
        self.randomness = Arc::new(randomness);
        self
    }

    /// Returns where the journal is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the settings.
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    pub(crate) fn clock(&self) -> &dyn WallClock {
        &*self.clock
    }

    pub(crate) fn randomness(&self) -> &dyn Randomness {
        &*self.randomness
    }
}
