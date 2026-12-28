use acton_engram::{Credit, FadeReason, FadeSettings, NewPiece, Now, Time, TokenCount};

/// How far an activity may be off, because the two models round differently.
const SLACK: f64 = 1e-6;

/// A piece as the second model sees it.
///
/// It doesn't store a strength at all. It stores the activity at which the
/// piece reaches the floor, and works strength out by counting half-lives back
/// from there.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowPiece {
    half_life: f64,
    faint_at: f64,
    ends_at: Option<Time>,
    tokens: TokenCount,
}

impl ShadowPiece {
    pub fn form(new: &NewPiece, now: Now, rules: &FadeSettings) -> Self {
        let fade_activity = rules.fade_activity.as_f64() * new.viscosity().as_f64();
        let half_life = fade_activity * std::f64::consts::LN_2;
        let half_lives = (1.0 / rules.floor.as_f64()).log2();
        Self {
            half_life,
            faint_at: half_life.mul_add(half_lives, now.activity.as_f64()),
            ends_at: new.ends_at(),
            tokens: new.tokens(),
        }
    }

    pub const fn tokens(&self) -> TokenCount {
        self.tokens
    }

    pub const fn faint_at(&self) -> f64 {
        self.faint_at
    }

    pub fn is_alive(&self, now: Now) -> bool {
        !self.has_ended(now) && now.activity.as_f64() < self.faint_at
    }

    pub fn is_overdue(&self, now: Now) -> bool {
        self.has_ended(now) || now.activity.as_f64() > self.faint_at + SLACK
    }

    /// Whether a piece that is gone by `now` went for this reason. The end date
    /// is the reason whenever it has passed, even if the piece is also faint.
    pub fn could_fade(&self, now: Now, reason: FadeReason) -> bool {
        match reason {
            FadeReason::EndDate { at } => self.has_ended(now) && self.ends_at == Some(at),
            FadeReason::TooFaint { at } => {
                !self.has_ended(now)
                    && at <= now.activity
                    && (at.as_f64() - self.faint_at).abs() < SLACK
            }
            _ => false,
        }
    }

    pub fn strength(&self, now: Now, rules: &FadeSettings) -> f64 {
        let left = self.faint_at - now.activity.as_f64();
        rules.floor.as_f64() * (left / self.half_life).exp2()
    }

    pub fn strengthen(&mut self, now: Now, credit: Credit, rules: &FadeSettings) -> f64 {
        let boosted = rules
            .boost
            .as_f64()
            .mul_add(credit.as_f64(), self.strength(now, rules));
        let after = boosted.min(rules.ceiling.as_f64());
        let half_lives = (after / rules.floor.as_f64()).log2();
        self.faint_at = self.half_life.mul_add(half_lives, now.activity.as_f64());
        after
    }

    fn has_ended(&self, now: Now) -> bool {
        self.ends_at.is_some_and(|ends_at| ends_at <= now.time)
    }
}
