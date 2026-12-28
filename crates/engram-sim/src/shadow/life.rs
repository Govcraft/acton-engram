use std::f64::consts::LN_2;

use acton_engram::{FadeSettings, Now, Viscosity};

/// How far an activity may be off, because the two models round differently.
pub const SLACK: f64 = 1e-6;

/// A credit older than this many half-lives is too small to notice.
const FORGOTTEN: f64 = 64.0;

/// The life of a trace or an association as the second model sees it.
///
/// It doesn't store a strength at all. It stores the activity at which the
/// strength would have been at the ceiling, and works everything out from there
/// by counting halvings. It also keeps every credit instead of a running total.
#[derive(Debug, Clone, PartialEq)]
pub struct Life {
    /// The activity that halves a credit.
    credit_halves_in: f64,
    /// The activity in which strength falls from the ceiling to half of it.
    top_halves_in: f64,
    top_at: f64,
    faint_at: f64,
    credits: Vec<(f64, f64)>,
}

impl Life {
    pub fn begin(strength: f64, viscosity: Viscosity, now: Now, rules: &FadeSettings) -> Self {
        let aging = rules.fade_activity.as_f64() * viscosity.as_f64();
        let mut life = Self {
            credit_halves_in: aging * LN_2,
            top_halves_in: aging * LN_2.powf(rules.curve.as_f64().recip()),
            top_at: 0.0,
            faint_at: 0.0,
            credits: Vec::new(),
        };
        life.set(now, strength, rules);
        life
    }

    /// Begins a life that a credit started, if the credit is enough for one.
    pub fn from_credit(
        credit: f64,
        viscosity: Viscosity,
        now: Now,
        rules: &FadeSettings,
    ) -> Option<Self> {
        let strength = (rules.boost.as_f64() * credit).min(rules.ceiling.as_f64());
        (strength > rules.floor.as_f64()).then(|| {
            let mut life = Self::begin(strength, viscosity, now, rules);
            life.credits.push((now.activity.as_f64(), credit));
            life
        })
    }

    pub const fn faint_at(&self) -> f64 {
        self.faint_at
    }

    pub fn is_faint(&self, now: Now) -> bool {
        self.faint_at <= now.activity.as_f64()
    }

    pub fn is_overdue(&self, now: Now) -> bool {
        now.activity.as_f64() > self.faint_at + SLACK
    }

    pub fn strength(&self, now: Now, rules: &FadeSettings) -> f64 {
        let halvings = ((now.activity.as_f64() - self.top_at) / self.top_halves_in)
            .max(0.0)
            .powf(rules.curve.as_f64());
        rules.ceiling.as_f64() * (-halvings).exp2()
    }

    pub fn strengthen(&mut self, now: Now, credit: f64, rules: &FadeSettings) {
        let activity = now.activity.as_f64();
        let credit_halves_in = self.credit_halves_in;
        let halvings = |at: f64| (activity - at) / credit_halves_in;
        self.credits.retain(|(at, _)| halvings(*at) < FORGOTTEN);
        let recent: f64 = self
            .credits
            .iter()
            .map(|(at, credit)| credit * (-halvings(*at)).exp2())
            .sum();
        self.credits.push((activity, credit));

        let (ceiling, limit) = (rules.ceiling.as_f64(), rules.boost_halves_at.as_f64());
        let before = self.strength(now, rules);
        let share = credit * (ceiling - before) / ceiling * limit / (limit + recent);
        let after = rules.boost.as_f64().mul_add(share, before).min(ceiling);
        self.set(now, after, rules);
    }

    /// Counts a missed chance as activity that has already gone by.
    pub fn weaken(&mut self, now: Now, extra: f64) {
        self.top_at -= extra;
        // What is already too faint is gone from now on, not from the past.
        self.faint_at = (self.faint_at - extra).max(now.activity.as_f64());
    }

    fn set(&mut self, now: Now, strength: f64, rules: &FadeSettings) {
        let since_top = |strength: f64| {
            let halvings = (rules.ceiling.as_f64() / strength).log2().max(0.0);
            self.top_halves_in * halvings.powf(rules.curve.as_f64().recip())
        };
        let top_at = now.activity.as_f64() - since_top(strength);
        self.faint_at = top_at + since_top(rules.floor.as_f64());
        self.top_at = top_at;
    }
}
