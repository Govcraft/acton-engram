use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::fmt;

use crate::keyword::Keyword;
use crate::saving::{InvalidSave, Reader, Writer, checksum, impossible};
use crate::types::Viscosity;

/// The form that [`Vocabulary::save`] writes. Raise it when anything that is
/// written changes.
const VERSION: u32 = 1;

/// The rarity, compared with the mean, that a text without any known letter or
/// digit gets. A viscosity has to be above 0.
const LEAST: f64 = 0.01;

/// Which words a conversation has had so far, and how often. It gives a new
/// detail a higher [`Viscosity`], the rarer its words are.
///
/// [`Memory::make_room`] drops first what would become too faint first, so
/// viscosity decides what an old memory still knows. A memory that kept the
/// details with the rarest words answered much better in our tests than one that
/// kept details by chance. This is the rule of those tests:
///
/// 1. A word is as rare as `ln(1 + details so far ÷ details with it)`.
/// 2. A detail is as rare as the mean of its words.
/// 3. Its viscosity is `(its rarity ÷ the mean rarity of all details so far)²`.
///
/// The division matters because every word looks less rare while little has
/// been said. Without it, the newest details would always last longest.
///
/// A word is a run of letters and digits, and capitals don't count. Reducing
/// words to their stems first made no difference in our tests, which were in
/// English. Text in a language that doesn't put spaces between words needs
/// another rule.
///
/// Keep one of these for each [`Memory`], beside it. It never forgets a word,
/// but it doesn't hold any either: it keeps a number made from each. Someone who
/// has those numbers can still check whether a word that they guess was said.
///
/// ```
/// use acton_engram::Vocabulary;
///
/// let mut vocabulary = Vocabulary::new();
/// vocabulary.hear(["That sounds good.", "That sounds great."]);
/// let viscosities = vocabulary.hear(["That sounds good.", "Peanuts make me ill."]);
/// assert!(viscosities[1] > viscosities[0]);
/// ```
///
/// [`Memory`]: crate::Memory
/// [`Memory::make_room`]: crate::Memory::make_room
#[derive(Clone, PartialEq)]
pub struct Vocabulary {
    /// How many details had each word, by the hash of the word.
    having: BTreeMap<u64, u32>,
    details: u32,
    /// The sum of the rarities that the details had when they were heard.
    rarities: f64,
}

/// The error for bytes that no vocabulary can be loaded from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidVocabulary {
    what: &'static str,
}

impl fmt::Display for InvalidVocabulary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the saved vocabulary can't be loaded: {}; use bytes that Vocabulary::save made",
            self.what
        )
    }
}

impl core::error::Error for InvalidVocabulary {}

impl From<InvalidSave> for InvalidVocabulary {
    fn from(error: InvalidSave) -> Self {
        match error {
            InvalidSave::Impossible { what } => Self { what },
            _ => Self {
                what: "it isn't a vocabulary",
            },
        }
    }
}

impl fmt::Debug for Vocabulary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Vocabulary({} words in {} details)",
            self.having.len(),
            self.details
        )
    }
}

impl Default for Vocabulary {
    fn default() -> Self {
        Self::new()
    }
}

impl Vocabulary {
    /// Makes a vocabulary for a conversation in which nothing was said yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            having: BTreeMap::new(),
            details: 0,
            rarities: 0.0,
        }
    }

    /// Hears the details of one message, and returns a viscosity for each of
    /// them, in order.
    ///
    /// Pass every detail once, when its engram is made. All of them count before
    /// the first gets its viscosity, so their order only matters a little.
    pub fn hear<'text>(&mut self, details: impl IntoIterator<Item = &'text str>) -> Vec<Viscosity> {
        let details: Vec<Vec<u64>> = details.into_iter().map(words).collect();
        for words in &details {
            self.details = self.details.saturating_add(1);
            let once: BTreeSet<u64> = words.iter().copied().collect();
            for word in once {
                let having = self.having.entry(word).or_default();
                *having = having.saturating_add(1);
            }
        }
        let before = self.details - u32::try_from(details.len()).unwrap_or(self.details);
        (before + 1..)
            .zip(&details)
            .map(|(heard, words)| {
                let rarity = self.rarity(words);
                self.rarities += rarity;
                let mean = self.rarities / f64::from(heard);
                let share = if mean > 0.0 { rarity / mean } else { 1.0 };
                let share = share.max(LEAST);
                Viscosity::new(share * share).unwrap_or(Viscosity::NORMAL)
            })
            .collect()
    }

    /// Returns every word of a text once, with how rare it is so far.
    ///
    /// Give these to an embedding as weighted keywords, or use them to see which
    /// words of an answer can only come from one detail. This doesn't count as
    /// hearing the text.
    #[must_use]
    pub fn keywords(&self, text: &str) -> Vec<Keyword> {
        let once: BTreeSet<u64> = words(text).into_iter().collect();
        once.into_iter()
            .map(|word| {
                let having = self.having.get(&word).copied().unwrap_or(1);
                Keyword::new(word, having, self.rarity_of(having))
            })
            .collect()
    }

    /// Returns how many details it has heard.
    #[must_use]
    pub const fn details(&self) -> u32 {
        self.details
    }

    /// How rare a word is that this many details have.
    fn rarity_of(&self, having: u32) -> f64 {
        libm::log1p(f64::from(self.details) / f64::from(having))
    }

    /// The mean of `ln(1 + details / details with it)` over the words.
    fn rarity(&self, words: &[u64]) -> f64 {
        let sum: f64 = words
            .iter()
            .filter_map(|word| self.having.get(word))
            .map(|having| self.rarity_of(*having))
            .sum();
        sum / f64::from(u32::try_from(words.len().max(1)).unwrap_or(u32::MAX))
    }

    /// Copies the vocabulary into bytes. They hold no words, but someone can
    /// check whether a word that they guess was said.
    ///
    /// The same vocabulary gives the same bytes every time, on every machine.
    #[must_use]
    pub fn save(&self) -> Vec<u8> {
        let mut writer = Writer::new();
        writer.u32(VERSION);
        writer.u32(self.details);
        writer.f64(self.rarities);
        writer.list(self.having.iter(), |writer, (word, having)| {
            writer.u64(*word);
            writer.u32(*having);
        });
        let mut bytes = writer.into_bytes();
        let sum = checksum(&bytes);
        bytes.extend(sum.to_le_bytes());
        bytes
    }

    /// Makes a vocabulary from the bytes of [`Vocabulary::save`].
    ///
    /// # Errors
    ///
    /// Returns [`InvalidVocabulary`] if the bytes are damaged, or if another
    /// version of this crate saved them in a form that this one can't read.
    pub fn load(bytes: &[u8]) -> Result<Self, InvalidVocabulary> {
        let (sealed, sum) = bytes
            .split_last_chunk()
            .ok_or(impossible("it is too short"))?;
        if u64::from_le_bytes(*sum) != checksum(sealed) {
            return Err(impossible("it has changed since it was saved").into());
        }
        let mut reader = Reader::new(sealed);
        if reader.u32()? != VERSION {
            return Err(impossible("another version of acton-engram saved it").into());
        }
        let details = reader.u32()?;
        let rarities = reader.f64()?;
        let having = reader.list(|reader| Ok((reader.u64()?, reader.u32()?)))?;
        reader.finish()?;
        let counted = having.iter().all(|(_, n)| (1..=details).contains(n));
        if !counted || !rarities.is_finite() || rarities < 0.0 {
            return Err(impossible("its counts don't fit together").into());
        }
        Ok(Self {
            having: having.into_iter().collect(),
            details,
            rarities,
        })
    }
}

/// The hashes of the words of a text, in order.
fn words(text: &str) -> Vec<u64> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut bytes = Vec::new();
            for letter in word.chars().flat_map(char::to_lowercase) {
                bytes.extend(letter.encode_utf8(&mut [0; 4]).as_bytes());
            }
            checksum(&bytes)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(viscosities: &[Viscosity]) -> Vec<f64> {
        viscosities.iter().map(|one| one.as_f64()).collect()
    }

    #[test]
    fn viscosity_follows_the_rule() {
        let mut vocabulary = Vocabulary::new();
        assert_eq!(values(&vocabulary.hear(["red hat"])), [1.0]);
        // Now "hat" is in both details, and "blue" in one of them.
        let blue = f64::midpoint(libm::log1p(2.0), libm::log1p(1.0));
        let mean = f64::midpoint(libm::log1p(1.0), blue);
        let found = values(&vocabulary.hear(["Blue HAT!"]));
        assert!((found[0] - (blue / mean) * (blue / mean)).abs() < 1e-12);
    }

    #[test]
    fn keywords_know_how_rare_they_are() {
        let mut vocabulary = Vocabulary::new();
        vocabulary.hear(["a red hat", "a blue hat"]);
        let rarity = |text| -> Vec<f64> {
            let found = vocabulary.keywords(text);
            found.iter().map(|word| word.rarity()).collect()
        };
        assert_eq!(rarity("Hat, hat!"), [libm::log1p(1.0)]);
        assert_eq!(rarity("red"), [libm::log1p(2.0)]);
        assert_eq!(rarity("unheard"), rarity("red"));
        assert_eq!(rarity("?"), []);
        assert_eq!(vocabulary.details(), 2);
        let details = |text| vocabulary.keywords(text).first().map(|word| word.details());
        assert_eq!(details("hat"), Some(2));
        assert_eq!(details("unheard"), Some(1));
    }

    #[test]
    fn a_word_counts_once_for_each_detail() {
        let (mut once, mut twice) = (Vocabulary::new(), Vocabulary::new());
        once.hear(["very good"]);
        twice.hear(["very very good"]);
        assert_eq!(once.having, twice.having);
    }

    #[test]
    fn a_text_without_words_gets_the_least() {
        let mut vocabulary = Vocabulary::new();
        assert_eq!(values(&vocabulary.hear(["…"])), [1.0]);
        assert_eq!(values(&vocabulary.hear(["a hat", "?!"]))[1], LEAST * LEAST);
        assert_eq!(vocabulary.hear([]), Vec::new());
    }

    #[test]
    fn letters_of_any_script_make_words() {
        assert_eq!(words("Ärger, ÄRGER ärger").len(), 3);
        assert_eq!(words("Ärger")[0], words("ÄRGER")[0]);
        assert_eq!(words("Мир и труд").len(), 3);
    }

    #[test]
    fn a_saved_vocabulary_goes_on_as_before() -> Result<(), InvalidVocabulary> {
        let mut vocabulary = Vocabulary::new();
        vocabulary.hear(["I saw Ann", "on Friday"]);
        let mut loaded = Vocabulary::load(&vocabulary.save())?;
        assert_eq!(loaded, vocabulary);
        assert_eq!(loaded.hear(["Ann called"]), vocabulary.hear(["Ann called"]));
        Ok(())
    }

    #[test]
    fn damaged_bytes_are_refused() {
        let mut vocabulary = Vocabulary::new();
        vocabulary.hear(["I saw Ann"]);
        let bytes = vocabulary.save();
        for place in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[place] ^= 1;
            assert!(Vocabulary::load(&changed).is_err(), "byte {place}");
            assert!(Vocabulary::load(&bytes[..place]).is_err(), "cut at {place}");
        }
    }

    #[test]
    fn counts_that_do_not_fit_are_refused() {
        let vocabulary = Vocabulary {
            having: BTreeMap::from([(1, 3)]),
            details: 2,
            rarities: 1.0,
        };
        assert!(Vocabulary::load(&vocabulary.save()).is_err());
    }

    #[test]
    fn it_does_not_show_words() {
        let mut vocabulary = Vocabulary::new();
        vocabulary.hear(["my secret"]);
        assert_eq!(
            alloc::format!("{vocabulary:?}"),
            "Vocabulary(2 words in 1 details)"
        );
        let bytes = vocabulary.save();
        assert!(!bytes.windows(6).any(|some| some == b"secret"));
    }
}
