//! What a memory's actor can be told. Every message gets exactly one reply.

use std::fmt;

use acton_engram::{
    Activity, Embedding, EngramId, NewEngram, Probability, TokenCount, TraceId, Verdict,
};
use acton_reactive::prelude::Request;

use crate::error::Refused;
use crate::journal::EngramRecord;
use crate::replies::{Awake, Changes, Formed, Settlement};
use crate::types::Ticket;

/// Wakes the traces most likely to be needed for a cue.
#[derive(Debug, Clone, PartialEq)]
pub struct Wake {
    /// The embedding of what is going on.
    pub cue: Embedding,
    /// The most that the woken text may cost.
    pub budget: TokenCount,
}

impl Request for Wake {
    type Response = Result<Awake, Refused>;
}

/// Lets what woke go dormant again, changed by its use.
///
/// Dropping a ticket instead leaves the memory as it was.
#[derive(Debug, Clone, PartialEq)]
pub struct Settle {
    /// The ticket that came with what woke.
    pub ticket: Ticket,
    /// What the woken traces turned out to be worth. Leave out those that
    /// nobody checked. If a trace is here twice, the last verdict counts.
    pub verdicts: Vec<(TraceId, Verdict)>,
    /// What the traces that helped learn, if that isn't the cue that woke them.
    /// It is for something that is told again; see
    /// [`Memory::settle_in`](acton_engram::Memory::settle_in).
    pub situation: Option<Embedding>,
}

impl Settle {
    /// Settles with no verdicts, so that every trace earns its probability.
    #[must_use]
    pub const fn unchecked(ticket: Ticket) -> Self {
        Self {
            ticket,
            verdicts: Vec::new(),
            situation: None,
        }
    }
}

impl Request for Settle {
    type Response = Result<Settlement, Refused>;
}

/// Forms an engram.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub(crate) engram: Box<NewEngram>,
    pub(crate) alongside: Option<Ticket>,
}

impl Form {
    /// Asks for an engram to be formed.
    ///
    /// # Errors
    ///
    /// Returns [`AlreadyAlongside`] if [`NewEngram::alongside`] was called on
    /// it. The journal couldn't record that. Use [`Form::alongside`] instead.
    pub fn new(engram: NewEngram) -> Result<Self, AlreadyAlongside> {
        if EngramRecord::from(&engram).read().as_ref() == Ok(&engram) {
            Ok(Self {
                engram: Box::new(engram),
                alongside: None,
            })
        } else {
            Err(AlreadyAlongside)
        }
    }

    /// Associates the engram with what helped in a waking that has been
    /// settled.
    #[must_use]
    pub fn alongside(mut self, ticket: Ticket) -> Self {
        self.alongside = Some(ticket);
        self
    }
}

impl Request for Form {
    type Response = Result<Formed, Refused>;
}

/// The error for an engram that was already associated with a settlement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyAlongside;

impl fmt::Display for AlreadyAlongside {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "this engram is already associated with a settlement; leave that out, and pass the ticket to Form::alongside",
        )
    }
}

impl std::error::Error for AlreadyAlongside {}

/// Sets how much a trace matters in a situation, after it formed.
///
/// This is what a model that looks back over a memory in the background sends,
/// much as people are thought to do in their sleep. Each one is a line in the
/// journal, with the whole embedding in it.
#[derive(Debug, Clone, PartialEq)]
pub struct WeighSituation {
    /// The trace. It isn't an error if its engram is already gone.
    pub trace: TraceId,
    /// What the situation sounds like.
    pub situation: Embedding,
    /// The chance that the trace is needed when the situation comes up. It
    /// replaces the weight that the same situation had before, and 0 removes the
    /// situation.
    pub weight: Probability,
}

impl Request for WeighSituation {
    type Response = Result<Changes, Refused>;
}

/// Removes a whole engram, and its words from the journal.
///
/// Its cues stay in the journal, because what happened earlier can't be
/// replayed without them. This rewrites the journal, so it takes longer the
/// longer the journal is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Forget {
    /// The engram. It isn't an error if it is already gone.
    pub id: EngramId,
}

impl Request for Forget {
    type Response = Result<Changes, Refused>;
}

/// Makes the memory forget until its words cost no more than this.
///
/// Details go one by one, the ones that would become too faint first before the
/// others, as [`Memory::make_room`](acton_engram::Memory::make_room) describes.
/// Send it when the memory has grown past the size that you allow it, for
/// example after forming an engram. As with other fading, the words can stay in
/// the journal for a while.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MakeRoom {
    /// What the words may cost together, gists included.
    pub room: TokenCount,
}

impl Request for MakeRoom {
    type Response = Result<Changes, Refused>;
}

/// Says that more has happened, and carries out the fading up to now.
///
/// The actor keeps the total, because several agents can share a memory. Report
/// each bit of activity once. With [`Activity::NONE`] it only checks end dates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advance {
    /// How much has happened since the last report, such as the tokens in a
    /// message.
    pub by: Activity,
}

impl Request for Advance {
    type Response = Result<Changes, Refused>;
}
