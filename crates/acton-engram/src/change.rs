use crate::fade_reason::FadeReason;
use crate::types::{Activity, ExperienceId, PieceId, Strength};

/// Something that happened to a memory.
///
/// The changes from every call, in order, are the full history of a memory.
/// They hold IDs, moments and strengths, but never text, so a history doesn't
/// keep what the memory forgot.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Change {
    /// An experience formed.
    Formed {
        /// The new experience.
        id: ExperienceId,
        /// How many pieces it has. They are numbered from 0.
        pieces: u16,
    },
    /// Credit made a piece stronger.
    Reinforced {
        /// The piece.
        piece: PieceId,
        /// Its strength just before.
        before: Strength,
        /// Its strength just after.
        after: Strength,
        /// The activity at which it will now be too faint, if it earns nothing
        /// more.
        faint_at: Activity,
    },
    /// A missed chance made a piece weaker.
    Weakened {
        /// The piece.
        piece: PieceId,
        /// Its strength just before.
        before: Strength,
        /// Its strength just after.
        after: Strength,
        /// The activity at which it will now be too faint, if nothing else
        /// happens to it. It can be the activity of the call itself.
        faint_at: Activity,
    },
    /// A piece is gone.
    PieceFaded {
        /// The piece.
        piece: PieceId,
        /// Why it is gone, and since when, which can be before the call that
        /// reported it.
        reason: FadeReason,
    },
    /// The last piece of an experience faded, so its gist is gone too.
    Ended {
        /// The experience.
        id: ExperienceId,
    },
    /// A newer experience replaced one that was still alive.
    Superseded {
        /// The experience that is gone.
        old: ExperienceId,
        /// The experience that replaced it.
        by: ExperienceId,
    },
    /// The caller removed an experience.
    Forgotten {
        /// The experience.
        id: ExperienceId,
    },
}
