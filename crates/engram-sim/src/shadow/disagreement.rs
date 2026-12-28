use std::error::Error;
use std::fmt;

use acton_engram::{ExperienceId, FadeReason, Now, PieceId, TokenCount};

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
    /// A change or a recall named a piece that should be gone, or never was.
    NotAlive {
        /// The piece.
        piece: PieceId,
    },
    /// A piece faded at the wrong moment or for the wrong reason.
    WrongFade {
        /// The piece.
        piece: PieceId,
        /// The reason and moment that the memory gave.
        reason: FadeReason,
        /// The activity at which the piece should become too faint.
        faint_at: f64,
    },
    /// A piece should have faded by now and didn't.
    Overdue {
        /// The piece.
        piece: PieceId,
    },
    /// A strength was wrong.
    WrongStrength {
        /// The piece.
        piece: PieceId,
        /// The strength the memory reported.
        actual: f64,
        /// The strength it should have had.
        expected: f64,
    },
    /// The wrong pieces were strengthened.
    WrongPiecesStrengthened,
    /// The wrong pieces were weakened.
    WrongPiecesWeakened,
    /// An experience ended with pieces left, or didn't end without any.
    WrongEnding {
        /// The experience.
        id: ExperienceId,
    },
    /// An experience formed, was replaced or was forgotten when it shouldn't
    /// have been.
    UnexpectedChange {
        /// The experience.
        id: ExperienceId,
    },
    /// A recall reported the wrong cost or the wrong number of missing pieces.
    WrongAccount {
        /// The experience.
        id: ExperienceId,
    },
    /// A recall spent more than its budget.
    OverBudget {
        /// What it spent.
        spent: TokenCount,
    },
    /// The pieces alive at the end aren't the ones the changes add up to.
    WrongSurvivors,
}

impl fmt::Display for Disagreement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "at {}: ", self.now)?;
        match &self.kind {
            DisagreementKind::NotAlive { piece } => {
                write!(f, "piece {piece} was used but shouldn't be alive")
            }
            DisagreementKind::WrongFade {
                piece,
                reason,
                faint_at,
            } => write!(
                f,
                "piece {piece} can't have faded because it {reason}; it is too faint at activity {faint_at}"
            ),
            DisagreementKind::Overdue { piece } => {
                write!(f, "piece {piece} should have faded by now")
            }
            DisagreementKind::WrongStrength {
                piece,
                actual,
                expected,
            } => write!(
                f,
                "piece {piece} has strength {actual}, but should have {expected}"
            ),
            DisagreementKind::WrongPiecesStrengthened => {
                f.write_str("the pieces strengthened aren't the ones that earned credit")
            }
            DisagreementKind::WrongPiecesWeakened => {
                f.write_str("the pieces weakened aren't the ones that missed a chance")
            }
            DisagreementKind::WrongEnding { id } => write!(
                f,
                "experience {id} must end exactly when its last piece fades"
            ),
            DisagreementKind::UnexpectedChange { id } => {
                write!(f, "nothing in the script explains the change to {id}")
            }
            DisagreementKind::WrongAccount { id } => {
                write!(f, "the cost or the missing pieces of {id} don't add up")
            }
            DisagreementKind::OverBudget { spent } => {
                write!(f, "a recall spent {spent}, which is over its budget")
            }
            DisagreementKind::WrongSurvivors => {
                f.write_str("the survivors aren't the pieces that the changes add up to")
            }
        }
    }
}

impl Error for Disagreement {}
