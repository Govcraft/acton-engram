use acton_engram::{Embedding, EngramId, NewEngram, RandomBytes, TokenCount};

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
    Forget {
        id: EngramId,
    },
    Advance,
}
