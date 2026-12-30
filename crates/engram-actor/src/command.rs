use acton_engram::{Embedding, EngramId, NewEngram, Probability, RandomBytes, TokenCount, TraceId};

use crate::messages::Settle;
use crate::types::Ticket;

/// A call to a memory, with everything unpredictable already in it.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Wake {
        ticket: Ticket,
        cue: Embedding,
        budget: TokenCount,
    },
    Settle(Settle),
    Form {
        random: RandomBytes,
        engram: Box<NewEngram>,
        alongside: Option<Ticket>,
    },
    WeighSituation {
        trace: TraceId,
        situation: Embedding,
        weight: Probability,
    },
    Forget {
        id: EngramId,
    },
    MakeRoom {
        room: TokenCount,
    },
    Advance,
}
