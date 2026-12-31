/// A word of a text, and how rare it is in a [`Vocabulary`](crate::Vocabulary).
///
/// It doesn't hold the word, but a number made from it. The same word always
/// gives the same number, on every machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keyword {
    number: u64,
    details: u32,
    rarity: f64,
}

impl Keyword {
    pub(crate) const fn new(number: u64, details: u32, rarity: f64) -> Self {
        Self {
            number,
            details,
            rarity,
        }
    }

    /// Returns the number that stands for the word.
    #[must_use]
    pub const fn number(self) -> u64 {
        self.number
    }

    /// Returns how many details had the word. For a word that none had this is 1,
    /// so that it isn't endlessly rare.
    #[must_use]
    pub const fn details(self) -> u32 {
        self.details
    }

    /// Returns `ln(1 + details / details with it)`.
    #[must_use]
    pub const fn rarity(self) -> f64 {
        self.rarity
    }
}
