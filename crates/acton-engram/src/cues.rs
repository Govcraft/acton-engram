use alloc::vec::Vec;

use crate::types::Embedding;

/// What can trigger a trace. There is always at least one cue.
#[derive(Debug, Clone, PartialEq)]
pub struct Cues {
    first: Embedding,
    more: Vec<Embedding>,
}

impl Cues {
    pub const fn new(first: Embedding) -> Self {
        Self {
            first,
            more: Vec::new(),
        }
    }

    pub fn add(&mut self, cue: Embedding) {
        self.more.push(cue);
    }

    pub fn iter(&self) -> impl Iterator<Item = &Embedding> {
        core::iter::once(&self.first).chain(&self.more)
    }
}
