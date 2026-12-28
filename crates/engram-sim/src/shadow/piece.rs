use acton_engram::{Credit, FadeReason, FadeSettings, NewPiece, TokenCount};

/// How far a time may be off, in milliseconds. The memory rounds up to a whole
/// one, and the two models round differently far behind the decimal point.
const SLACK: f64 = 0.01;

/// A piece as the second model sees it.
///
/// It doesn't store a strength at all. It stores when the piece reaches the
/// floor, and works strength out by counting half-lives back from there. All
/// times are in milliseconds after the script began.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowPiece {
    half_life: f64,
    faint_at: f64,
    ends_at: Option<f64>,
    tokens: TokenCount,
}

impl ShadowPiece {
    pub fn form(new: &NewPiece, now: f64, ends_at: Option<f64>, rules: &FadeSettings) -> Self {
        let fade_time = rules.fade_time.as_secs_f64() * 1_000.0 * new.viscosity().as_f64();
        let half_life = fade_time * std::f64::consts::LN_2;
        Self {
            half_life,
            faint_at: half_life.mul_add((1.0 / rules.floor.as_f64()).log2(), now),
            ends_at,
            tokens: new.tokens(),
        }
    }

    pub const fn tokens(&self) -> TokenCount {
        self.tokens
    }

    /// When the piece should be gone, before rounding.
    pub fn gone_at(&self) -> f64 {
        self.ends_at
            .map_or(self.faint_at, |ends_at| self.faint_at.min(ends_at))
    }

    pub fn could_fade_at(&self, at: f64) -> bool {
        let late = at - self.gone_at();
        (-SLACK..=1.0 + SLACK).contains(&late)
    }

    pub fn is_overdue(&self, now: f64) -> bool {
        now - self.gone_at() > 1.0 + SLACK
    }

    /// Whether the piece can have gone for this reason. Both can be true when
    /// the end date falls in the millisecond that the piece reaches the floor.
    pub fn could_fade_because(&self, reason: FadeReason) -> bool {
        let ends_at = self.ends_at.unwrap_or(f64::INFINITY);
        match reason {
            FadeReason::EndDate => ends_at <= self.faint_at + 1.0 + SLACK,
            FadeReason::TooFaint => self.faint_at <= ends_at + SLACK,
            _ => false,
        }
    }

    pub fn strength(&self, now: f64, rules: &FadeSettings) -> f64 {
        rules.floor.as_f64() * ((self.faint_at - now) / self.half_life).exp2()
    }

    pub fn strengthen(&mut self, now: f64, credit: Credit, rules: &FadeSettings) -> f64 {
        let boosted = rules
            .boost
            .as_f64()
            .mul_add(credit.as_f64(), self.strength(now, rules));
        let after = boosted.min(rules.ceiling.as_f64());
        self.faint_at = self
            .half_life
            .mul_add((after / rules.floor.as_f64()).log2(), now);
        after
    }
}
