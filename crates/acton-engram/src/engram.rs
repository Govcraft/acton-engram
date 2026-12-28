use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::change::Change;
use crate::error::EngramError;
use crate::experience::Experience;
use crate::fade_reason::FadeReason;
use crate::new_experience::NewExperience;
use crate::recalled::Recalled;
use crate::rules::Rules;
use crate::selection;
use crate::types::{
    Credit, Embedding, ExperienceId, PieceId, PieceNumber, RandomBytes, Time, TokenCount,
};

/// One memory: the experiences that are still alive, and the rules they fade
/// by.
///
/// Every call that depends on time takes `now`. The same calls with the same
/// arguments always give the same results. A call that returns an error changes
/// nothing.
///
/// Keep a separate `Engram` for each person or project whose memories must not
/// mix.
#[derive(Debug, Clone, PartialEq)]
pub struct Engram {
    rules: Rules,
    latest: Option<Time>,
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
    /// Returns [`EngramError`] if `now` is earlier than a time already seen, an
    /// embedding has the wrong length, a piece's end date isn't after `now`, or
    /// `random` repeats the ID of an experience that is still alive.
    pub fn remember(
        &mut self,
        now: Time,
        random: RandomBytes,
        new: NewExperience,
    ) -> Result<Vec<Change>, EngramError> {
        self.check_time(now)?;
        self.check_pieces(now, &new)?;
        let id = ExperienceId::new(now, random)?;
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
    /// Returns [`EngramError`] if `now` is earlier than a time already seen, or
    /// `cue` has the wrong length.
    pub fn recall(
        &self,
        now: Time,
        cue: &Embedding,
        budget: TokenCount,
    ) -> Result<Vec<Recalled>, EngramError> {
        self.check_time(now)?;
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
    /// Returns [`EngramError::TimeWentBack`] if `now` is earlier than a time
    /// already seen.
    pub fn reinforce(
        &mut self,
        now: Time,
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

    /// Removes a whole experience, whatever its strength.
    ///
    /// Forgetting an experience that is already gone isn't an error, because it
    /// may have faded since the caller last saw it.
    ///
    /// # Errors
    ///
    /// Returns [`EngramError::TimeWentBack`] if `now` is earlier than a time
    /// already seen.
    pub fn forget(&mut self, now: Time, id: &ExperienceId) -> Result<Vec<Change>, EngramError> {
        let mut changes = self.fade(now)?;
        if let Some((id, _)) = self.alive.remove_entry(id) {
            changes.push(Change::Forgotten { id });
        }
        Ok(changes)
    }

    /// Removes the pieces that have faded by `now`.
    ///
    /// Each piece is reported at the moment it faded, in order of time. The
    /// other calls that change a memory do this first, so calling it is only
    /// needed to learn about fading as it happens.
    ///
    /// # Errors
    ///
    /// Returns [`EngramError::TimeWentBack`] if `now` is earlier than a time
    /// already seen.
    pub fn fade(&mut self, now: Time) -> Result<Vec<Change>, EngramError> {
        self.check_time(now)?;
        self.latest = Some(now);
        let mut faded = self.faded_by(now);
        faded.sort_unstable_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        Ok(faded
            .into_iter()
            .flat_map(|(at, piece, reason)| self.remove(at, piece, reason))
            .collect())
    }

    /// Returns when the next piece will fade, or `None` if nothing is alive.
    ///
    /// A caller can sleep until then, and a simulation can jump to it.
    #[must_use]
    pub fn next_fade(&self) -> Option<Time> {
        self.alive
            .values()
            .flat_map(Experience::pieces)
            .map(|(_, piece)| piece.fades_at())
            .min()
    }

    /// Lists the pieces that are alive as of the last change, oldest first.
    pub fn pieces(&self) -> impl Iterator<Item = PieceId> {
        self.alive.iter().flat_map(|(id, experience)| {
            experience
                .pieces()
                .map(|(number, _)| PieceId::new(id.clone(), number))
        })
    }

    fn faded_by(&self, now: Time) -> Vec<(Time, PieceId, FadeReason)> {
        self.alive
            .iter()
            .flat_map(|(id, experience)| {
                experience
                    .pieces()
                    .filter(move |(_, piece)| piece.fades_at() <= now)
                    .map(|(number, piece)| {
                        let id = PieceId::new(id.clone(), number);
                        (piece.fades_at(), id, piece.fade_reason())
                    })
            })
            .collect()
    }

    fn remove(
        &mut self,
        at: Time,
        piece: PieceId,
        reason: FadeReason,
    ) -> impl Iterator<Item = Change> + use<> {
        let id = piece.experience();
        let ended = self
            .alive
            .get_mut(id)
            .is_some_and(|experience| !experience.remove(piece.number()))
            .then(|| self.alive.remove_entry(id))
            .flatten()
            .map(|(id, _)| Change::Ended { id, at });
        core::iter::once(Change::PieceFaded { piece, at, reason }).chain(ended)
    }

    fn strengthen(&mut self, now: Time, piece: &PieceId, credit: Credit) -> Option<Change> {
        let done = self
            .alive
            .get_mut(piece.experience())?
            .piece_mut(piece.number())?
            .strengthen(now, credit, self.rules.fading());
        Some(Change::Reinforced {
            piece: piece.clone(),
            before: done.before,
            after: done.after,
            fades_at: done.fades_at,
        })
    }

    fn check_time(&self, now: Time) -> Result<(), EngramError> {
        match self.latest {
            Some(latest) if now < latest => Err(EngramError::TimeWentBack { latest, given: now }),
            _ => Ok(()),
        }
    }

    fn check_pieces(&self, now: Time, new: &NewExperience) -> Result<(), EngramError> {
        for (piece, number) in new.pieces().iter().zip(0..=u16::MAX) {
            self.check_length(piece.embedding())?;
            if let Some(ends_at) = piece.ends_at().filter(|ends_at| *ends_at <= now) {
                return Err(EngramError::AlreadyEnded {
                    piece: PieceNumber::new(number),
                    ends_at,
                    now,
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
