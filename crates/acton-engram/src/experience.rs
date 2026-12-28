use alloc::collections::BTreeMap;

use crate::new_experience::NewExperience;
use crate::piece::Piece;
use crate::rules::FadeSettings;
use crate::types::{PieceNumber, Time};

/// An experience with at least one piece still alive.
#[derive(Debug, Clone, PartialEq)]
pub struct Experience {
    pieces: BTreeMap<PieceNumber, Piece>,
}

impl Experience {
    pub fn form(new: NewExperience, now: Time, rules: &FadeSettings) -> Self {
        let (_, pieces) = new.into_pieces();
        Self {
            pieces: pieces
                .into_iter()
                .zip(0..=u16::MAX)
                .map(|(piece, number)| (PieceNumber::new(number), Piece::form(piece, now, rules)))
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
}
