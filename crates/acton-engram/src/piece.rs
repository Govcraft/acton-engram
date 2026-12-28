use crate::fade_reason::FadeReason;
use crate::fading;
use crate::new_piece::NewPiece;
use crate::rules::FadeSettings;
use crate::types::{Credit, Strength, Time};

/// A piece that is still alive.
///
/// Strength isn't updated as time passes. The piece keeps the last strength it
/// was given and when, and works out the moment it fades from those. How often
/// a caller looks at it therefore can't change when it fades.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    content: NewPiece,
    strength: Strength,
    set_at: Time,
    fades_at: Time,
}

/// What credit did to a piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strengthened {
    pub before: Strength,
    pub after: Strength,
    pub fades_at: Time,
}

impl Piece {
    pub fn form(content: NewPiece, now: Time, rules: &FadeSettings) -> Self {
        let strength = Strength::FORMED;
        Self {
            strength,
            set_at: now,
            fades_at: end(&content, strength, now, rules),
            content,
        }
    }

    pub fn strength_at(&self, now: Time, rules: &FadeSettings) -> Strength {
        let elapsed = now.since(self.set_at);
        fading::strength_after(self.strength, elapsed, self.content.viscosity(), rules)
    }

    /// Adds credit. The piece never fades sooner because of it, even when
    /// rounding would move its end back by a millisecond.
    pub fn strengthen(&mut self, now: Time, credit: Credit, rules: &FadeSettings) -> Strengthened {
        let before = self.strength_at(now, rules);
        let after = fading::strengthened(before, credit, rules);
        self.fades_at = self.fades_at.max(end(&self.content, after, now, rules));
        self.strength = after;
        self.set_at = now;
        Strengthened {
            before,
            after,
            fades_at: self.fades_at,
        }
    }

    pub const fn content(&self) -> &NewPiece {
        &self.content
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

/// Returns when a piece set to `strength` at `now` is gone: when it reaches the
/// floor or its end date, whichever is first.
fn end(content: &NewPiece, strength: Strength, now: Time, rules: &FadeSettings) -> Time {
    let faint_at = now.after(fading::time_left(strength, content.viscosity(), rules));
    content
        .ends_at()
        .map_or(faint_at, |ends_at| faint_at.min(ends_at))
}
