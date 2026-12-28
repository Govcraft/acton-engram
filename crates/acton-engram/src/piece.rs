use crate::fade_reason::FadeReason;
use crate::fading;
use crate::new_piece::NewPiece;
use crate::now::Now;
use crate::rules::FadeSettings;
use crate::types::{Activity, Credit, CreditTotal, Strength};

/// A piece that is still alive.
///
/// Strength isn't updated as activity goes up. The piece keeps the last
/// strength and recent credit it had and when, and works out where it becomes
/// too faint from those. How often a caller looks at it therefore can't change whether
/// it is alive.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    content: NewPiece,
    strength: Strength,
    recent_credit: CreditTotal,
    set_at: Activity,
    faint_at: Activity,
}

/// What credit did to a piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strengthened {
    pub before: Strength,
    pub after: Strength,
    pub faint_at: Activity,
}

impl Piece {
    pub fn form(content: NewPiece, now: Activity, rules: &FadeSettings) -> Self {
        let strength = Strength::FORMED;
        let left = fading::activity_left(strength, content.viscosity(), rules);
        Self {
            strength,
            recent_credit: CreditTotal::NONE,
            set_at: now,
            faint_at: now.after(left),
            content,
        }
    }

    pub fn strength_at(&self, now: Activity, rules: &FadeSettings) -> Strength {
        let elapsed = now.since(self.set_at);
        fading::strength_after(self.strength, elapsed, self.content.viscosity(), rules)
    }

    /// Adds credit. The piece never becomes faint sooner because of it, even
    /// when rounding would make it so.
    pub fn strengthen(
        &mut self,
        now: Activity,
        credit: Credit,
        rules: &FadeSettings,
    ) -> Strengthened {
        let before = self.strength_at(now, rules);
        let viscosity = self.content.viscosity();
        let elapsed = now.since(self.set_at);
        let recent = fading::credit_after(self.recent_credit, elapsed, viscosity, rules);
        let after = fading::strengthened(before, recent, credit, rules);
        let left = fading::activity_left(after, viscosity, rules);
        self.faint_at = self.faint_at.max(now.after(left));
        self.strength = after;
        self.recent_credit = recent.plus(credit);
        self.set_at = now;
        Strengthened {
            before,
            after,
            faint_at: self.faint_at,
        }
    }

    pub const fn content(&self) -> &NewPiece {
        &self.content
    }

    pub const fn faint_at(&self) -> Activity {
        self.faint_at
    }

    pub fn is_alive(&self, now: Now) -> bool {
        self.faded(now).is_none()
    }

    /// Returns why the piece is gone, or `None` if it is alive.
    pub fn faded(&self, now: Now) -> Option<FadeReason> {
        let ended = self
            .content
            .ends_at()
            .filter(|ends_at| *ends_at <= now.time)
            .map(|at| FadeReason::EndDate { at });
        let faint =
            (self.faint_at <= now.activity).then_some(FadeReason::TooFaint { at: self.faint_at });
        ended.or(faint)
    }
}
