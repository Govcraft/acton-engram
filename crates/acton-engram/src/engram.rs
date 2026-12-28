use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::change::Change;
use crate::error::EngramError;
use crate::experience::Experience;
use crate::fade_reason::FadeReason;
use crate::new_experience::NewExperience;
use crate::now::Now;
use crate::piece::Piece;
use crate::recalled::Recalled;
use crate::rules::Rules;
use crate::selection;
use crate::types::{
    Activity, Credit, Embedding, ExperienceId, MissedChance, PieceId, PieceNumber, RandomBytes,
    Time, TokenCount,
};

/// One memory: the experiences that are still alive, and the rules they fade
/// by.
///
/// Every call that depends on time takes [`Now`], the caller's real time and
/// activity. The same calls with the same arguments always give the same
/// results. A call that returns an error changes nothing.
///
/// Keep a separate `Engram` for each person or project whose memories must not
/// mix.
#[derive(Debug, Clone, PartialEq)]
pub struct Engram {
    rules: Rules,
    latest: Option<Now>,
    alive: BTreeMap<ExperienceId, Experience>,
}

impl Engram {
    /// Makes an empty memory.
    #[must_use]
    pub const fn new(rules: Rules) -> Self {
        Self {
            rules,
            latest: None,
            alive: BTreeMap::new(),
        }
    }

    /// Adds an experience, and removes the one it replaces.
    ///
    /// If the replaced experience has already faded, the new one just forms.
    ///
    /// # Errors
    ///
    /// Returns [`EngramError`] if either clock went back, an embedding has the
    /// wrong length, a piece's end date isn't after `now`, or `random` repeats
    /// the ID of an experience that is still alive.
    pub fn remember(
        &mut self,
        now: Now,
        random: RandomBytes,
        new: NewExperience,
    ) -> Result<Vec<Change>, EngramError> {
        self.check_clocks(now)?;
        self.check_pieces(now, &new)?;
        let id = ExperienceId::new(now.time, random)?;
        if self.alive.contains_key(&id) {
            return Err(EngramError::DuplicateId { id });
        }

        let mut changes = self.fade(now)?;
        let replaced = new
            .replaces()
            .and_then(|old| self.alive.remove_entry(old))
            .map(|(old, _)| Change::Superseded {
                old,
                by: id.clone(),
            });
        changes.push(Change::Formed {
            id: id.clone(),
            pieces: new.piece_count(),
        });
        changes.extend(replaced);
        let experience = Experience::form(new, now, self.rules.fading());
        self.alive.insert(id, experience);
        Ok(changes)
    }

    /// Finds the pieces most likely to be needed to answer `cue`, grouped by
    /// experience, oldest first.
    ///
    /// Pieces are chosen by the probability that each of their tokens buys.
    /// The gists and pieces together never cost more than `budget`, and part of
    /// it stays unspent when nothing else is likely enough.
    ///
    /// Recall changes nothing. To keep the pieces that helped, pass them to
    /// [`Engram::reinforce`].
    ///
    /// # Errors
    ///
    /// Returns [`EngramError`] if either clock went back, or `cue` has the wrong
    /// length.
    pub fn recall(
        &self,
        now: Now,
        cue: &Embedding,
        budget: TokenCount,
    ) -> Result<Vec<Recalled>, EngramError> {
        self.check_clocks(now)?;
        self.check_length(cue)?;
        let candidates = self
            .alive
            .iter()
            .flat_map(|(id, experience)| experience.candidates(id, now, cue, self.rules.matching()))
            .collect();
        Ok(selection::within_budget(candidates, budget)
            .into_iter()
            .filter_map(|(id, chosen)| {
                let experience = self.alive.get(id)?;
                Some(experience.recall(id, now, &chosen, self.rules.fading()))
            })
            .collect())
    }

    /// Strengthens pieces, each in proportion to its credit.
    ///
    /// The simplest credit is the probability that recall gave the piece.
    /// Pieces that are already gone are skipped, because a piece can fade
    /// between being recalled and earning credit. So is
    /// [`Credit::NONE`]. A piece that is listed twice is strengthened twice.
    ///
    /// # Errors
    ///
    /// Returns [`EngramError::TimeWentBack`] or
    /// [`EngramError::ActivityWentBack`] if either clock went back.
    pub fn reinforce(
        &mut self,
        now: Now,
        credit: &[(PieceId, Credit)],
    ) -> Result<Vec<Change>, EngramError> {
        let mut changes = self.fade(now)?;
        changes.extend(
            credit
                .iter()
                .filter(|(_, credit)| *credit > Credit::NONE)
                .filter_map(|(piece, credit)| self.strengthen(now, piece, *credit)),
        );
        Ok(changes)
    }

    /// Weakens pieces that had a chance to help and didn't, each in proportion
    /// to its missed chance.
    ///
    /// Pass only pieces that were recalled for an answer that has been checked.
    /// When pieces say nearly the same thing, check the answer without all of
    /// them at once. Removing one changes nothing while the others remain.
    ///
    /// Pieces that are already gone are skipped, and so is
    /// [`MissedChance::NONE`]. A piece that this makes too faint is gone at
    /// once.
    ///
    /// # Errors
    ///
    /// Returns [`EngramError::TimeWentBack`] or
    /// [`EngramError::ActivityWentBack`] if either clock went back.
    pub fn weaken(
        &mut self,
        now: Now,
        missed: &[(PieceId, MissedChance)],
    ) -> Result<Vec<Change>, EngramError> {
        let mut changes = self.fade(now)?;
        if self.rules.fading().missed_chance > Activity::NONE {
            changes.extend(
                missed
                    .iter()
                    .filter(|(_, missed)| *missed > MissedChance::NONE)
                    .filter_map(|(piece, missed)| self.wear(now, piece, *missed)),
            );
            changes.extend(self.fade(now)?);
        }
        Ok(changes)
    }

    /// Removes a whole experience, whatever its strength.
    ///
    /// Forgetting an experience that is already gone isn't an error, because it
    /// may have faded since the caller last saw it.
    ///
    /// # Errors
    ///
    /// Returns [`EngramError::TimeWentBack`] or
    /// [`EngramError::ActivityWentBack`] if either clock went back.
    pub fn forget(&mut self, now: Now, id: &ExperienceId) -> Result<Vec<Change>, EngramError> {
        let mut changes = self.fade(now)?;
        if let Some((id, _)) = self.alive.remove_entry(id) {
            changes.push(Change::Forgotten { id });
        }
        Ok(changes)
    }

    /// Removes the pieces that have faded by `now`.
    ///
    /// Each piece is reported with when it faded, not when it was noticed. End
    /// dates come first, by time, then faint pieces, by activity. The other
    /// calls that change a memory do this first, so calling it is only needed
    /// to learn about fading as it happens. Calling it more often never changes
    /// which pieces are alive.
    ///
    /// # Errors
    ///
    /// Returns [`EngramError::TimeWentBack`] or
    /// [`EngramError::ActivityWentBack`] if either clock went back.
    pub fn fade(&mut self, now: Now) -> Result<Vec<Change>, EngramError> {
        self.check_clocks(now)?;
        self.latest = Some(now);
        let mut faded = self.faded_by(now);
        faded.sort_unstable();
        Ok(faded
            .into_iter()
            .flat_map(|(reason, piece)| self.remove(reason, piece))
            .collect())
    }

    /// Returns the next end date, or `None` if no living piece has one.
    ///
    /// A caller that wants to act on it can sleep until then.
    #[must_use]
    pub fn next_end_date(&self) -> Option<Time> {
        self.living()
            .filter_map(|piece| piece.content().ends_at())
            .min()
    }

    /// Returns the activity at which the next piece will be too faint, or
    /// `None` if nothing is alive.
    ///
    /// An end date can remove the piece sooner.
    #[must_use]
    pub fn next_faint(&self) -> Option<Activity> {
        self.living().map(Piece::faint_at).min()
    }

    /// Lists the pieces that are alive as of the last change, oldest first.
    pub fn pieces(&self) -> impl Iterator<Item = PieceId> {
        self.alive.iter().flat_map(|(id, experience)| {
            experience
                .pieces()
                .map(|(number, _)| PieceId::new(id.clone(), number))
        })
    }

    fn living(&self) -> impl Iterator<Item = &Piece> {
        self.alive
            .values()
            .flat_map(Experience::pieces)
            .map(|(_, piece)| piece)
    }

    fn faded_by(&self, now: Now) -> Vec<(FadeReason, PieceId)> {
        self.alive
            .iter()
            .flat_map(|(id, experience)| {
                experience.pieces().filter_map(move |(number, piece)| {
                    let reason = piece.faded(now)?;
                    Some((reason, PieceId::new(id.clone(), number)))
                })
            })
            .collect()
    }

    fn remove(
        &mut self,
        reason: FadeReason,
        piece: PieceId,
    ) -> impl Iterator<Item = Change> + use<> {
        let id = piece.experience();
        let ended = self
            .alive
            .get_mut(id)
            .is_some_and(|experience| !experience.remove(piece.number()))
            .then(|| self.alive.remove_entry(id))
            .flatten()
            .map(|(id, _)| Change::Ended { id });
        core::iter::once(Change::PieceFaded { piece, reason }).chain(ended)
    }

    fn strengthen(&mut self, now: Now, piece: &PieceId, credit: Credit) -> Option<Change> {
        let done = self
            .alive
            .get_mut(piece.experience())?
            .piece_mut(piece.number())?
            .strengthen(now.activity, credit, self.rules.fading());
        Some(Change::Reinforced {
            piece: piece.clone(),
            before: done.before,
            after: done.after,
            faint_at: done.faint_at,
        })
    }

    fn wear(&mut self, now: Now, piece: &PieceId, missed: MissedChance) -> Option<Change> {
        let done = self
            .alive
            .get_mut(piece.experience())?
            .piece_mut(piece.number())?
            .weaken(now.activity, missed, self.rules.fading());
        Some(Change::Weakened {
            piece: piece.clone(),
            before: done.before,
            after: done.after,
            faint_at: done.faint_at,
        })
    }

    fn check_clocks(&self, now: Now) -> Result<(), EngramError> {
        match self.latest {
            Some(latest) if now.time < latest.time => Err(EngramError::TimeWentBack {
                latest: latest.time,
                given: now.time,
            }),
            Some(latest) if now.activity < latest.activity => Err(EngramError::ActivityWentBack {
                latest: latest.activity,
                given: now.activity,
            }),
            _ => Ok(()),
        }
    }

    fn check_pieces(&self, now: Now, new: &NewExperience) -> Result<(), EngramError> {
        for (piece, number) in new.pieces().iter().zip(0..=u16::MAX) {
            self.check_length(piece.embedding())?;
            if let Some(ends_at) = piece.ends_at().filter(|ends_at| *ends_at <= now.time) {
                return Err(EngramError::AlreadyEnded {
                    piece: PieceNumber::new(number),
                    ends_at,
                    now: now.time,
                });
            }
        }
        Ok(())
    }

    fn check_length(&self, embedding: &Embedding) -> Result<(), EngramError> {
        let expected = self.rules.matching().embedding_length;
        let actual = embedding.length();
        if actual == expected {
            Ok(())
        } else {
            Err(EngramError::WrongEmbeddingLength { expected, actual })
        }
    }
}
