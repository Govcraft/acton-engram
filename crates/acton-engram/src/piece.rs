use crate::fade_reason::FadeReason;
use crate::fading;
use crate::new_piece::NewPiece;
use crate::rules::FadeSettings;
use crate::types::{Strength, Time};

/// A piece that is still alive.
///
/// Strength isn't updated as time passes. The piece keeps the last strength it
/// was given and when, and works out the moment it fades from those. How often
/// a caller looks at it therefore can't change when it fades.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    content: NewPiece,
    fades_at: Time,
}

impl Piece {
    pub fn form(content: NewPiece, now: Time, rules: &FadeSettings) -> Self {
        let left = fading::time_left(Strength::FORMED, content.viscosity(), rules);
        let faint_at = now.after(left);
        Self {
            fades_at: content
                .ends_at()
                .map_or(faint_at, |ends_at| faint_at.min(ends_at)),
            content,
        }
    }

    pub const fn fades_at(&self) -> Time {
        self.fades_at
    }

    pub fn fade_reason(&self) -> FadeReason {
        if self.content.ends_at() == Some(self.fades_at) {
            FadeReason::EndDate
        } else {
            FadeReason::TooFaint
        }
    }
}
