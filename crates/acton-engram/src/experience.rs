use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::matching;
use crate::new_experience::NewExperience;
use crate::now::Now;
use crate::piece::Piece;
use crate::recalled::{Recalled, RecalledPiece};
use crate::rules::{FadeSettings, MatchSettings};
use crate::selection::{Candidate, Chosen};
use crate::types::{Embedding, ExperienceId, MemoryText, PieceId, PieceNumber, Time, TokenCount};

/// An experience with at least one piece still alive.
#[derive(Debug, Clone, PartialEq)]
pub struct Experience {
    formed_at: Time,
    formed_with: u16,
    gist: MemoryText,
    gist_tokens: TokenCount,
    pieces: BTreeMap<PieceNumber, Piece>,
}

impl Experience {
    pub fn form(new: NewExperience, now: Now, rules: &FadeSettings) -> Self {
        let formed_with = new.piece_count();
        let (gist, gist_tokens, pieces) = new.into_parts();
        Self {
            formed_at: now.time,
            formed_with,
            gist,
            gist_tokens,
            pieces: pieces
                .into_iter()
                .zip(0..=u16::MAX)
                .map(|(piece, number)| {
                    (
                        PieceNumber::new(number),
                        Piece::form(piece, now.activity, rules),
                    )
                })
                .collect(),
        }
    }

    pub fn pieces(&self) -> impl Iterator<Item = (PieceNumber, &Piece)> {
        self.pieces.iter().map(|(number, piece)| (*number, piece))
    }

    pub fn piece_mut(&mut self, number: PieceNumber) -> Option<&mut Piece> {
        self.pieces.get_mut(&number)
    }

    /// Removes a piece, and returns whether any are left.
    pub fn remove(&mut self, number: PieceNumber) -> bool {
        self.pieces.remove(&number);
        !self.pieces.is_empty()
    }

    /// Lists the pieces alive at `now` that are likely enough to be recalled.
    pub fn candidates<'memory>(
        &'memory self,
        id: &'memory ExperienceId,
        now: Now,
        cue: &Embedding,
        rules: &MatchSettings,
    ) -> impl Iterator<Item = Candidate<'memory>> {
        self.pieces_at(now)
            .map(move |(number, piece)| Candidate {
                experience: id,
                number,
                probability: matching::probability(cue, piece.content().embedding(), rules),
                tokens: piece.content().tokens(),
                gist_tokens: self.gist_tokens,
            })
            .filter(|candidate| candidate.probability >= rules.least_probability)
    }

    /// Copies out the pieces that were chosen.
    pub fn recall(
        &self,
        id: &ExperienceId,
        now: Now,
        chosen: &Chosen<'_>,
        rules: &FadeSettings,
    ) -> Recalled {
        let alive = count(self.pieces_at(now));
        Recalled {
            id: id.clone(),
            formed_at: self.formed_at,
            gist: self.gist.clone(),
            pieces: chosen
                .pieces
                .iter()
                .filter_map(|candidate| {
                    let piece = self.pieces.get(&candidate.number)?;
                    Some(RecalledPiece {
                        id: PieceId::new(id.clone(), candidate.number),
                        text: piece.content().text().clone(),
                        probability: candidate.probability,
                        strength: piece.strength_at(now.activity, rules),
                    })
                })
                .collect::<Vec<_>>(),
            faded: self.formed_with.saturating_sub(alive),
            left_out: alive.saturating_sub(count(chosen.pieces.iter())),
            tokens: chosen.tokens,
        }
    }

    /// Lists the pieces alive at `now`. A piece that has faded isn't, even if
    /// nothing has removed it yet.
    fn pieces_at(&self, now: Now) -> impl Iterator<Item = (PieceNumber, &Piece)> {
        self.pieces().filter(move |(_, piece)| piece.is_alive(now))
    }
}

/// Counts pieces, of which an experience never has more than a `u16` can hold.
fn count<T>(pieces: impl Iterator<Item = T>) -> u16 {
    pieces.fold(0, |count: u16, _| count.saturating_add(1))
}
