//! What a memory's actor answers with.

use acton_engram::{
    Change, Credit, EngramId, MemoryText, Probability, Settled, Strength, Time, TokenCount,
    TraceId, Woken, WokenEngram, WokenTrace,
};

use crate::types::Ticket;

/// What happened to the memory, in order.
pub type Changes = Vec<Change>;

/// A copy of what woke, and the ticket to settle it with.
#[derive(Debug, Clone, PartialEq)]
pub struct Awake {
    /// Pass this to [`Settle`](crate::Settle) once it is known what helped.
    pub ticket: Ticket,
    /// The engrams that woke, oldest first.
    pub engrams: Vec<AwakeEngram>,
    /// What all the woken text costs together.
    pub tokens: TokenCount,
}

impl Awake {
    pub(crate) fn new(ticket: Ticket, woken: &Woken) -> Self {
        Self {
            ticket,
            engrams: woken.engrams().iter().map(AwakeEngram::from).collect(),
            tokens: woken.tokens(),
        }
    }

    /// Lists every woken trace. A gist comes before the details of its engram.
    pub fn traces(&self) -> impl Iterator<Item = &AwakeTrace> {
        self.engrams
            .iter()
            .flat_map(|engram| engram.gist.iter().chain(&engram.details))
    }
}

/// What woke of one engram, as far as the budget allowed.
///
/// Tell the model that a missing detail is an answer in itself, and never save
/// what it rebuilds as the memory.
#[derive(Debug, Clone, PartialEq)]
pub struct AwakeEngram {
    /// The engram.
    pub id: EngramId,
    /// When it formed.
    pub formed_at: Time,
    /// What it was about, if that woke. A detail can wake without it.
    pub gist: Option<AwakeTrace>,
    /// The details that woke, in their original order.
    pub details: Vec<AwakeTrace>,
    /// How many of its details have lost their words for good.
    pub silent: u16,
    /// How many of its details still have words but didn't wake.
    pub left_out: u16,
    /// What all that woke of it costs together.
    pub tokens: TokenCount,
}

impl From<&WokenEngram> for AwakeEngram {
    fn from(woken: &WokenEngram) -> Self {
        Self {
            id: woken.id.clone(),
            formed_at: woken.formed_at,
            gist: woken.gist.as_ref().map(AwakeTrace::from),
            details: woken.details.iter().map(AwakeTrace::from).collect(),
            silent: woken.silent,
            left_out: woken.left_out,
            tokens: woken.tokens,
        }
    }
}

/// One woken trace.
#[derive(Debug, Clone, PartialEq)]
pub struct AwakeTrace {
    /// Which trace this is.
    pub id: TraceId,
    /// What it says.
    pub text: MemoryText,
    /// How likely it was to be needed when it woke.
    pub probability: Probability,
    /// How strong it was when it woke.
    pub strength: Strength,
}

impl From<&WokenTrace> for AwakeTrace {
    fn from(woken: &WokenTrace) -> Self {
        Self {
            id: woken.id().clone(),
            text: woken.text().clone(),
            probability: woken.probability(),
            strength: woken.strength(),
        }
    }
}

/// What came of settling a ticket.
#[derive(Debug, Clone, PartialEq)]
pub struct Settlement {
    /// What happened to the memory, in order.
    pub changes: Changes,
    /// The traces that earned credit, and how much.
    pub used: Vec<(TraceId, Credit)>,
}

impl From<&Settled> for Settlement {
    fn from(settled: &Settled) -> Self {
        Self {
            changes: settled.changes().to_vec(),
            used: settled
                .used()
                .map(|(trace, credit)| (trace.clone(), credit))
                .collect(),
        }
    }
}

/// What came of forming an engram.
#[derive(Debug, Clone, PartialEq)]
pub struct Formed {
    /// The new engram.
    pub id: EngramId,
    /// What happened to the memory, in order.
    pub changes: Changes,
}
