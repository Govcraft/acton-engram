//! A second model of fading, written separately, that checks the memory.
//!
//! It works from what the script asked for and what the memory reported. It
//! uses the standard library's math instead of `libm`, and half-lives instead
//! of the memory's formula, so a mistake would have to be made twice in
//! different ways to go unnoticed.

mod disagreement;
mod piece;

use std::collections::BTreeMap;

use acton_engram::{
    Change, Credit, ExperienceId, FadeReason, NewExperience, PieceId, PieceNumber, Recalled,
    Strength, Time, TokenCount,
};

pub use disagreement::{Disagreement, DisagreementKind};

use crate::run::{Action, Run, Step};
use crate::script::Script;
use piece::ShadowPiece;

/// Checks a whole run against the second model.
///
/// # Errors
///
/// Returns the first [`Disagreement`].
pub fn verify(script: &Script, run: &Run) -> Result<(), Disagreement> {
    let mut shadow = Shadow {
        script,
        alive: BTreeMap::new(),
    };
    for step in &run.steps {
        shadow.follow(step).map_err(|kind| Disagreement {
            now: step.now,
            kind,
        })?;
    }
    if shadow.pieces().eq(run.alive.iter().cloned()) {
        Ok(())
    } else {
        Err(Disagreement {
            now: run.steps.last().map_or(script.starts_at, |step| step.now),
            kind: DisagreementKind::WrongSurvivors,
        })
    }
}

type Checked = Result<(), DisagreementKind>;

struct Shadow<'script> {
    script: &'script Script,
    alive: BTreeMap<ExperienceId, ShadowExperience>,
}

struct ShadowExperience {
    formed_with: u16,
    gist_tokens: TokenCount,
    pieces: BTreeMap<PieceNumber, ShadowPiece>,
}

impl Shadow<'_> {
    fn pieces(&self) -> impl Iterator<Item = PieceId> {
        self.alive.iter().flat_map(|(id, experience)| {
            experience
                .pieces
                .keys()
                .map(|number| PieceId::new(id.clone(), *number))
        })
    }

    /// Milliseconds after the script began.
    fn clock(&self, time: Time) -> f64 {
        time.since(self.script.starts_at).as_secs_f64() * 1_000.0
    }

    fn follow(&mut self, step: &Step) -> Checked {
        for change in &step.changes {
            self.apply(step, change)?;
        }
        match &step.action {
            Action::Recall { found } => return self.check_recall(step.now, found),
            Action::Reinforce { credit } => self.check_strengthened(credit, &step.changes)?,
            Action::Remember { new } => self.check_gone(new.replaces())?,
            Action::Forget { id } => self.check_gone(Some(id))?,
            Action::Fade => {}
        }
        self.check_nothing_is_overdue(step.now)
    }

    fn apply(&mut self, step: &Step, change: &Change) -> Checked {
        match (change, &step.action) {
            (Change::PieceFaded { piece, at, reason }, _) => {
                self.fade(step.now, piece, *at, *reason)
            }
            (Change::Ended { id, .. }, _) => self.end(id),
            (Change::Formed { id, pieces }, Action::Remember { new }) => {
                self.form(step.now, id, *pieces, new)
            }
            (Change::Superseded { old, by }, Action::Remember { new })
                if new.replaces() == Some(old) && self.alive.contains_key(by) =>
            {
                self.remove(old)
            }
            (Change::Forgotten { id }, Action::Forget { id: asked }) if id == asked => {
                self.remove(id)
            }
            (
                Change::Reinforced {
                    piece,
                    before,
                    after,
                    ..
                },
                Action::Reinforce { credit },
            ) => {
                let earned = credit
                    .iter()
                    .find_map(|(id, credit)| (id == piece).then_some(*credit))
                    .ok_or(DisagreementKind::WrongPiecesStrengthened)?;
                self.strengthen(step.now, piece, earned, (*before, *after))
            }
            (
                Change::Formed { id, .. }
                | Change::Forgotten { id }
                | Change::Superseded { old: id, .. },
                _,
            ) => Err(DisagreementKind::UnexpectedChange { id: id.clone() }),
            _ => Err(DisagreementKind::WrongPiecesStrengthened),
        }
    }

    fn form(&mut self, now: Time, id: &ExperienceId, pieces: u16, new: &NewExperience) -> Checked {
        if pieces != new.piece_count() {
            return Err(DisagreementKind::UnexpectedChange { id: id.clone() });
        }
        let pieces = new
            .pieces()
            .iter()
            .zip(0..=u16::MAX)
            .map(|(piece, number)| {
                let ends_at = piece.ends_at().map(|ends_at| self.clock(ends_at));
                let piece =
                    ShadowPiece::form(piece, self.clock(now), ends_at, self.script.rules.fading());
                (PieceNumber::new(number), piece)
            })
            .collect();
        let experience = ShadowExperience {
            formed_with: new.piece_count(),
            gist_tokens: new.gist_tokens(),
            pieces,
        };
        match self.alive.insert(id.clone(), experience) {
            None => Ok(()),
            Some(_) => Err(DisagreementKind::UnexpectedChange { id: id.clone() }),
        }
    }

    fn fade(&mut self, now: Time, id: &PieceId, at: Time, reason: FadeReason) -> Checked {
        let clock = self.clock(at);
        let piece = self
            .alive
            .get_mut(id.experience())
            .and_then(|experience| experience.pieces.remove(&id.number()))
            .ok_or_else(|| DisagreementKind::NotAlive { piece: id.clone() })?;
        if at > now || !piece.could_fade_at(clock) {
            return Err(DisagreementKind::FadedAtWrongTime {
                piece: id.clone(),
                at,
                expected: piece.gone_at(),
            });
        }
        if !piece.could_fade_because(reason) {
            return Err(DisagreementKind::WrongReason {
                piece: id.clone(),
                reason,
            });
        }
        Ok(())
    }

    fn end(&mut self, id: &ExperienceId) -> Checked {
        match self.alive.remove(id) {
            Some(experience) if experience.pieces.is_empty() => Ok(()),
            _ => Err(DisagreementKind::WrongEnding { id: id.clone() }),
        }
    }

    fn remove(&mut self, id: &ExperienceId) -> Checked {
        match self.alive.remove(id) {
            Some(_) => Ok(()),
            None => Err(DisagreementKind::UnexpectedChange { id: id.clone() }),
        }
    }

    fn strengthen(
        &mut self,
        now: Time,
        id: &PieceId,
        credit: Credit,
        (before, after): (Strength, Strength),
    ) -> Checked {
        let clock = self.clock(now);
        let rules = self.script.rules.fading();
        let piece = self
            .alive
            .get_mut(id.experience())
            .and_then(|experience| experience.pieces.get_mut(&id.number()))
            .ok_or_else(|| DisagreementKind::NotAlive { piece: id.clone() })?;
        check_strength(id, before, piece.strength(clock, rules))?;
        check_strength(id, after, piece.strengthen(clock, credit, rules))
    }

    fn check_strengthened(&self, credit: &[(PieceId, Credit)], changes: &[Change]) -> Checked {
        let expected = credit
            .iter()
            .filter(|(id, credit)| *credit > Credit::NONE && self.piece(id).is_some())
            .map(|(id, _)| id);
        let actual = changes.iter().filter_map(|change| match change {
            Change::Reinforced { piece, .. } => Some(piece),
            _ => None,
        });
        if expected.eq(actual) {
            Ok(())
        } else {
            Err(DisagreementKind::WrongPiecesStrengthened)
        }
    }

    fn check_gone(&self, id: Option<&ExperienceId>) -> Checked {
        match id {
            Some(id) if self.alive.contains_key(id) => {
                Err(DisagreementKind::UnexpectedChange { id: id.clone() })
            }
            _ => Ok(()),
        }
    }

    fn check_nothing_is_overdue(&self, now: Time) -> Checked {
        let clock = self.clock(now);
        for (id, experience) in &self.alive {
            if experience.pieces.is_empty() {
                return Err(DisagreementKind::WrongEnding { id: id.clone() });
            }
            for (number, piece) in &experience.pieces {
                if piece.is_overdue(clock) {
                    return Err(DisagreementKind::Overdue {
                        piece: PieceId::new(id.clone(), *number),
                    });
                }
            }
        }
        Ok(())
    }

    fn check_recall(&self, now: Time, found: &[Recalled]) -> Checked {
        let spent = total(found.iter().map(|experience| experience.tokens));
        if spent > self.script.budget {
            return Err(DisagreementKind::OverBudget { spent });
        }
        found
            .iter()
            .try_for_each(|recalled| self.check_recalled(now, recalled))
    }

    fn check_recalled(&self, now: Time, recalled: &Recalled) -> Checked {
        let wrong = || DisagreementKind::WrongAccount {
            id: recalled.id.clone(),
        };
        let clock = self.clock(now);
        let experience = self.alive.get(&recalled.id).ok_or_else(wrong)?;
        let mut tokens = experience.gist_tokens;
        for piece in &recalled.pieces {
            let expected = self
                .piece(&piece.id)
                .filter(|piece| piece.gone_at() > clock)
                .ok_or_else(|| DisagreementKind::NotAlive {
                    piece: piece.id.clone(),
                })?;
            let strength = expected.strength(clock, self.script.rules.fading());
            check_strength(&piece.id, piece.strength, strength)?;
            tokens = tokens.saturating_add(expected.tokens());
        }

        let alive = experience
            .pieces
            .values()
            .filter(|piece| piece.gone_at() > clock)
            .count();
        let shown = recalled.pieces.len();
        let adds_up = recalled.tokens == tokens
            && shown > 0
            && recalled.pieces.is_sorted_by(|a, b| a.id < b.id)
            && shown + usize::from(recalled.left_out) == alive
            && alive + usize::from(recalled.faded) == usize::from(experience.formed_with);
        if adds_up { Ok(()) } else { Err(wrong()) }
    }

    fn piece(&self, id: &PieceId) -> Option<&ShadowPiece> {
        self.alive.get(id.experience())?.pieces.get(&id.number())
    }
}

fn total(tokens: impl Iterator<Item = TokenCount>) -> TokenCount {
    tokens.fold(TokenCount::ZERO, TokenCount::saturating_add)
}

fn check_strength(piece: &PieceId, actual: Strength, expected: f64) -> Checked {
    if (actual.as_f64() - expected).abs() < 1e-9 {
        Ok(())
    } else {
        Err(DisagreementKind::WrongStrength {
            piece: piece.clone(),
            actual: actual.as_f64(),
            expected,
        })
    }
}
