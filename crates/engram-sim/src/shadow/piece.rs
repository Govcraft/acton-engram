use std::f64::consts::LN_2;

use acton_engram::{
    Credit, FadeReason, FadeSettings, MissedChance, NewPiece, Now, Time, TokenCount,
};

/// How far an activity may be off, because the two models round differently.
const SLACK: f64 = 1e-6;

/// A credit older than this many half-lives is too small to notice.
const FORGOTTEN: f64 = 64.0;

/// A piece as the second model sees it.
///
/// It doesn't store a strength at all. It stores the activity at which the
/// piece would have been at the ceiling, and works everything out from there by
/// counting halvings. It also keeps every credit instead of a running total.
#[derive(Debug, Clone, PartialEq)]
pub struct ShadowPiece {
    /// The activity that halves a credit.
    half_life: f64,
    /// The activity in which strength falls from the ceiling to half of it.
    first_half: f64,
    top_at: f64,
    faint_at: f64,
    credits: Vec<(f64, f64)>,
    ends_at: Option<Time>,
    tokens: TokenCount,
}

impl ShadowPiece {
    pub fn form(new: &NewPiece, now: Now, rules: &FadeSettings) -> Self {
        let aging = rules.fade_activity.as_f64() * new.viscosity().as_f64();
        let mut piece = Self {
            half_life: aging * LN_2,
            first_half: aging * LN_2.powf(rules.curve.as_f64().recip()),
            top_at: 0.0,
            faint_at: 0.0,
            credits: Vec::new(),
            ends_at: new.ends_at(),
            tokens: new.tokens(),
        };
        piece.set(now, 1.0, rules);
        piece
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
        let halvings = ((now.activity.as_f64() - self.top_at) / self.first_half)
            .max(0.0)
            .powf(rules.curve.as_f64());
        rules.ceiling.as_f64() * (-halvings).exp2()
    }

    pub fn strengthen(&mut self, now: Now, credit: Credit, rules: &FadeSettings) -> f64 {
        let activity = now.activity.as_f64();
        let half_life = self.half_life;
        let halvings = |at: f64| (activity - at) / half_life;
        self.credits.retain(|(at, _)| halvings(*at) < FORGOTTEN);
        let recent: f64 = self
            .credits
            .iter()
            .map(|(at, credit)| credit * (-halvings(*at)).exp2())
            .sum();
        self.credits.push((activity, credit.as_f64()));

        let (ceiling, limit) = (rules.ceiling.as_f64(), rules.boost_halves_at.as_f64());
        let before = self.strength(now, rules);
        let share = credit.as_f64() * (ceiling - before) / ceiling * limit / (limit + recent);
        let after = rules.boost.as_f64().mul_add(share, before).min(ceiling);
        self.set(now, after, rules);
        after
    }

    /// Counts a missed chance as activity that has already gone by.
    pub fn weaken(&mut self, now: Now, missed: MissedChance, rules: &FadeSettings) -> f64 {
        let extra = rules.missed_chance.as_f64() * missed.as_f64();
        self.top_at -= extra;
        // What is already too faint is gone from now on, not from the past.
        self.faint_at = (self.faint_at - extra).max(now.activity.as_f64());
        self.strength(now, rules)
    }

    fn set(&mut self, now: Now, strength: f64, rules: &FadeSettings) {
        let since_top = |strength: f64| {
            let halvings = (rules.ceiling.as_f64() / strength).log2().max(0.0);
            self.first_half * halvings.powf(rules.curve.as_f64().recip())
        };
        let top_at = now.activity.as_f64() - since_top(strength);
        self.faint_at = top_at + since_top(rules.floor.as_f64());
        self.top_at = top_at;
    }

    fn has_ended(&self, now: Now) -> bool {
        self.ends_at.is_some_and(|ends_at| ends_at <= now.time)
    }
}
