use acton_engram::{
    EngramId, Probability, Strength, TokenCount, TraceId, Woken, WokenEngram, WokenTrace,
};

/// What a run remembers of a [`Woken`], which can't be copied and is used up
/// when it is settled.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// The engrams that woke.
    pub engrams: Vec<SeenEngram>,
    /// What they cost together.
    pub tokens: TokenCount,
}

/// One engram that woke.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenEngram {
    /// The engram.
    pub id: EngramId,
    /// Its gist, if that woke.
    pub gist: Option<SeenTrace>,
    /// The details that woke.
    pub details: Vec<SeenTrace>,
    /// How many details had no words left.
    pub silent: u16,
    /// How many details had words but weren't shown.
    pub left_out: u16,
    /// What it cost.
    pub tokens: TokenCount,
}

/// One trace that woke.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenTrace {
    /// The trace.
    pub id: TraceId,
    /// How likely it was to be needed.
    pub probability: Probability,
    /// How strong it was.
    pub strength: Strength,
}

impl SeenEngram {
    /// Lists the gist, if it woke, and then the details.
    pub fn traces(&self) -> impl Iterator<Item = &SeenTrace> {
        self.gist.iter().chain(&self.details)
    }
}

impl From<&Woken> for Seen {
    fn from(woken: &Woken) -> Self {
        Self {
            engrams: woken.engrams().iter().map(SeenEngram::from).collect(),
            tokens: woken.tokens(),
        }
    }
}

impl From<&WokenEngram> for SeenEngram {
    fn from(woken: &WokenEngram) -> Self {
        Self {
            id: woken.id.clone(),
            gist: woken.gist.as_ref().map(SeenTrace::from),
            details: woken.details.iter().map(SeenTrace::from).collect(),
            silent: woken.silent,
            left_out: woken.left_out,
            tokens: woken.tokens,
        }
    }
}

impl From<&WokenTrace> for SeenTrace {
    fn from(woken: &WokenTrace) -> Self {
        Self {
            id: woken.id().clone(),
            probability: woken.probability(),
            strength: woken.strength(),
        }
    }
}
