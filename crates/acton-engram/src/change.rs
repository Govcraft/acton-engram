use crate::fade_reason::FadeReason;
use crate::types::{ExperienceId, PieceId, Strength, Time};

/// Something that happened to a memory.
///
/// The changes from every call, in order, are the full history of a memory.
/// They hold IDs, times and strengths, but never text, so a history doesn't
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
        /// When it will now fade, if it earns nothing more.
        fades_at: Time,
    },
    /// A piece is gone.
    PieceFaded {
        /// The piece.
        piece: PieceId,
        /// When it faded, which can be earlier than the call that reported it.
        at: Time,
        /// Why it is gone.
        reason: FadeReason,
    },
    /// The last piece of an experience faded, so its gist is gone too.
    Ended {
        /// The experience.
        id: ExperienceId,
        /// When its last piece faded.
        at: Time,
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
