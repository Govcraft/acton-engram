use std::error::Error;
use std::fmt;

use acton_engram::{Change, EngramId, Now, TokenCount, TraceId};

/// The error for a memory that did something the second model didn't expect.
#[derive(Debug, Clone, PartialEq)]
pub struct Disagreement {
    /// The simulated time and activity of the call.
    pub now: Now,
    /// What was unexpected.
    pub kind: DisagreementKind,
}

/// What the memory did that the second model didn't expect.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum DisagreementKind {
    /// The memory reported a change that nothing explains.
    Unexpected {
        /// The change.
        change: Box<Change>,
    },
    /// Something should have been reported about a trace and wasn't.
    Missing {
        /// What should have happened to the trace.
        what: &'static str,
        /// The trace, or the first of two.
        trace: TraceId,
    },
    /// Something faded at the wrong moment or for the wrong reason.
    WrongFade {
        /// The change that the memory reported.
        change: Box<Change>,
        /// The activity at which it should be too faint.
        faint_at: f64,
    },
    /// Something should have faded by now and didn't.
    Overdue {
        /// The trace, or the first of the two that are associated.
        trace: TraceId,
    },
    /// An engram ended too early, or didn't end when it should have.
    WrongEnding {
        /// The engram.
        id: EngramId,
    },
    /// A strength, a probability or a moment was wrong.
    WrongNumber {
        /// What the number is.
        what: &'static str,
        /// The trace, or the first of the two that are associated.
        trace: TraceId,
        /// The number that the memory reported.
        actual: f64,
        /// The number that it should have been.
        expected: f64,
    },
    /// A trace woke that has no words left, or never was.
    NotAlive {
        /// The trace.
        trace: TraceId,
    },
    /// What woke of an engram has the wrong cost or the wrong number of silent
    /// or left out details, or nothing in it was likely enough.
    WrongAccount {
        /// The engram.
        id: EngramId,
    },
    /// A trace that was likely enough and still fitted didn't wake.
    LeftOut {
        /// The trace.
        trace: TraceId,
    },
    /// Waking spent more than its budget, or not what it says it did.
    WrongTotal {
        /// What it says it spent.
        spent: TokenCount,
    },
    /// The traces with words at the end aren't the ones the changes add up to.
    WrongSurvivors,
}

impl fmt::Display for Disagreement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "at {}: ", self.now)?;
        match &self.kind {
            DisagreementKind::Unexpected { change } => write!(f, "nothing explains {change:?}"),
            DisagreementKind::Missing { what, trace } => {
                write!(f, "{trace} should have been {what}")
            }
            DisagreementKind::WrongFade { change, faint_at } => {
                write!(f, "{change:?} is wrong; it is too faint at {faint_at}")
            }
            DisagreementKind::Overdue { trace } => {
                write!(
                    f,
                    "{trace} or an association of it should have faded by now"
                )
            }
            DisagreementKind::WrongEnding { id } => write!(
                f,
                "engram {id} must end exactly when its gist is too faint and its details are silent"
            ),
            DisagreementKind::WrongNumber {
                what,
                trace,
                actual,
                expected,
            } => write!(
                f,
                "the {what} of {trace} is {actual}, but should be {expected}"
            ),
            DisagreementKind::NotAlive { trace } => {
                write!(f, "{trace} woke but shouldn't have any words")
            }
            DisagreementKind::WrongAccount { id } => {
                write!(f, "the cost or the missing details of {id} don't add up")
            }
            DisagreementKind::LeftOut { trace } => {
                write!(f, "{trace} was likely enough and fitted, but didn't wake")
            }
            DisagreementKind::WrongTotal { spent } => write!(
                f,
                "waking spent {spent}, which is over its budget or doesn't add up"
            ),
            DisagreementKind::WrongSurvivors => {
                f.write_str("the survivors aren't the traces that the changes add up to")
            }
        }
    }
}

impl Error for Disagreement {}
