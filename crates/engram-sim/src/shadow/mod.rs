//! A second model of waking and fading, written separately, that checks the
//! memory.
//!
//! It works from what the script asked for and what the memory reported. It
//! uses the standard library's math instead of `libm`, half-lives instead of the
//! memory's formula, and one list of associations instead of one for each
//! engram, so a mistake would have to be made twice in different ways to go
//! unnoticed.

mod disagreement;
mod life;
mod waking;

use std::collections::{BTreeMap, BTreeSet};
use std::iter::Peekable;
use std::slice::Iter;

use acton_engram::{
    Activity, Change, Credit, Embedding, EngramId, FadeReason, MissedChance, NewDetail, NewEngram,
    Now, Probability, Strength, Time, TokenCount, TraceId, TraceNumber, Viscosity,
};

pub use disagreement::{Disagreement, DisagreementKind};

use crate::run::{Action, Judged, Run, Step};
use crate::script::Script;
use crate::seen::{Seen, SeenEngram};
use life::{Life, SLACK};

/// How far a strength or a probability may be off.
const CLOSE: f64 = 1e-9;

/// Checks a whole run against the second model.
///
/// # Errors
///
/// Returns the first [`Disagreement`].
pub fn verify(script: &Script, run: &Run) -> Result<(), Box<Disagreement>> {
    let mut shadow = Shadow {
        script,
        engrams: BTreeMap::new(),
        links: BTreeMap::new(),
    };
    let mut now = Now::new(script.starts_at, Activity::NONE);
    for step in &run.steps {
        now = step.now;
        shadow
            .follow(step)
            .map_err(|kind| Box::new(Disagreement { now, kind }))?;
    }
    let survivors = shadow
        .engrams
        .values()
        .flat_map(|engram| &engram.traces)
        .filter(|trace| trace.life.is_some())
        .map(|trace| &trace.id);
    if survivors.eq(&run.alive) {
        Ok(())
    } else {
        let kind = DisagreementKind::WrongSurvivors;
        Err(Box::new(Disagreement { now, kind }))
    }
}

type Checked = Result<(), DisagreementKind>;
type Changes<'run> = Peekable<Iter<'run, Change>>;

/// The memory as the second model sees it.
struct Shadow<'script> {
    script: &'script Script,
    engrams: BTreeMap<EngramId, ShadowEngram>,
    /// Every association, inside an engram or not.
    links: BTreeMap<(TraceId, TraceId), Life>,
}

/// An engram. The first trace is its gist.
struct ShadowEngram {
    traces: Vec<ShadowTrace>,
}

struct ShadowTrace {
    id: TraceId,
    cue: Vec<f64>,
    /// The situations in which it matters, and how much.
    situations: Vec<(Embedding, f64)>,
    tokens: TokenCount,
    viscosity: Viscosity,
    ends_at: Option<Time>,
    /// `None` once the trace has lost its words.
    life: Option<Life>,
}

impl ShadowTrace {
    fn has_ended(&self, now: Now) -> bool {
        self.ends_at.is_some_and(|ends_at| ends_at <= now.time)
    }

    fn is_gist(&self) -> bool {
        self.id.number() == TraceNumber::GIST
    }

    /// Whether this is a detail that has words at `now`.
    fn is_living_detail(&self, now: Now) -> bool {
        !self.is_gist()
            && !self.has_ended(now)
            && self.life.as_ref().is_some_and(|life| !life.is_faint(now))
    }
}

impl ShadowEngram {
    fn is_alive(&self, now: Now) -> bool {
        self.traces.iter().any(|trace| {
            let lasting_gist =
                trace.is_gist() && trace.life.as_ref().is_some_and(|life| !life.is_faint(now));
            lasting_gist || trace.is_living_detail(now)
        })
    }
}

impl Shadow<'_> {
    fn trace(&self, id: &TraceId) -> Option<&ShadowTrace> {
        self.engrams
            .get(id.engram())?
            .traces
            .get(usize::from(id.number().as_u16()))
    }

    fn trace_mut(&mut self, id: &TraceId) -> Option<&mut ShadowTrace> {
        self.engrams
            .get_mut(id.engram())?
            .traces
            .get_mut(usize::from(id.number().as_u16()))
    }

    /// Follows one call, and accounts for every change it reported in order.
    fn follow(&mut self, step: &Step) -> Checked {
        let now = step.now;
        let mut changes = step.changes.iter().peekable();
        if let Action::Wake { cue, seen } = &step.action {
            let expected = waking::probabilities(self, now, cue);
            self.check_waking(now, &expected, seen)?;
        } else {
            self.fade(now, &mut changes)?;
        }
        match &step.action {
            Action::Settle { situation, judged } => {
                self.settle(now, situation, judged, &mut changes)?;
                self.fade(now, &mut changes)?;
            }
            Action::Form { new, alongside } => self.form(now, new, alongside, &mut changes)?,
            Action::Forget { id } => {
                if self.engrams.contains_key(id) {
                    match changes.next() {
                        Some(Change::Forgotten { id: gone }) if gone == id => self.remove(id),
                        _ => return Err(missing("forgotten", &gist_of(id))),
                    }
                }
            }
            Action::WeighSituation {
                trace,
                situation,
                weight,
            } => self.weigh_situation(trace, situation, *weight, &mut changes)?,
            Action::Fade | Action::Wake { .. } => {}
        }
        if let Some(change) = changes.next() {
            return Err(DisagreementKind::Unexpected {
                change: Box::new(change.clone()),
            });
        }
        match step.action {
            Action::Wake { .. } => Ok(()),
            _ => self.check_nothing_is_overdue(now),
        }
    }

    fn weigh_situation(
        &mut self,
        id: &TraceId,
        situation: &Embedding,
        weight: Probability,
        changes: &mut Changes<'_>,
    ) -> Checked {
        let Some(trace) = self.trace_mut(id) else {
            return Ok(());
        };
        // Take it out, and put it back at the end if it still counts.
        let (known, mut others): (Vec<_>, Vec<_>) = trace
            .situations
            .drain(..)
            .partition(|(other, _)| other == situation);
        let old = known.first().map_or(0.0, |(_, weight)| *weight);
        let new = weight.as_f64();
        if new > 0.0 {
            others.push((situation.clone(), new));
        }
        trace.situations = others;
        // The very same number is no change.
        if old.to_bits() == new.to_bits() {
            return Ok(());
        }
        match changes.next() {
            Some(Change::SituationWeighed {
                trace,
                before,
                after,
            }) if trace == id
                && before.as_f64().to_bits() == old.to_bits()
                && after.as_f64().to_bits() == new.to_bits() =>
            {
                Ok(())
            }
            _ => Err(missing("given a situation", id)),
        }
    }

    /// Follows the reports of fading at the front of `changes`.
    fn fade(&mut self, now: Now, changes: &mut Changes<'_>) -> Checked {
        while let Some(change) = changes.next_if(|change| {
            matches!(
                change,
                Change::Dissociated { .. } | Change::Silenced { .. } | Change::Ended { .. }
            )
        }) {
            let unexpected = || DisagreementKind::Unexpected {
                change: Box::new(change.clone()),
            };
            let (at, faint_at, is_reason) = match change {
                Change::Dissociated { between, at } => {
                    let link = self.links.remove(between).ok_or_else(unexpected)?;
                    (*at, link.faint_at(), true)
                }
                Change::Silenced { trace, reason } => {
                    let trace = self
                        .trace_mut(trace)
                        .filter(|trace| !trace.is_gist())
                        .ok_or_else(unexpected)?;
                    let life = trace.life.take().ok_or_else(unexpected)?;
                    let ended = trace.has_ended(now);
                    match reason {
                        FadeReason::EndDate { at } if ended && trace.ends_at == Some(*at) => {
                            continue;
                        }
                        FadeReason::TooFaint { at } => (*at, life.faint_at(), !ended),
                        _ => return Err(wrong_fade(change, life.faint_at())),
                    }
                }
                Change::Ended { id } => {
                    self.end(now, id)?;
                    continue;
                }
                _ => return Err(unexpected()),
            };
            let on_time = (at.as_f64() - faint_at).abs() < SLACK && at <= now.activity;
            if !is_reason || !on_time {
                return Err(wrong_fade(change, faint_at));
            }
        }
        Ok(())
    }

    fn end(&mut self, now: Now, id: &EngramId) -> Checked {
        let over = self.engrams.get(id).is_some_and(|engram| {
            engram.traces.iter().all(|trace| {
                trace.life.as_ref().is_none_or(|life| {
                    trace.is_gist() && life.faint_at() <= now.activity.as_f64() + SLACK
                })
            })
        });
        if over {
            self.remove(id);
            Ok(())
        } else {
            Err(DisagreementKind::WrongEnding { id: id.clone() })
        }
    }

    fn remove(&mut self, id: &EngramId) {
        self.engrams.remove(id);
        self.links
            .retain(|(a, b), _| a.engram() != id && b.engram() != id);
    }

    fn form(
        &mut self,
        now: Now,
        new: &NewEngram,
        alongside: &[(TraceId, Credit)],
        changes: &mut Changes<'_>,
    ) -> Checked {
        let Some(change) = changes.next() else {
            return Err(DisagreementKind::WrongSurvivors);
        };
        let id = match change {
            Change::Formed { id, details }
                if usize::from(*details) == new.details().len()
                    && !self.engrams.contains_key(id) =>
            {
                id
            }
            _ => {
                return Err(DisagreementKind::Unexpected {
                    change: Box::new(change.clone()),
                });
            }
        };
        if let Some(old) = new.replaces().filter(|old| self.engrams.contains_key(old)) {
            match changes.next() {
                Some(Change::Superseded { old: gone, by }) if gone == old && by == id => {
                    self.remove(old);
                }
                _ => return Err(missing("replaced", &gist_of(old))),
            }
        }
        self.insert(now, id, new);
        for (used, credit) in alongside {
            if self.trace(used).is_some_and(|trace| trace.life.is_some()) {
                self.join(now, &gist_of(id), used, credit.as_f64(), changes)?;
            }
        }
        Ok(())
    }

    fn insert(&mut self, now: Now, id: &EngramId, new: &NewEngram) {
        let gist = (new.gist(), None);
        let details = new
            .details()
            .iter()
            .map(|detail| (NewDetail::trace(detail), detail.ends_at()));
        let rules = &self.script.rules;
        let traces: Vec<_> = std::iter::once(gist)
            .chain(details)
            .zip(0..=u16::MAX)
            .map(|((trace, ends_at), number)| ShadowTrace {
                id: TraceId::new(id.clone(), TraceNumber::new(number)),
                cue: waking::unit(trace.cue()),
                situations: trace
                    .situations()
                    .iter()
                    .map(|(situation, weight)| (situation.clone(), weight.as_f64()))
                    .collect(),
                tokens: trace.tokens(),
                viscosity: trace.viscosity(),
                ends_at,
                life: Some(Life::begin(
                    rules.traces().formed.as_f64(),
                    trace.viscosity(),
                    now,
                    rules.traces(),
                )),
            })
            .collect();
        for a in &traces {
            for b in traces.iter().filter(|b| b.id > a.id) {
                let viscosity = thicker(a.viscosity, b.viscosity);
                let rules = rules.associations();
                let life = Life::begin(rules.formed.as_f64(), viscosity, now, rules);
                self.links.insert((a.id.clone(), b.id.clone()), life);
            }
        }
        self.engrams.insert(id.clone(), ShadowEngram { traces });
    }

    fn settle(
        &mut self,
        now: Now,
        situation: &Embedding,
        judged: &[Judged],
        changes: &mut Changes<'_>,
    ) -> Checked {
        let alive: Vec<_> = judged
            .iter()
            .filter(|judged| {
                self.trace(&judged.trace)
                    .is_some_and(|trace| trace.life.is_some())
            })
            .collect();
        let used: Vec<_> = alive
            .iter()
            .filter(|judged| judged.credit > Credit::NONE)
            .collect();
        for judged in &used {
            let credit = judged.credit.as_f64();
            let rules = self.script.rules.traces();
            self.check_moved(now, &judged.trace, "strengthened", changes, |life| {
                life.strengthen(now, credit, rules);
            })?;
            if judged.checked {
                self.learn(&judged.trace, situation, credit, changes)?;
            }
        }
        for (place, a) in used.iter().enumerate() {
            for b in used.iter().skip(place + 1) {
                let credit = a.credit.as_f64() * b.credit.as_f64();
                self.join(now, &a.trace, &b.trace, credit, changes)?;
            }
        }
        for judged in alive
            .iter()
            .filter(|judged| judged.missed > MissedChance::NONE)
        {
            let full = self.script.rules.waking().missed_chance.as_f64();
            let extra = full * judged.missed.as_f64();
            self.check_moved(now, &judged.trace, "weakened", changes, |life| {
                life.weaken(now, extra);
            })?;
        }
        Ok(())
    }

    /// Checks that a trace that helped came to matter more in the situation.
    fn learn(
        &mut self,
        id: &TraceId,
        situation: &Embedding,
        credit: f64,
        changes: &mut Changes<'_>,
    ) -> Checked {
        let learned = self.script.rules.waking().learned_from_use.as_f64();
        let Some(trace) = self.trace_mut(id).filter(|_| learned > 0.0) else {
            return Ok(());
        };
        let known = trace.situations.iter_mut().find(|(at, _)| at == situation);
        let old = known.as_ref().map_or(0.0, |(_, weight)| *weight);
        // The chance that it doesn't matter shrinks each time.
        let not_mattering = (1.0 - old) * credit.mul_add(-learned, 1.0);
        let new = 1.0 - not_mattering;
        let Some(Change::SituationWeighed {
            trace: reported,
            before,
            after,
        }) = changes.next()
        else {
            return Err(missing("associated with what it was used for", id));
        };
        if reported != id {
            return Err(missing("associated with what it was used for", id));
        }
        check_number("old weight", id, (before.as_f64(), old), CLOSE)?;
        check_number("new weight", id, (after.as_f64(), new), CLOSE)?;
        // Later changes start from the very number that the memory keeps.
        if let Some(known) = known {
            known.1 = after.as_f64();
        } else {
            trace.situations.push((situation.clone(), after.as_f64()));
        }
        Ok(())
    }

    /// Checks that the next change moves the strength of `id` as `movement`
    /// does.
    fn check_moved(
        &mut self,
        now: Now,
        id: &TraceId,
        what: &'static str,
        changes: &mut Changes<'_>,
        movement: impl FnOnce(&mut Life),
    ) -> Checked {
        let (before, after, faint_at) = match (what, changes.next()) {
            (
                "strengthened",
                Some(Change::Strengthened {
                    trace,
                    before,
                    after,
                    faint_at,
                }),
            )
            | (
                "weakened",
                Some(Change::Weakened {
                    trace,
                    before,
                    after,
                    faint_at,
                }),
            ) if trace == id => (*before, *after, *faint_at),
            _ => return Err(missing(what, id)),
        };
        let rules = self.script.rules.traces();
        let life = self
            .trace_mut(id)
            .and_then(|trace| trace.life.as_mut())
            .ok_or_else(|| DisagreementKind::NotAlive { trace: id.clone() })?;
        check_strength(id, before, life.strength(now, rules))?;
        movement(life);
        check_strength(id, after, life.strength(now, rules))?;
        check_moment(now, id, faint_at, life)
    }

    fn join(
        &mut self,
        now: Now,
        a: &TraceId,
        b: &TraceId,
        credit: f64,
        changes: &mut Changes<'_>,
    ) -> Checked {
        let rules = self.script.rules.associations();
        let pair = if a < b {
            (a.clone(), b.clone())
        } else {
            (b.clone(), a.clone())
        };
        if let Some(life) = self.links.get_mut(&pair) {
            let Some(Change::Reassociated {
                between,
                before,
                after,
                faint_at,
            }) = changes.next()
            else {
                return Err(missing("associated again", &pair.0));
            };
            if *between != pair {
                return Err(missing("associated again", &pair.0));
            }
            check_strength(&pair.0, *before, life.strength(now, rules))?;
            life.strengthen(now, credit, rules);
            check_strength(&pair.0, *after, life.strength(now, rules))?;
            return check_moment(now, &pair.0, *faint_at, life);
        }
        let viscosity = |id| self.trace(id).map(|trace| trace.viscosity);
        let (Some(first), Some(second)) = (viscosity(a), viscosity(b)) else {
            return Err(DisagreementKind::NotAlive { trace: pair.0 });
        };
        let Some(life) = Life::from_credit(credit, thicker(first, second), now, rules) else {
            return Ok(());
        };
        match changes.next() {
            Some(Change::Associated {
                between,
                strength,
                faint_at,
            }) if *between == pair => {
                check_strength(&pair.0, *strength, life.strength(now, rules))?;
                check_moment(now, &pair.0, *faint_at, &life)?;
            }
            _ => return Err(missing("associated", &pair.0)),
        }
        self.links.insert(pair, life);
        Ok(())
    }

    fn check_nothing_is_overdue(&self, now: Now) -> Checked {
        for (id, engram) in &self.engrams {
            for trace in engram.traces.iter().filter(|trace| !trace.is_gist()) {
                let overdue = |life: &Life| trace.has_ended(now) || life.is_overdue(now);
                if trace.life.as_ref().is_some_and(overdue) {
                    return Err(DisagreementKind::Overdue {
                        trace: trace.id.clone(),
                    });
                }
            }
            let details_left = engram
                .traces
                .iter()
                .any(|trace| !trace.is_gist() && trace.life.is_some());
            let gist_left = engram
                .traces
                .first()
                .and_then(|gist| gist.life.as_ref())
                .is_some_and(|life| !life.is_overdue(now));
            if !details_left && !gist_left {
                return Err(DisagreementKind::WrongEnding { id: id.clone() });
            }
        }
        match self.links.iter().find(|(_, life)| life.is_overdue(now)) {
            Some(((trace, _), _)) => Err(DisagreementKind::Overdue {
                trace: trace.clone(),
            }),
            None => Ok(()),
        }
    }

    fn check_waking(&self, now: Now, expected: &BTreeMap<&TraceId, f64>, seen: &Seen) -> Checked {
        for engram in &seen.engrams {
            self.check_engram(now, expected, engram)?;
        }
        let spent = total(seen.engrams.iter().map(|engram| engram.tokens));
        let left = self
            .script
            .budget
            .checked_sub(spent)
            .filter(|_| spent == seen.tokens)
            .ok_or(DisagreementKind::WrongTotal { spent: seen.tokens })?;
        self.check_left_out(now, expected, seen, left)
    }

    fn check_engram(
        &self,
        now: Now,
        expected: &BTreeMap<&TraceId, f64>,
        seen: &SeenEngram,
    ) -> Checked {
        let wrong = || DisagreementKind::WrongAccount {
            id: seen.id.clone(),
        };
        let engram = self
            .engrams
            .get(&seen.id)
            .filter(|engram| engram.is_alive(now))
            .ok_or_else(wrong)?;
        let mut tokens = TokenCount::ZERO;
        for shown in seen.traces() {
            let trace = self
                .trace(&shown.id)
                .filter(|trace| trace.is_gist() || trace.is_living_detail(now))
                .ok_or_else(|| DisagreementKind::NotAlive {
                    trace: shown.id.clone(),
                })?;
            let life = trace.life.as_ref().ok_or_else(wrong)?;
            let strength = life.strength(now, self.script.rules.traces());
            check_strength(&shown.id, shown.strength, strength)?;
            let probability = expected.get(&shown.id).copied().unwrap_or(0.0);
            check_number(
                "probability",
                &shown.id,
                (shown.probability.as_f64(), probability),
                CLOSE,
            )?;
            tokens = tokens.saturating_add(trace.tokens);
        }

        let living = engram
            .traces
            .iter()
            .filter(|trace| trace.is_living_detail(now))
            .count();
        let details = engram.traces.len() - 1;
        let least = self.script.rules.waking().least_probability;
        // A gist that costs nothing comes with every detail, however unlikely.
        let free = engram
            .traces
            .first()
            .is_some_and(|gist| gist.tokens == TokenCount::ZERO);
        let brings_gist = free && !seen.details.is_empty();
        let adds_up = seen.tokens == tokens
            && seen.gist.iter().all(|gist| gist.id == gist_of(&seen.id))
            && seen.traces().next().is_some()
            && (seen.gist.is_some() || !brings_gist)
            && seen
                .gist
                .iter()
                .filter(|_| !brings_gist)
                .chain(&seen.details)
                .all(|trace| trace.probability >= least)
            && seen.details.is_sorted_by(|a, b| a.id < b.id)
            && seen.details.len() + usize::from(seen.left_out) == living
            && living + usize::from(seen.silent) == details;
        if adds_up { Ok(()) } else { Err(wrong()) }
    }

    /// Checks that no trace stayed dormant that was likely enough and would
    /// still have fitted in the tokens that are `left`.
    fn check_left_out(
        &self,
        now: Now,
        expected: &BTreeMap<&TraceId, f64>,
        seen: &Seen,
        left: TokenCount,
    ) -> Checked {
        let least = self.script.rules.waking().least_probability.as_f64() + CLOSE;
        let shown: BTreeSet<_> = seen
            .engrams
            .iter()
            .flat_map(SeenEngram::traces)
            .map(|trace| &trace.id)
            .collect();
        // A gist whose engram has details with words only gets what they leave, so
        // those tokens were there for any detail.
        let to_details = seen
            .engrams
            .iter()
            .filter_map(|engram| Some((self.engrams.get(&engram.id)?, engram.gist.as_ref()?)))
            .filter(|(engram, _)| engram.traces.iter().any(|t| t.is_living_detail(now)))
            .filter_map(|(engram, _)| Some(engram.traces.first()?.tokens))
            .fold(left, TokenCount::saturating_add);
        for engram in self.engrams.values().filter(|engram| engram.is_alive(now)) {
            for trace in &engram.traces {
                let could_wake = (trace.is_gist() || trace.is_living_detail(now))
                    && !shown.contains(&trace.id)
                    && expected
                        .get(&trace.id)
                        .is_some_and(|chance| *chance > least);
                let left = if trace.is_gist() { left } else { to_details };
                if could_wake && trace.tokens <= left {
                    return Err(DisagreementKind::LeftOut {
                        trace: trace.id.clone(),
                    });
                }
            }
        }
        Ok(())
    }
}

fn gist_of(id: &EngramId) -> TraceId {
    TraceId::new(id.clone(), TraceNumber::GIST)
}

fn thicker(a: Viscosity, b: Viscosity) -> Viscosity {
    if a < b { b } else { a }
}

fn missing(what: &'static str, trace: &TraceId) -> DisagreementKind {
    DisagreementKind::Missing {
        what,
        trace: trace.clone(),
    }
}

fn wrong_fade(change: &Change, faint_at: f64) -> DisagreementKind {
    DisagreementKind::WrongFade {
        change: Box::new(change.clone()),
        faint_at,
    }
}

fn total(tokens: impl Iterator<Item = TokenCount>) -> TokenCount {
    tokens.fold(TokenCount::ZERO, TokenCount::saturating_add)
}

fn check_strength(id: &TraceId, actual: Strength, expected: f64) -> Checked {
    check_number("strength", id, (actual.as_f64(), expected), CLOSE)
}

/// Checks when something will be too faint. If that has passed, it doesn't
/// matter when it was.
fn check_moment(now: Now, id: &TraceId, actual: Activity, life: &Life) -> Checked {
    let now = now.activity.as_f64();
    let (actual, expected) = (actual.as_f64().max(now), life.faint_at().max(now));
    check_number("moment to fade", id, (actual, expected), SLACK)
}

fn check_number(
    what: &'static str,
    trace: &TraceId,
    (actual, expected): (f64, f64),
    slack: f64,
) -> Checked {
    if (actual - expected).abs() < slack {
        Ok(())
    } else {
        Err(DisagreementKind::WrongNumber {
            what,
            trace: trace.clone(),
            actual,
            expected,
        })
    }
}
